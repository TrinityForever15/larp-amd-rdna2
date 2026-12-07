//! AMD FSR frame generation: the second of [`crate::dlssfg`]'s two
//! generators, through AMD's runtime ([`crate::ffx`]), which runs the newest
//! version the card has (FSR 4's frame generation on the cards that have
//! it, else FSR 3.1's frame interpolation). It generates one frame to each
//! of the title's.
//!
//! It is driven by hand (`frame-interpolation-api.md`, "Dispatch frame
//! generation"): AMD's replacement swap chain is not made, since
//! [`crate::dlssfg`] shows and paces the pictures itself. The configuration
//! and the preparation name `FFX_FRAMEGENERATION_FLAG_NO_SWAPCHAIN_CONTEXT_NOTIFY`
//! (the generation has no flags), which keeps the
//! context off the swap chain, as AMD's sample does where it has no
//! replacement swap chain (`fsrapirendermodule.cpp`).
//!
//! A frame of the title's is given to it by three calls, in the order FSR 4
//! requires (`frame-interpolation-ml.md`, "Call order"), all recorded at the
//! title's present on [`crate::dlssfg`]'s list, on the graphics queue
//! (no asynchronous work): the configuration; the preparation, with the
//! frame's depth, motion vectors, jitter and camera, as the title gives
//! them to its own FidelityFX upscaler; and the generation, with the
//! title's picture in and the frame before it out. The three name one
//! frame number, one more than the last frame's: any other step, or a
//! reset, starts the generation anew.
//!
//! The context is not thread-safe (`frame-interpolation-api.md`, "Thread
//! safety"): it is made, used and destroyed under [`crate::dlssfg`]'s lock
//! of its presenting side.
//!
//! DittoSR's frame generation is the same three calls on its runtime
//! ([`ffx::Library::Ditto`]), which makes a context of its own (no
//! swap chain) and answers its preparation and generation with its warp.
//! It takes FSR 3.1's preparation (`ffxDispatchDescFrameGenerationPrepare`),
//! not FSR 4's second one: the first's fields are the start of the second's,
//! so the same description is passed with the first's type, and the camera's
//! axes after them are not read.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::{ID3D12CommandQueue, ID3D12GraphicsCommandList, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::{DXGI_SWAP_CHAIN_DESC1, IDXGIFactory2, IDXGISwapChain3, IDXGISwapChain4};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};
use windows::core::Interface;

use crate::ffx::{self, Header, OK, OverrideVersion, Resource};

/// `FfxApiCreateContextFramegenerationFlags`.
/// `FFX_FRAMEGENERATION_ENABLE_ASYNC_WORKLOAD_SUPPORT`: allows the proxy's
/// frame generation to run on FidelityFX's async compute queue when
/// `Configure::allow_async` is true (port of ReVIctory PR #87).
const ASYNC_WORKLOAD_SUPPORT: u32 = 1 << 0;
const MOTION_VECTORS_AT_OUTPUT: u32 = 1 << 1;
const MOTION_VECTORS_JITTERED: u32 = 1 << 2;
const DEPTH_INVERTED: u32 = 1 << 3;
const HIGH_DYNAMIC_RANGE: u32 = 1 << 5;

/// `LARP_FSR_FG_ASYNC` (default on when `LARP_FSR_PROXY=1`; set `0` to keep
/// interpolation in line on the graphics queue).
fn async_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("LARP_FSR_FG_ASYNC").is_none_or(|v| v != "0");
        tracing::info!(
            enabled = on,
            "FSR proxy: async compute workloads {}",
            if on { "enabled (LARP_FSR_FG_ASYNC=1)" } else { "disabled (LARP_FSR_FG_ASYNC=0)" }
        );
        on
    })
}

/// `FFX_FRAMEGENERATION_FLAG_NO_SWAPCHAIN_CONTEXT_NOTIFY`.
const NO_SWAP_CHAIN: u32 = 1 << 3;

