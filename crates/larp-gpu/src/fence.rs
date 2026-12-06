//! Fences: a 64-bit value and the events waiting for it. Nothing runs on a
//! GPU yet, so only signals (the title's, later our queues') move one.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::object::{self, FENCE, HRESULT, Iid, Object, S_OK, Table, This, guid};
const E_FAIL: HRESULT = 0x8000_4005_u32 as i32;
/// `HRESULT_FROM_WIN32(ERROR_TIMEOUT)` returned when a null-event blocking
/// fence wait times out before the fence reaches the requested value.
const ERROR_TIMEOUT_HR: HRESULT = 0x8007_05B4_u32 as i32;
use crate::resource::PAGEABLE_IIDS;

pub(crate) const FENCE_IIDS: [Iid; 4] = [
    guid(
        0x0a753dcf,
        0xc4d8,
        0x4b91,
        [0xad, 0xf6, 0xbe, 0x5a, 0x60, 0xd9, 0x5a, 0x76],
    ),
    PAGEABLE_IIDS[0],
    PAGEABLE_IIDS[1],
    PAGEABLE_IIDS[2],
];

#[repr(C)]
struct Fence {
    object: Object,
    /// Titles also read it straight from memory, at the fence's GPU
    /// address.
    value: AtomicU64,
    flags: u32,
    /// Events to set once the value reaches theirs (handles as integers).
    waiters: Mutex<Vec<(u64, usize)>>,
    /// Signals queued behind host GPU flights (`crate::host::late_signal`):
    /// `(title_fence_value, host_queue_fences [graphics, compute])`. Allows
    /// cross-queue `Wait(fence, value)` to order directly on the host GPU
    /// timeline without waiting for a GPU -> CPU -> GPU round-trip.
    pending_gpu: Mutex<Vec<(u64, [u64; 2])>>,
}

fn fence<'a>(this: This) -> &'a Fence {
    // SAFETY: called from fence methods only.
    unsafe { &*this.cast::<Fence>() }
}

pub(crate) extern "system" fn create(
    _: This,
    initial: u64,
    flags: u32,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    tracing::debug!(initial, flags, "fence: made");
    let fence = Box::new(Fence {
        object: Object::new(&FUNCTIONS),
        value: AtomicU64::new(initial),
        flags,
        waiters: Mutex::new(Vec::new()),
        pending_gpu: Mutex::new(Vec::new()),
    });
    object::hand_out(FENCE, fence, iid, &FENCE_IIDS, out)
}

fn set_event(event: usize) {
    // SAFETY: the title passed an event handle.
    unsafe { windows_sys::Win32::System::Threading::SetEvent(event as *mut c_void) };
}