// FidelityFX DX12 HWND proxy API (PR #18 / FidelityFX SDK).
const REGISTER_UI_RESOURCE: u64 = 0x30002;
const CREATE_SWAP_CHAIN: u64 = 0x30006;
const WAIT_FOR_PRESENTS: u64 = 0x30007;
const SWAP_CHAIN_VERSION: u64 = 0x3000b;
/// `FFX_API_CONFIGURE_DESC_TYPE_FRAMEGENERATIONSWAPCHAIN_KEYVALUE_DX12`.
const SWAP_CHAIN_KEY_VALUE: u64 = 0x30008;
/// `FFX_API_CONFIGURE_FG_SWAPCHAIN_KEY_FRAMEPACINGTUNING`: `ptr` is a [`PacingTuning`].
const KEY_FRAME_PACING_TUNING: u64 = 2;

/// `ffxConfigureDescFrameGenerationSwapChainKeyValueDX12`.
#[repr(C)]
struct KeyValue {
    header: Header,
    key: u64,
    u64: u64,
    ptr: *mut c_void,
}

/// `FfxApiSwapchainFramePacingTuning` (SDK defaults: 0.1 ms, 0.1, no hybrid
/// spin, 2, spinning on fences).
#[repr(C)]
struct PacingTuning {
    safety_margin_ms: f32,
    variance_factor: f32,
    allow_hybrid_spin: bool,
    hybrid_spin_time: u32,
    allow_wait_for_single_object_on_fence: bool,
}

const _: () = assert!(size_of::<KeyValue>() == 40);
const _: () = assert!(size_of::<PacingTuning>() == 20);

/// `LARP_FSR_FG_NO_SPIN=1` (off by default): the AMD swap
/// chain's threads wait on its fences (WaitForSingleObject) and sleep
/// between short spins instead of spinning (an xperf of 1.3.1 found its
/// interpolation and presenter threads polling QueryPerformanceCounter,
/// 0.72 of a core; ReVictory's 4K trace had them at 93% and 54% of a core).
/// Port of ReVictory community-next f3b48151 (VICTORY_FSR_FRAMEGEN_NO_SPIN).
/// On a Xeon E5-2696 v3 it freed ~1 core at the same frame rate.
fn no_spin() -> bool {
    std::env::var_os("LARP_FSR_FG_NO_SPIN").is_some_and(|v| v == "1")
}

/// What the swap chain was last told: 0 nothing (its defaults), 1 spin, 2 wait.
static PACING_SENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// What the switch asks now (1 spin, 2 wait).
static PACING_WANT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The switch, read once.
fn pacing_switch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| PACING_WANT.store(if no_spin() { 2 } else { 1 }, Relaxed));
}

/// Tells the swap chain `handle` the pacing the switch asks, if it changed.
fn pacing(handle: &mut ffx::Context) {
    let want = PACING_WANT.load(Relaxed);
    let sent = PACING_SENT.load(Relaxed);
    // Never told and asked to spin: its defaults spin already.
    if want == 0 || want == sent || (sent == 0 && want == 1) {
        return;
    }
    let Some(api) = ffx::api(ffx::Library::Amd) else {
        return;
    };
    let wait = want == 2;
    let mut tuning = PacingTuning {
        safety_margin_ms: 0.1,
        variance_factor: 0.1,
        allow_hybrid_spin: wait,
        hybrid_spin_time: 2,
        allow_wait_for_single_object_on_fence: wait,
    };
    let kv = KeyValue {
        header: Header::new(SWAP_CHAIN_KEY_VALUE),
        key: KEY_FRAME_PACING_TUNING,
        u64: 0,
        ptr: (&raw mut tuning).cast(),
    };
    // SAFETY: the live swap chain context; the tuning is read during the call.
    let code = unsafe { (api.configure)(handle, &kv.header) };
    PACING_SENT.store(want, Relaxed);
    if code == OK {
        tracing::info!(wait, "FSR proxy: swap chain pacing set (threads wait instead of spinning: {wait}; LARP_FSR_FG_NO_SPIN)");
    } else {
        tracing::warn!(code, "FSR proxy: the swap chain refused the pacing tuning");
    }
}

/// `FfxApiUiCompositionFlags`: premultiplied alpha + internal UI double-buffering
/// (safe with `allow_async = true` because AMD copies the UI texture on `gameQueue`).
const UI_COMPOSITION_PREMUL_ALPHA: u32 = 1 << 0;
const UI_COMPOSITION_DOUBLE_BUFFER: u32 = 1 << 1;

/// `ffxConfigureDescFrameGenerationSwapChainRegisterUiResourceDX12`.
#[repr(C)]
struct RegisterUiResource {
    header: Header,
    ui_resource: Resource,
    flags: u32,
}

#[repr(C)]
struct SwapChainDesc {
    header: Header,
    output: *mut *mut c_void,
    hwnd: HWND,
    desc: *const DXGI_SWAP_CHAIN_DESC1,
    fullscreen_desc: *const c_void,
    factory: *mut c_void,
    queue: *mut c_void,
}

/// `FFX_FRAMEGENERATION_VERSION`: the headers these descriptions are from
/// (4.0.2).
const HEADERS_VERSION: u32 = (4 << 22) | 2;

/// `FfxApiBackbufferTransferFunction`.
const TRANSFER_SRGB: u32 = 0;
const TRANSFER_PQ: u32 = 1;
const TRANSFER_SCRGB: u32 = 2;

/// `ffxCreateContextDescFrameGeneration`.
#[repr(C)]
struct CreateDesc {
    header: Header,
    flags: u32,
    display: [u32; 2],
    max_render: [u32; 2],
    format: u32,
}

/// `ffxCreateContextDescFrameGenerationVersion`.
#[repr(C)]
struct CreateVersion {
    header: Header,
    version: u32,
}

/// `ffxConfigureDescFrameGeneration`.
#[repr(C)]
struct Configure {
    header: Header,
    swap_chain: *mut c_void,
    present_callback: *const c_void,
    present_callback_context: *mut c_void,
    generation_callback: *const c_void,
    generation_callback_context: *mut c_void,
    enabled: bool,
    allow_async: bool,
    hudless: Resource,
    flags: u32,
    only_generated: bool,
    rect: [i32; 4],
    frame: u64,
}

/// `ffxDispatchDescFrameGenerationPrepareV2`.
#[repr(C)]
struct Prepare {
    header: Header,
    frame: u64,
    flags: u32,
    list: *mut c_void,
    render: [u32; 2],
    jitter: [f32; 2],
    vectors_scale: [f32; 2],
    frame_ms: f32,
    reset: bool,
    near: f32,
    far: f32,
    fov: f32,
    meters: f32,
    depth: Resource,
    vectors: Resource,
    position: [f32; 3],
    up: [f32; 3],
    right: [f32; 3],
    forward: [f32; 3],
}

/// `ffxDispatchDescFrameGeneration`.
#[repr(C)]
struct Generate {
    header: Header,
    list: *mut c_void,
    picture: Resource,
    outputs: [Resource; 4],
    count: u32,
    reset: bool,
    transfer: u32,
    luminance: [f32; 2],
    rect: [i32; 4],
    frame: u64,
}

/// `FfxApiEffectMemoryUsage` and `ffxQueryDescFrameGenerationGetGPUMemoryUsage`.
#[repr(C)]
#[derive(Default)]
struct MemoryUsage {
    total: u64,
    aliasable: u64,
}

#[repr(C)]
struct MemoryQuery {
    header: Header,
    usage: *mut MemoryUsage,
}

// The headers' layouts on x64.
const _: () = {
    assert!(std::mem::size_of::<Resource>() == 48);
    assert!(std::mem::size_of::<RegisterUiResource>() == 72);
    assert!(std::mem::size_of::<CreateDesc>() == 40);
    assert!(std::mem::size_of::<Configure>() == 144);
    assert!(std::mem::size_of::<Prepare>() == 232);
    assert!(std::mem::size_of::<Generate>() == 312);
};

/// The context's creation flags for these inputs and pictures; a context
/// is made again when they change.
pub(crate) fn flags(depth_inverted: bool, vectors_jittered: bool, vectors_at_output: bool, picture: DXGI_FORMAT) -> u32 {
    let mut flags = 0;
    for (on, flag) in [
        (depth_inverted, DEPTH_INVERTED),
        (vectors_jittered, MOTION_VECTORS_JITTERED),
        (vectors_at_output, MOTION_VECTORS_AT_OUTPUT),
        (hdr(picture), HIGH_DYNAMIC_RANGE),
    ] {
        if on {
            flags |= flag;
        }
    }
    flags
}