extern "system" fn query(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    object::answer(
        FENCE,
        iid,
        object::is(iid, &FENCE_IIDS).then_some(this),
        out,
    )
}
extern "system" fn release(this: This) -> u32 {
    object::release_boxed::<Fence>(this)
}
/// The title's call: the value.
extern "system" fn completed(this: This) -> u64 {
    let _zone = larp_tracy::zone_fine!("fence: completed value");
    fence(this).value.load(Ordering::Acquire)
}
/// The value, for the layer's own looks.
pub(crate) fn value(this: This) -> u64 {
    fence(this).value.load(Ordering::Acquire)
}
/// Blocks the calling thread until `fence.value` reaches `value` or
/// `timeout_ms` elapses. Only returns `S_OK` when `fence.value >= value`;
/// returns `ERROR_TIMEOUT_HR` on timeout or `E_FAIL` on wait/event failure.
fn wait_null_event<'a>(
    fence: &'a Fence,
    mut waiters: std::sync::MutexGuard<'a, Vec<(u64, usize)>>,
    value: u64,
    timeout_ms: u32,
) -> HRESULT {
    if crate::host::late() {
        drop(waiters);
        crate::host::settle_for_fence();
        if fence.value.load(Ordering::Acquire) >= value {
            return S_OK;
        }
        waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
        if fence.value.load(Ordering::Acquire) >= value {
            return S_OK;
        }
    }
    // SAFETY: creating an unnamed auto-reset Win32 event for a bounded wait.
    let temp = unsafe {
        windows_sys::Win32::System::Threading::CreateEventW(
            std::ptr::null(),
            0,
            0,
            std::ptr::null(),
        )
    };
    if temp.is_null() {
        tracing::warn!(value, "fence: CreateEventW failed for null-event wait");
        return E_FAIL;
    }
    let handle = temp as usize;
    waiters.push((value, handle));
    drop(waiters);
    // Bounded wait so a lost signal never deadlocks the title forever.
    // SAFETY: `temp` is a valid event handle owned by this frame.
    let waited = unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(temp, timeout_ms) };
    {
        let mut waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
        waiters.retain(|&(_, h)| h != handle);
    }
    // SAFETY: `temp` is no longer registered in `waiters`.
    unsafe { windows_sys::Win32::Foundation::CloseHandle(temp) };
    let now = fence.value.load(Ordering::Acquire);
    if now >= value {
        return S_OK;
    }
    if waited == windows_sys::Win32::Foundation::WAIT_TIMEOUT {
        tracing::warn!(value, now, timeout_ms, "fence: null-event blocking wait timed out");
        ERROR_TIMEOUT_HR
    } else {
        tracing::warn!(value, now, waited, "fence: null-event blocking wait failed before reaching value");
        E_FAIL
    }
}

extern "system" fn set_event_on_completion(this: This, value: u64, event: *mut c_void) -> HRESULT {
    let _zone = larp_tracy::zone!("fence: SetEventOnCompletion");
    let fence = fence(this);
    let mut waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
    if fence.value.load(Ordering::Acquire) >= value {
        if !event.is_null() {
            set_event(event as usize);
        }
        return S_OK;
    }
    if event.is_null() {
        // Null event means "block the calling thread until the fence reaches `value`".
        return wait_null_event(fence, waiters, value, 5_000);
    }
    waiters.push((value, event as usize));
    #[cfg(feature = "diagnostics")]
    crate::copystat::fence_asked(event as usize);
    S_OK
}
/// Records a signal of `this` to `value` that is already queued on the host
/// GPU behind host queue fences `after` (`[graphics, compute]`).
pub(crate) fn note_pending_signal(this: This, value: u64, after: [u64; 2]) {
    if this.is_null() {
        return;
    }
    let f = fence(this);
    let mut pending = f.pending_gpu.lock().unwrap_or_else(|e| e.into_inner());
    pending.push((value, after));
}

/// If `this` has already reached `wanted` on the CPU (`Some([0, 0])`) or has a
/// signal `>= wanted` already queued on the host GPU behind `after`, returns
/// `Some(after)` so a waiting queue can order directly on the host GPU timeline
/// instead of stalling for a GPU -> CPU -> GPU round trip.
pub(crate) fn pending_signal_after(this: This, wanted: u64) -> Option<[u64; 2]> {
    if this.is_null() {
        return Some([0; 2]);
    }
    let f = fence(this);
    if f.value.load(Ordering::Acquire) >= wanted {
        return Some([0; 2]);
    }
    let pending = f.pending_gpu.lock().unwrap_or_else(|e| e.into_inner());
    pending
        .iter()
        .find(|&&(v, _)| v >= wanted)
        .map(|&(_, after)| after)
}

/// Moves the fence to `value` and sets the events that waited for it.
pub(crate) fn set(this: This, value: u64) {
    let fence = fence(this);
    let mut waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
    fence.value.store(value, Ordering::Release);
    {
        let mut pending = fence.pending_gpu.lock().unwrap_or_else(|e| e.into_inner());
        pending.retain(|&(v, _)| v > value);
    }
    crate::framewaits::reached(this as usize, value);
    waiters.retain(|&(wanted, event)| {
        let reached = wanted <= value;
        if reached {
            set_event(event);
            #[cfg(feature = "diagnostics")]
            crate::copystat::fence_set(event);
        }
        !reached
    });
}
pub(crate) extern "system" fn signal(this: This, value: u64) -> HRESULT {
    set(this, value);
    // A queue may have waited for it: what it held runs now.
    crate::queue::release_held(false, crate::queue::Releaser::Fence);
    S_OK
}