/// The swap chain's colour space is scRGB (`R16G16B16A16_FLOAT`) or HDR10 PQ (`R10G10B10A2_UNORM` when `hdr_active`).
fn hdr(picture: DXGI_FORMAT) -> bool {
    picture == DXGI_FORMAT_R16G16B16A16_FLOAT
        || (picture == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active())
}

/// A frame generation context of the runtime's.
pub(crate) struct Context {
    /// The runtime that made it.
    library: ffx::Library,
    handle: ffx::Context,
    /// The number of the next frame given to it.
    next: AtomicU64,
    /// The version the runtime runs for it, as it names it.
    pub(crate) provider: String,
    /// The card memory it took, in bytes (0: not said).
    pub(crate) memory: u64,
}

// SAFETY: the runtime's handle, used under [`crate::dlssfg`]'s lock.
unsafe impl Send for Context {}
// SAFETY: as above.
unsafe impl Sync for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        let Some(api) = ffx::api(self.library) else { return };
        // Every list of ours that named the context has run (as for NGX's
        // feature, `crate::dlssfg`). The SDK's shutdown configures the
        // context off first to flush its replacement swap chain's work,
        // which there is none of here.
        // SAFETY: a context the runtime made.
        let result = unsafe { (api.destroy)(&mut self.handle, std::ptr::null()) };
        if result != OK {
            tracing::warn!(result, generator = self.library.name(), "frame generation: the context could not be destroyed");
        }
    }
}

/// What one generation is given.
pub(crate) struct Frame<'a> {
    /// The swap chain the pictures are shown on.
    pub swap_chain: *mut c_void,
    /// Our copies of the frame's depth and motion vectors, in the state of
    /// a shader's read outside the pixel stage.
    pub depth: &'a ID3D12Resource,
    pub vectors: &'a ID3D12Resource,
    /// The title's picture, in the same state; and the generated one's
    /// texture, in the state of unordered access. Each is left as it was.
    pub picture: &'a ID3D12Resource,
    pub output: &'a ID3D12Resource,
    pub size: [u32; 2],
    pub format: DXGI_FORMAT,
    pub render: [u32; 2],
    /// As the title gives them to its upscaler: jitter in render pixels,
    /// the motion vectors' scale to pixels, the two plane distances in its
    /// order and the vertical field of view in radians.
    pub jitter: [f32; 2],
    pub vectors_scale: [f32; 2],
    pub planes: [f32; 2],
    pub fov: f32,
    pub frame_ms: f32,
    pub reset: bool,
    /// The camera in the world: its position and its unit axes.
    pub position: [f32; 3],
    pub up: [f32; 3],
    pub right: [f32; 3],
    pub forward: [f32; 3],
    /// The colour without the interface (`crate::hudless`), read by the
    /// configuration; none: the input stays empty.
    pub hudless: Option<&'a ID3D12Resource>,
}

impl Context {
    /// The runtime that made it.
    pub(crate) fn library(&self) -> ffx::Library {
        self.library
    }

    /// A context for pictures of `size` and `format`, from inputs of
    /// `render` at most, with creation `flags` ([`flags`]).
    pub(crate) fn make(
        library: ffx::Library,
        size: [u32; 2],
        format: DXGI_FORMAT,
        render: [u32; 2],
        flags: u32,
    ) -> Result<Context, String> {
        let api = ffx::api(library).ok_or("no FidelityFX runtime")?;
        let mut backend = ffx::backend().ok_or("no host device")?;
        let mut version =
            CreateVersion { header: Header { kind: ffx::CREATE_FRAMEGENERATION_VERSION, next: &mut backend.header }, version: HEADERS_VERSION };
        let mut desc = CreateDesc {
            header: Header { kind: ffx::CREATE_FRAMEGENERATION, next: &mut version.header },
            flags,
            display: size,
            max_render: render,
            format: ffx::surface_format(format),
        };
        let mut handle: ffx::Context = std::ptr::null_mut();
        // SAFETY: a chain of descriptions that live until the call returns;
        // no allocation callbacks.
        let result = unsafe { (api.create)(&mut handle, &mut desc.header, std::ptr::null()) };
        if result != OK || handle.is_null() {
            return Err(format!("the context could not be made (FidelityFX {result})"));
        }
        // (DittoSR's own context answers no version query.)
        let provider = ffx::provider(library, &mut handle).unwrap_or_else(|| match library {
            ffx::Library::Amd => "?".to_owned(),
            ffx::Library::Ditto => "DittoSR".to_owned(),
        });
        let mut usage = MemoryUsage::default();
        let mut query = MemoryQuery { header: Header::new(ffx::QUERY_FRAMEGENERATION_GPU_MEMORY_USAGE), usage: &mut usage };
        // SAFETY: a context the runtime made; it writes the usage.
        let memory = if unsafe { (api.query)(&mut handle, &mut query.header) } == OK { usage.total } else { 0 };
        Ok(Context { library, handle, next: AtomicU64::new(0), provider, memory })
    }

    /// Records configure + prepare on `list`; `proxy` arms AMD's swap-chain callback.
    fn prepare(&self, list: &ID3D12GraphicsCommandList, f: &Frame, proxy: bool) -> Result<u64, String> {
        let api = ffx::api(self.library).ok_or("no FidelityFX runtime")?;
        let frame = self.next.fetch_add(1, Relaxed);
        let rect = [0, 0, f.size[0] as i32, f.size[1] as i32];
        let mut handle = self.handle;
        let configure = Configure {
            header: Header::new(ffx::CONFIGURE_FRAMEGENERATION),
            swap_chain: f.swap_chain,
            present_callback: std::ptr::null(),
            present_callback_context: std::ptr::null_mut(),
            generation_callback: if proxy { proxy_generate as *const c_void } else { std::ptr::null() },
            generation_callback_context: if proxy { self.handle } else { std::ptr::null_mut() },
            enabled: true,
            allow_async: proxy && async_enabled(),
            hudless: f.hudless.map_or(Resource::NONE, |t| ffx::resource(t, ffx::STATE_COMPUTE_READ)),
            flags: if proxy { 0 } else { NO_SWAP_CHAIN },
            only_generated: false,
            rect,
            frame,
        };
        // SAFETY: a context the runtime made and a description that lives
        // until the call returns.
        let result = unsafe { (api.configure)(&mut handle, &configure.header) };
        if result != OK {
            return Err(format!("configuring returned FidelityFX {result}"));
        }
        let prepare = Prepare {
            header: Header::new(match self.library {
                ffx::Library::Amd => ffx::DISPATCH_FRAMEGENERATION_PREPARE_V2,
                // The first preparation's fields: the start of this one
                // (module comment).
                ffx::Library::Ditto => ffx::DISPATCH_FRAMEGENERATION_PREPARE,
            }),
            frame,
            flags: if proxy { 0 } else { NO_SWAP_CHAIN },
            list: list.as_raw(),
            render: f.render,
            jitter: f.jitter,
            vectors_scale: f.vectors_scale.map(|v| if v == 0.0 { 1.0 } else { v }),
            frame_ms: f.frame_ms,
            reset: f.reset,
            near: f.planes[0],
            far: f.planes[1],
            fov: f.fov,
            // As AMD's sample: the runtime's own unit.
            meters: 0.0,
            depth: ffx::resource(f.depth, ffx::STATE_COMPUTE_READ),
            vectors: ffx::resource(f.vectors, ffx::STATE_COMPUTE_READ),
            position: f.position,
            up: f.up,
            right: f.right,
            forward: f.forward,
        };
        // SAFETY: as above; an open list of ours and live textures.
        let result = unsafe { (api.dispatch)(&mut handle, &prepare.header) };
        if result != OK {
            return Err(format!("the preparation returned FidelityFX {result}"));
        }
        Ok(frame)
    }