extern "system" fn creation_flags(this: This) -> u32 {
    fence(this).flags
}
/// Where the value lives (GPU addresses are CPU addresses).
extern "system" fn gpu_address(this: This) -> u64 {
    (&raw const fence(this).value) as u64
}

/// IUnknown 3, object 4, device child 1, fence 3, fence 1 (2, a console
/// one among them).
static FUNCTIONS: Table<24> = {
    let mut f = object::d3d12_object(object::missing_table::<FENCE, 24>());
    f[0] = query as *const ();
    f[2] = release as *const ();
    f[7] = object::parent_device as *const (); // 0x38
    f[8] = completed as *const (); // 0x40
    f[9] = set_event_on_completion as *const (); // 0x48
    f[10] = signal as *const (); // 0x50
    f[11] = creation_flags as *const (); // 0x58
    f[12] = gpu_address as *const (); // 0x60
    Table(f)
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_gpu_signal_ordering_and_pruning() {
        let mut out: This = std::ptr::null_mut();
        assert_eq!(create(std::ptr::null_mut(), 10, 0, &FENCE_IIDS[0], &mut out), S_OK);
        assert!(!out.is_null());

        // Already reached on CPU -> immediate [0, 0]
        assert_eq!(pending_signal_after(out, 10), Some([0, 0]));
        // Future value not yet queued -> None
        assert_eq!(pending_signal_after(out, 11), None);

        // Queue GPU-timeline pending signals
        note_pending_signal(out, 11, [42, 7]);
        note_pending_signal(out, 15, [50, 9]);
        assert_eq!(pending_signal_after(out, 11), Some([42, 7]));
        assert_eq!(pending_signal_after(out, 12), Some([50, 9]));
        assert_eq!(pending_signal_after(out, 16), None);

        // Reaching value 12 on CPU prunes 11 and keeps 15
        set(out, 12);
        assert_eq!(pending_signal_after(out, 12), Some([0, 0]));
        assert_eq!(pending_signal_after(out, 15), Some([50, 9]));

        // Reaching 15 prunes remaining pending entry
        set(out, 15);
        assert_eq!(pending_signal_after(out, 15), Some([0, 0]));
        assert!(fence(out).pending_gpu.lock().unwrap().is_empty());

        release(out);
    }

    #[test]
    fn null_event_wait_fails_on_timeout_without_reaching_value() {
        let mut out: This = std::ptr::null_mut();
        assert_eq!(create(std::ptr::null_mut(), 1, 0, &FENCE_IIDS[0], &mut out), S_OK);
        let f = fence(out);
        let waiters = f.waiters.lock().unwrap();
        let hr = wait_null_event(f, waiters, 99, 20);
        assert_eq!(hr, ERROR_TIMEOUT_HR);
        assert!(hr < 0, "timeout must return a failing HRESULT");
        assert_eq!(value(out), 1);
        assert!(f.waiters.lock().unwrap().is_empty());
        release(out);
    }

    #[test]
    fn null_event_wait_succeeds_when_signaled_before_timeout() {
        let mut out: This = std::ptr::null_mut();
        assert_eq!(create(std::ptr::null_mut(), 5, 0, &FENCE_IIDS[0], &mut out), S_OK);
        let ptr = out as usize;
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(10));
            set(ptr as This, 20);
        });
        let f = fence(out);
        let waiters = f.waiters.lock().unwrap();
        let hr = wait_null_event(f, waiters, 20, 2_000);
        t.join().unwrap();
        assert_eq!(hr, S_OK);
        assert!(value(out) >= 20);
        assert!(f.waiters.lock().unwrap().is_empty());
        release(out);
    }
}