    /// Records the generation of the frame before `f`'s picture on `list`;
    /// Err: the call that failed and its code.
    pub(crate) fn generate(&self, list: &ID3D12GraphicsCommandList, f: &Frame) -> Result<(), String> {
        let frame = self.prepare(list, f, false)?;
        let api = ffx::api(self.library).ok_or("no FidelityFX runtime")?;
        let rect = [0, 0, f.size[0] as i32, f.size[1] as i32];
        let mut handle = self.handle;
        let mut outputs = [Resource::NONE; 4];
        outputs[0] = ffx::resource(f.output, ffx::STATE_UNORDERED_ACCESS);
        let pq = f.format == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active();
        let scrgb = f.format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        let (transfer, luminance) = if pq {
            (TRANSFER_PQ, [0.0, 10000.0])
        } else if scrgb {
            (TRANSFER_SCRGB, [0.0, 80.0])
        } else {
            (TRANSFER_SRGB, [0.0, 0.0])
        };
        let generate = Generate {
            header: Header::new(ffx::DISPATCH_FRAMEGENERATION),
            list: list.as_raw(),
            picture: ffx::resource(f.picture, ffx::STATE_COMPUTE_READ),
            outputs,
            count: 1,
            reset: f.reset,
            // scRGB's 1.0 is 80 nits; PQ uses 0..10000 nits.
            transfer,
            luminance,
            rect,
            frame,
        };
        // SAFETY: as above.
        let result = unsafe { (api.dispatch)(&mut handle, &generate.header) };
        if result != OK {
            return Err(format!("the generation returned FidelityFX {result}"));
        }
        Ok(())
    }
}

/// Called by FidelityFX during presentation. The proxy owns the descriptor;
/// its generator context is kept alive until its presents have completed.
unsafe extern "C" fn proxy_generate(desc: *mut Header, user: *mut c_void) -> u32 {
    let mut handle = user;
    let Some(api) = ffx::api(ffx::Library::Amd) else { return 1 };
    let result = unsafe { (api.dispatch)(&mut handle, desc) };
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| tracing::info!(result, "FSR proxy: first generation callback"));
    result
}

#[derive(PartialEq, Eq)]
struct ProxyKey {
    size: [u32; 2],
    render: [u32; 2],
    format: DXGI_FORMAT,
    flags: u32,
}

pub(crate) struct Proxy {
    handle: ffx::Context,
    generator: Option<(ProxyKey, Context)>,
    armed: bool,
    ui_registered: bool,
}

// SAFETY: The host presenter serializes access to the proxy. Contexts remain alive
// across callbacks and are drained before replacement.
unsafe impl Send for Proxy {}

impl Proxy {
    pub(crate) fn create(
        factory: &IDXGIFactory2,
        queue: &ID3D12CommandQueue,
        hwnd: HWND,
        desc: &DXGI_SWAP_CHAIN_DESC1,
    ) -> Option<(IDXGISwapChain3, Self)> {
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
        if std::env::var_os("LARP_FSR_PROXY").as_deref() != Some(std::ffi::OsStr::new("1"))
            || desc.Format != DXGI_FORMAT_R8G8B8A8_UNORM
        {
            return None;
        }
        let api = ffx::api(ffx::Library::Amd)?;
        let versions = ffx::versions(ffx::Library::Amd, CREATE_SWAP_CHAIN);
        let (id, ver_name) = versions
            .iter()
            .find(|(_, name)| name.starts_with("4.0.0"))
            .or_else(|| versions.first())
            .cloned()?;
        let mut version = CreateVersion { header: Header::new(SWAP_CHAIN_VERSION), version: 4 << 22 };
        let mut provider = OverrideVersion {
            header: Header { kind: ffx::OVERRIDE_VERSION, next: &mut version.header },
            version_id: id,
        };
        let mut output = std::ptr::null_mut();
        let mut request = SwapChainDesc {
            header: Header { kind: CREATE_SWAP_CHAIN, next: &mut provider.header },
            output: &mut output,
            hwnd,
            desc,
            fullscreen_desc: std::ptr::null(),
            factory: factory.as_raw(),
            queue: queue.as_raw(),
        };
        let mut proxy = Self { handle: std::ptr::null_mut(), generator: None, armed: false, ui_registered: false };
        // SAFETY: The request and all its pointers remain valid through creation.
        let result = unsafe { (api.create)(&mut proxy.handle, &mut request.header, std::ptr::null()) };
        if result != OK || output.is_null() || proxy.handle.is_null() {
            tracing::warn!(result, version = %ver_name, "FSR proxy: could not create swap chain");
            return None;
        }
        // SAFETY: FidelityFX returns an owned COM reference.
        let chain = unsafe { IDXGISwapChain4::from_raw(output) }.cast().ok()?;
        let provider = ffx::provider(ffx::Library::Amd, &mut proxy.handle).unwrap_or(ver_name);
        tracing::info!(%provider, "FSR proxy: AMD swap chain enabled");
        pacing_switch();
        pacing(&mut proxy.handle);
        Some((chain, proxy))
    }

    pub(crate) fn prepare(
        &mut self,
        list: &ID3D12GraphicsCommandList,
        f: &Frame,
        flags: u32,
    ) -> Result<(), String> {
        let flags = flags | ASYNC_WORKLOAD_SUPPORT;
        let key = ProxyKey { size: f.size, render: f.render, format: f.format, flags };
        if self.generator.as_ref().is_none_or(|(current, _)| *current != key) {
            self.disable(f.swap_chain);
            let context = Context::make(ffx::Library::Amd, f.size, f.format, f.render, flags)?;
            tracing::info!(
                provider = %context.provider,
                async_compute = async_enabled(),
                "FSR proxy: generator created"
            );
            self.generator = Some((key, context));
        }
        self.armed = true;
        pacing(&mut self.handle);
        self.generator.as_ref().unwrap().1.prepare(list, f, true)?;
        Ok(())
    }

    pub(crate) fn is_armed(&self) -> bool {
        self.armed
    }

    /// Registers (or unregisters when `None`) a premultiplied-alpha UI texture
    /// (in `PIXEL_SHADER_RESOURCE`) for FidelityFX SwapChain native UI
    /// composition onto both real and generated frames.
    pub(crate) fn register_ui(&mut self, ui: Option<&ID3D12Resource>) -> bool {
        if ui.is_none() && !self.ui_registered {
            return true;
        }
        let Some(api) = ffx::api(ffx::Library::Amd) else {
            return false;
        };
        let (ui_resource, flags) = match ui {
            Some(tex) => (
                ffx::resource(tex, ffx::STATE_PIXEL_READ),
                UI_COMPOSITION_PREMUL_ALPHA | UI_COMPOSITION_DOUBLE_BUFFER,
            ),
            None => (Resource::NONE, 0),
        };
        let desc = RegisterUiResource {
            header: Header::new(REGISTER_UI_RESOURCE),
            ui_resource,
            flags,
        };
        // SAFETY: live FidelityFX swap-chain context and stack-allocated descriptor.
        let result = unsafe { (api.configure)(&mut self.handle, &desc.header) };
        if result == OK {
            self.ui_registered = ui.is_some();
            if ui.is_some() {
                static FIRST: std::sync::Once = std::sync::Once::new();
                FIRST.call_once(|| {
                    tracing::info!("FSR proxy: native UI composition registered (premul alpha + double-buffered)");
                });
            }
            true
        } else {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                tracing::warn!(result, "FSR proxy: RegisterUiResourceDX12 refused; falling back to HUD-less");
            });
            self.ui_registered = false;
            false
        }
    }

    pub(crate) fn disable(&mut self, swap_chain: *mut c_void) {
        self.register_ui(None);
        if !self.armed {
            return;
        }
        let (Some(api), Some((_, generator))) = (ffx::api(ffx::Library::Amd), self.generator.as_ref()) else {
            return;
        };
        let config = Configure {
            header: Header::new(ffx::CONFIGURE_FRAMEGENERATION),
            swap_chain,
            present_callback: std::ptr::null(),
            present_callback_context: std::ptr::null_mut(),
            generation_callback: std::ptr::null(),
            generation_callback_context: std::ptr::null_mut(),
            enabled: false,
            allow_async: false,
            hudless: Resource::NONE,
            flags: 0,
            only_generated: false,
            rect: [0; 4],
            frame: 0,
        };
        let mut generator = generator.handle;
        // SAFETY: live FidelityFX contexts.
        unsafe {
            (api.configure)(&mut generator, &config.header);
            (api.dispatch)(&mut self.handle, &mut Header::new(WAIT_FOR_PRESENTS));
        }
        self.armed = false;
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.register_ui(None);
        if let Some(api) = ffx::api(ffx::Library::Amd).filter(|_| !self.handle.is_null()) {
            // SAFETY: The SDK context must drain and stop calling the generator
            // before the generator field is dropped.
            unsafe {
                (api.dispatch)(&mut self.handle, &mut Header::new(WAIT_FOR_PRESENTS));
                (api.destroy)(&mut self.handle, std::ptr::null());
            }
        }
    }
}
