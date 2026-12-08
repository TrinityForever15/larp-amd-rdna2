# larp — RDNA 2 build

A fork of [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp) for **GPU-limited PCs**:
AMD Radeon RX 6000 (RDNA 2) cards with **8 GB of VRAM**, running the **Series S profile**.

It runs an Xbox Series title natively on Windows from files you supply (a layer built on
[VIctory](https://github.com/Marvisak/VIctory)). **This repository contains no game files, code or
assets**: you need your own copy of the game. It is not affiliated with or endorsed by the game's
developer or publisher, Microsoft or AMD.

## Who this fork is for

In our tests the **graphics card and its 8 GB of VRAM are the limit**, not the processor. This fork
is tuned for that case:

- **What gets in:** GPU and VRAM work — shader translation for RDNA 2, memory pools that fit in 8 GB,
  ray tracing off by default, FSR upscaling and frame generation, RDNA 2 crash fixes.
- **What may not get in:** CPU-side optimizations. We port them only when they do not cost GPU time
  on this machine, and several are opt-in here because they measured slower (see
  [docs/environment-variables.md](docs/environment-variables.md)).
- **If your CPU is the limit** (older or low-core processor, high-end card), upstream or another
  fork will likely serve you better. On an NVIDIA card, use upstream: packages carry no DLSS.

## Performance

Reference machine: **RX 6650 XT 8 GB**, Adrenalin 26.11.2, Ryzen 5 9600X, 32 GB RAM, Windows 11,
Series S profile, 1080p, FSR Quality + FSR frame generation 2×. Fixed save point, standing still,
120 s window 30 s after entering the world, one run each.

| Release | Average | Median frame | 99th percentile | Notes |
|---|---|---|---|---|
| **1.4.0 + recommended settings** | **38.8 fps** | **25.8 ms** | **28.2 ms** | Same save point, same settings plus the [recommended graphics settings](#recommended-graphics-settings-for-8-gb-cards) below; card memory 5,950 MB, about 20 % fewer draws per frame |
| 1.4.0 | 36.7 fps | 27.4 ms | 29.7 ms | Ray tracing off; "Volumetric full resolution" on; card memory 6,054 MB. The game spawned elsewhere, so the window started once we stood at the save point (172 s after entering the world) |
| 1.3.1 | 34.2 fps | 28.9 ms | 31.6 ms | Ray tracing off, "Volumetric full resolution" off; measured on our local build (same fix, later commits) |
| 1.3 | 30.8 fps | 32.5 ms | 35.9 ms | Ray tracing on |

**1.4.0** (current), **driving** the same route, 90 s window 30 s after entering the world, one run each,
ray tracing off. Card memory is the game's own use from Windows' GPU counters.

| Build | Average | 99th percentile | Worst frame | Card memory | Notes |
|---|---|---|---|---|---|
| **1.4.0** | **32.0 fps** | **37.7 ms** | **69 ms** | **6,210 MB** | Native FP16 shaders, VRAM fixes; "Volumetric full resolution" on |
| Previous base | 30.1 fps | 46.0 ms | 875 ms | 6,885 MB | 1.3.1 plus the 12 upstream ports that ship in 1.4.0 |

The 1.4.0 run kept the game's memory use under Windows' budget for the card (about 6.2 GB of a
6.7 GB budget); the previous base went over it. A driven route is not exactly repeatable: the 1.4.0
run drew fewer objects per frame (about 6,800 against 9,400), which accounts for part of the gain.

Earlier, in other scenes: 1.2 measured 29.2–31.1 fps (+1.6 to +2.3 fps over 1.1) and cut free heap
space from 685 MB to 368 MB; 1.0 had 1 % lows of 112 ms and frames up to 434 ms. Other cards are
best effort: reports are welcome in Issues (attach `larp zip-logs` output, which strips your user
name).

### Recommended graphics settings for 8 GB cards

These lower detail the game draws far away and in water, particles, vegetation and textures, and
leave resolution, FSR, frame generation and "Volumetric full resolution" as they are. Standing at
the save point above they took 1.4.0 from 36.7 to 38.8 fps (99th percentile 29.7 to 28.2 ms) and
card memory from 6,054 to 5,950 MB, with the GPU still about 98 % busy. One run each. Distant
detail and water look simpler; we found the picture acceptable.

Set them in F10, or with the game closed edit `data\<title id>\settings.ini` in the package folder,
under `[untested]` (back the file up first):

| Setting | Value | Setting | Value |
|---|---|---|---|
| `lod_scale` | `0.25` | `water_quality` | `low` |
| `grass_lod` | `0.25` | `water_lighting_quality` | `low` |
| `small_cull_threshold` | `4` | `water_reflection_ssr` | `off` |
| `decoration_resolution_shift` | `3` | `water_simulation_quality` | `low` |
| `tree_quality` | `low` | `water_surface_wave_sim_quality` | `low` |
| `imposter_quality` | `low` | `deepsurface_quality` | `low` |
| `vehicle_hd_count` | `0` | `particle_quality` | `low` |
| `ped_max_texture_quality` | `low` | `volumetrics_quality` | `low` |
| `ped_prop_max_texture_quality` | `low` | `timecycle_quality` | `low` |
| `weapon_max_texture_quality` | `low` | `pom_quality` | `low` |
| `hair_gpu_memory_budget` | `low` | `directional_screen_space_shadow_quality` | `0` |
| `fur_display_quality` | `low` | `world_height_shadow_quality` | `0` |
| `map_msaa` | `off` | | |

Keep "Volumetric full resolution" on: it is what removes the pink/blue fringes, and the numbers
above include its cost. To undo, set the values back to `default`.

## Quick start

1. Needs a CPU with AVX2 (Intel Haswell / AMD Zen or newer).
2. Download the release zip and extract it: it is a complete `Larp\` folder.
3. Run `configure.cmd` once and select your own unpacked game folder.
4. Laptops / integrated graphics: Windows Settings → System → Display → Graphics → add
   `Larp\bin\larp.exe` → **High performance**.
5. Start `series-s.cmd`. The first start compiles all shaders (20–30 minutes; also after an
   update); input is held until the counter reaches 100 %.
6. In F10: FSR upscaler, FSR frame generation 2×, "AMD Anti-Lag 2.0" on.

Starting settings are in `bin\launch.ps1`; every `LARP_*` switch is described in
[docs/environment-variables.md](docs/environment-variables.md). To turn ray tracing back on, comment
out the `LARP_RT` line there.

## What this build adds

Our own fixes, on top of the ports credited below:

- **AMD Anti-Lag 2.0 (DX12)** with the FidelityFX frame generation swap chain. F10 → "AMD Anti-Lag
  2.0"; `Alt+Shift+L` shows AMD's latency monitor.
- **No HUD ghosting with frame generation** (`LARP_FSR_PROXY=1`): the HUD, cutscene bars and F9/F10
  panels are composed over real and generated frames.
- **RDNA 2 crashes (`0x887A0006`)**: first cutscene
  ([larp-amd#13](https://github.com/iceboerg00/larp-amd/issues/13)) and the hang with ray tracing off.
- **8 GB VRAM**: smaller copy slabs when memory is tight, capped spare texture-pool blocks; since
  1.4.0, small host copies share heaps (#1717, #3169) and empty pool heaps are handed back while the
  card is over its budget (part of #2712, `LARP_OVERBUDGET_RECLAIM`).
- **Native FP16 shader math** (#759, `LARP_NATIVE_FP16=1` in `launch.ps1`) on cards that report
  16-bit shader ops. Set it to `0` if you see new artefacts.
- **Pink/blue fringes** around water behind foliage, fences or people
  ([larp#577](https://github.com/larpcity/larp/issues/577)): F10 → "Volumetric full resolution" →
  on. It cleared them on our RX 6650 XT.
- **RDNA 2 defaults**: three upstream ports that measured slower here are opt-in
  (`LARP_UNIFORM_LOADS=1`, `LARP_KEPT_SWEEP=1`, audio FTZ/DAZ), as is the empty host-list skip
  (`LARP_SKIP_EMPTY_LISTS=1`).
- Smaller fixes: the `LARP_WORLD_DIST_SCALE` LOD multiply, D3D12 error 1331 on texture barriers.

Each release's notes in [release-notes/](release-notes/) list the details and switches.

## Credits

Built on **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors,
**[gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)** and its contributors, and the
RDNA 2 fixes of **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)**. Also
**[Darner](https://github.com/tyr0nsur/Darner)** and contributors, as credited upstream, and
**[XCL](https://github.com/ivall/xcl)** by ivall (`GPL-2.0-only`), a behavioural reference upstream
with no code from it.

<details>
<summary><b>Ported pull requests and commits</b> (author and source of every port)</summary>

| Source | Author | What |
|---|---|---|
| [gamingwithhomie/larp#388](https://github.com/gamingwithhomie/larp/pull/388) | gaut33680-sudo | `LARP_HEAP_MB` smaller placed-buffer heaps |
| [gamingwithhomie/larp#392](https://github.com/gamingwithhomie/larp/pull/392) | Lakanya | Clamp loose WC windows (chase stutters) |
| [gamingwithhomie/larp#393](https://github.com/gamingwithhomie/larp/pull/393) | Lakanya | Tighter VRAM pools on ≤ 8 GB cards |
| [gamingwithhomie/larp#464](https://github.com/gamingwithhomie/larp/pull/464) | Lakanya | Targeted RT UAV barriers, async sweep |
| [gamingwithhomie/larp#435](https://github.com/gamingwithhomie/larp/pull/435) | nikitronick-crypto | `LARP_KEEP_USED` pipelines across runs |
| [gamingwithhomie/larp#515](https://github.com/gamingwithhomie/larp/pull/515) | HolyRoses | XMA decoding without mixer stalls |
| [gamingwithhomie/larp#526](https://github.com/gamingwithhomie/larp/pull/526) | ZerefDragnee1l | DirectStorage HoL, `xmem` reuse, less contention |
| [gamingwithhomie/larp#457](https://github.com/gamingwithhomie/larp/pull/457) | ZerefDragnee1l | `cbufferLoadLegacy` row clamp, `WaveSize(64)` on AMD, water LDS sync |
| [gamingwithhomie/larp#595](https://github.com/gamingwithhomie/larp/pull/595) | brunofgmag | Empty texture heaps stay mapped |
| [gamingwithhomie/larp#597](https://github.com/gamingwithhomie/larp/issues/597) (issue) | murraydylan77-commits | `v_interp_p2_f16` fix (blocky smoke/fire/blood) |
| [gamingwithhomie/larp#591](https://github.com/gamingwithhomie/larp/pull/591) | rlenci99 | F10 screen effects: depth of field, vignette, dark edges (from Darner) |
| [gamingwithhomie/larp#604](https://github.com/gamingwithhomie/larp/pull/604) | Luislariosss | Pooled host copies on AMD (`LARP_COPY_SLAB`) |
| [gamingwithhomie/larp#608](https://github.com/gamingwithhomie/larp/pull/608) | professional-pussy-eater | Less CPU in command recording and submission |
| [gamingwithhomie/larp#613](https://github.com/gamingwithhomie/larp/pull/613) | muhammed-aksoy | Pause menu: Exit Game |
| [gamingwithhomie/larp#614](https://github.com/gamingwithhomie/larp/pull/614) | H-Bole | Darner-style F9 performance panel, 6 positions |
| [gamingwithhomie/larp#615](https://github.com/gamingwithhomie/larp/pull/615) | professional-pussy-eater | Fewer tile-unmap stalls and upscaler reset hitches |
| [gamingwithhomie/larp#623](https://github.com/gamingwithhomie/larp/pull/623) | professional-pussy-eater | Faster RT BVH builds, compaction and lookups |
| [gamingwithhomie/larp#627](https://github.com/gamingwithhomie/larp/pull/627) | KelboLive | F10 close-game action, classic display mode |
| [gamingwithhomie/larp#637](https://github.com/gamingwithhomie/larp/pull/637) | ZerefDragnee1l | Black squares on water, local-light NaNs |
| [gamingwithhomie/larp#638](https://github.com/gamingwithhomie/larp/pull/638) | ZerefDragnee1l | Purple tints, HDR NaNs, CubeArray, d16, 3D mip tail |
| [gamingwithhomie/larp#639](https://github.com/gamingwithhomie/larp/pull/639) | ZerefDragnee1l | Stability: TDR hangs, use-after-free, out-of-bounds hazards |
| [gamingwithhomie/larp#641](https://github.com/gamingwithhomie/larp/pull/641) | ZerefDragnee1l | VRAM: idle sweeps, mip store cap, RT/placed leaks |
| [gamingwithhomie/larp#642](https://github.com/gamingwithhomie/larp/pull/642) | ZerefDragnee1l | RAM: capped idle caches, blob leaks |
| [gamingwithhomie/larp#644](https://github.com/gamingwithhomie/larp/pull/644) | ZerefDragnee1l | CPU: x86-64-v3 + fat LTO, fewer lock/COM hotspots |
| [gamingwithhomie/larp#645](https://github.com/gamingwithhomie/larp/pull/645) | ZerefDragnee1l | GPU: scoped UAV barriers, waitable pacing, FXC/DXC flags |
| [gamingwithhomie/larp#654](https://github.com/gamingwithhomie/larp/pull/654) | beamdotdev | Sound threads in Windows' Pro Audio class |
| [gamingwithhomie/larp#655](https://github.com/gamingwithhomie/larp/pull/655) | RussianSanta12 | Device made on the high-performance GPU |
| [gamingwithhomie/larp#665](https://github.com/gamingwithhomie/larp/pull/665) | snakeed | Sampler record in a view heap becomes a null view |
| [gamingwithhomie/larp#667](https://github.com/gamingwithhomie/larp/pull/667) | snakeed | Lock-free DirectStorage enqueue, kept read buffers, `LARP_DSTORAGE_IO` |
| [gamingwithhomie/larp#668](https://github.com/gamingwithhomie/larp/pull/668) | snakeed | 2M view heap (`heap-2097152`) and integer view marks (`LARP_VIEW_HEAP=1m` fallback) |
| [gamingwithhomie/larp#669](https://github.com/gamingwithhomie/larp/pull/669) | snakeed | Survive driver compiler crashes on pipeline worker threads |
| [gamingwithhomie/larp#676](https://github.com/gamingwithhomie/larp/pull/676) | ajcorrea | `LARP_RT=off\|hardware` switch (`off` is the default here since 1.3.1, after our empty-structure fix) |
| [gamingwithhomie/larp#687](https://github.com/gamingwithhomie/larp/pull/687) | MoonYueya | Coalesce concurrent shader cache misses |
| [gamingwithhomie/larp#709](https://github.com/gamingwithhomie/larp/pull/709) | deebsy | Fix range allocator slot-ensure race (long-session freeze, `-1` link crash) |
| [gamingwithhomie/larp#710](https://github.com/gamingwithhomie/larp/pull/710) | XG2020 | Fix conflicting writes to shadow tile flags |
| [gamingwithhomie/larp#713](https://github.com/gamingwithhomie/larp/pull/713) | LightzzN0C0DE | AMD: reserve headroom under 4 GiB so large `DxcCache` does not block boot |
| [gamingwithhomie/larp#825](https://github.com/gamingwithhomie/larp/pull/825) | mikakod | Clear unread padding on placed views (fixes long-session leak / audio stutter) |
| [gamingwithhomie/larp#995](https://github.com/gamingwithhomie/larp/pull/995) | Logan1h | Gate `rt_counts` atomics (`LARP_RT_COUNTS`) & skip procedural primitives in RT shaders |
| [gamingwithhomie/larp#996](https://github.com/gamingwithhomie/larp/pull/996) | ambrosia-works | Process/thread priorities: title idle ahead of idle CPUs, pipeline workers behind |
| [gamingwithhomie/larp#997](https://github.com/gamingwithhomie/larp/pull/997) | ambrosia-works | 3D volume format views keep alias copy by default (`LARP_CAST_VOLUMES=1` opt-in) |
| [gamingwithhomie/larp#1010](https://github.com/gamingwithhomie/larp/pull/1010) | Geckomacabre | Save Photo Mode photos as PNG (`XAppCaptureTakeScreenshot`) |
| [gamingwithhomie/larp#1014](https://github.com/gamingwithhomie/larp/pull/1014) | SteamEngineAmur | Adaptive gate watch, lock-free `WAITING` fast path, `VecDeque` drain in `queue` |
| [gamingwithhomie/larp#1017](https://github.com/gamingwithhomie/larp/pull/1017) | Doffi4 | Adaptive 8 GB D3D12MA 5-pool sizing (`LARP_TEX_BLOCK_MB`), alias residency HIGH, `LARP_MEM_LOG` |
| [gamingwithhomie/larp#1025](https://github.com/gamingwithhomie/larp/pull/1025) | SteamEngineAmur | Eliminate `O(|H|×|F|)` `Held::retain` and hot-path `Vec`/`Arc` allocs in `finals` |
| [gamingwithhomie/larp#1033](https://github.com/gamingwithhomie/larp/pull/1033) | owsware | Fix scalar `R32_UINT` UAV typing in `CS_ShadowTileClassify` |
| [gamingwithhomie/larp#758](https://github.com/gamingwithhomie/larp/pull/758) | ExzoTikStyle | Native DXIL `Ubfe`/`Ibfe`, integer min/max/med3, u24 mask |
| [gamingwithhomie/larp#782](https://github.com/gamingwithhomie/larp/pull/782) | ExzoTikStyle | DXIL LICM, redundant barrier elimination, handle hoisting |
| [gamingwithhomie/larp#772](https://github.com/gamingwithhomie/larp/pull/772) | Bud-Open | Fewer redundant Wave32 barriers and LDS syncs |
| [gamingwithhomie/larp#773](https://github.com/gamingwithhomie/larp/pull/773) | Bud-Open | Wave32 mesh `LocalSize=32` folding (`LARP_MESH_LS32`), mesh `v_mbcnt(-1)` fold |
| [gamingwithhomie/larp#1278](https://github.com/gamingwithhomie/larp/pull/1278) | Bud-Open | Hoist invariant 3×4 transform loads out of the RT `TRIANGLES` loop |
| [gamingwithhomie/larp#1065](https://github.com/gamingwithhomie/larp/pull/1065), [#1066](https://github.com/gamingwithhomie/larp/pull/1066) | biega-dev | Root constant updates limited to the changed words; no overlap sort for ordered disjoint copies |
| [gamingwithhomie/larp#1161](https://github.com/gamingwithhomie/larp/pull/1161), [#1169](https://github.com/gamingwithhomie/larp/pull/1169), [#1188](https://github.com/gamingwithhomie/larp/pull/1188) | Logan1h | Earlier copy fence signal, thread-local table layouts, cached stencil-twin footprints |
| [gamingwithhomie/larp#911](https://github.com/gamingwithhomie/larp/pull/911), [#778](https://github.com/gamingwithhomie/larp/pull/778), [#809](https://github.com/gamingwithhomie/larp/pull/809), [#1096](https://github.com/gamingwithhomie/larp/pull/1096), [#1127](https://github.com/gamingwithhomie/larp/pull/1127), [#1183](https://github.com/gamingwithhomie/larp/pull/1183) | vanya890 | Pipeline subobject fixes, loader instruction-cache flushes, DRED on non-submit failures, borrowed release ranges, compact byte-slot indices, mip borrow while detiling, APU heap range check, fault scratch reuse, HUD settings localization, performance preset (`cacf428`) |
| [gamingwithhomie/larp#939](https://github.com/gamingwithhomie/larp/pull/939) | morphberry | Rebuild a placed view's slot at the title's create |
| [gamingwithhomie/larp#905](https://github.com/gamingwithhomie/larp/pull/905) | Lakanya | Unpin stale kept VRAM slots (opt-in here, `LARP_KEPT_SWEEP=1`) |
| [gamingwithhomie/larp#1143](https://github.com/gamingwithhomie/larp/pull/1143) | LionelDerBoven | Audio FTZ/DAZ (opt-in here) and XMA without heap traffic |
| [gamingwithhomie/larp#1001](https://github.com/gamingwithhomie/larp/pull/1001) | ambrosia-works | Wave-uniform scalar loads in compute programs (opt-in here, `LARP_UNIFORM_LOADS=1`) |
| [gamingwithhomie/larp#1419](https://github.com/gamingwithhomie/larp/pull/1419) | weidana678-star | Descriptor reader spins longer (32 → 2048) before sleeping |
| [gamingwithhomie/larp#1396](https://github.com/gamingwithhomie/larp/pull/1396) | xstraok | Fewer instructions around raw and constant loads |
| [gamingwithhomie/larp#1347](https://github.com/gamingwithhomie/larp/pull/1347) (`9680c0b`, `214411c`) | Kal0s-design | A descriptor joined after a per-lane skip is made wave-uniform, only in groups of one console wave (deadlock fix) |
| gamingwithhomie/larp `amd-test` (`1a4d2dc`, [#1042](https://github.com/gamingwithhomie/larp/pull/1042)) | Arno500 | RT shadow rays trace a light record's slot only when it shows a structure (RDNA 2 world-entry crash) |
| gamingwithhomie/larp `amd-test` (`f8141d2`) | Logan | `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` on translated RayQuery |
| gamingwithhomie/larp `amd-test` (`a27760f`, `7fa542a`, [#1039](https://github.com/gamingwithhomie/larp/pull/1039)) | gamingwithhomie, Bios2000 | `LARP_NO_LIVE_QUADS`, on by default on AMD under Windows |
| gamingwithhomie/larp `amd-test` (`470523c`) | gamingwithhomie | Driver compiler guard scoped to `amdxc64.dll`, crash strikes in `warm-bad.txt`, bounded worker replacements, F10 120/240 fps cap |
| gamingwithhomie/larp `v1.2.0` ([#1092](https://github.com/gamingwithhomie/larp/pull/1092), [#1140](https://github.com/gamingwithhomie/larp/pull/1140): `5ed69ae`, `17f7c2f`, `5da0942`, `2c7209f`) | SteamEngineAmur | Faster shader translation, same output |
| gamingwithhomie/larp `main` (`0a931de`, `9370d0d`) | SteamEngineAmur | Lock-free `RangeSet` for heap queries |
| gamingwithhomie/larp `main` (`b274006`, `655fba0`, `b76c36c`, `fbd0f96`) | ZerefDragnee1l | Series S 1080p swap chain under a 4K UI, sub-4K Series X shorthands, game TAA bypass under an external upscaler, mode 7 fallback |
| gamingwithhomie/larp `main` (`890da1d`, `515b52a`, `79b21d9`) | Logan | Borderless fixes (DSC monitors, −1px scope, taskbar cover) |
| gamingwithhomie/larp `main` (`a3e5531`) | unluckiestly | `draw::Built` pool reuse, trailing placed-descriptor zeroing |
| gamingwithhomie/larp `main` (`69d088d`) | ABDULKADİR ATEŞ | APU heap kept in the working set (`LARP_AUDIO_LOCK`) |
| gamingwithhomie/larp `main` | gamingwithhomie | Kept mip cap (`LARP_KEPT_MIPS_MB`), memory line and `LARP_MEMORY_ORPHANS` (#468), staged view reaper, pipeline cache folder (#512), DualSense trigger release (#875), 250 ms pipeline wait log, direct mouse camera |
| gamingwithhomie/larp `main` | mikakod | Cap ownerless placed views (`LARP_OWNERLESS_VIEWS`) |
| gamingwithhomie/larp `main` | Kal0s-design, Sanjeev Kumar | Null view kinds (raw/float) and tests; `zip-logs` and `settings.ini` encoding fixes |
| gamingwithhomie/larp `main` | smacket-dev | Shadow window checks, typed views on the fed heap's grid |
| gamingwithhomie/larp `main` | az1111mb | Bounded descriptor reader spinning |
| gamingwithhomie/larp `main` | Reece | Each buffer object sent up once per submission |
| gamingwithhomie/larp `main` | nathan | AVX2 `changed_runs` diffing |
| [VGLALALA/ReVictory-RDNA3#95](https://github.com/VGLALALA/ReVictory-RDNA3/pull/95) | VGLALALA | Empty host-list skip (opt-in here), FSR 4 Lite via a `fidelityfx` folder |
| [VGLALALA/ReVictory-RDNA3#78](https://github.com/VGLALALA/ReVictory-RDNA3/pull/78) | ending3729 | Wave32 `cndmask` console lane |
| [lobomfz/VIctory-xmem#683](https://github.com/lobomfz/VIctory-xmem/pull/683) | erkexzcx | Lanes outside EXEC follow a scalar compare (boat rectangles) |
| [lobomfz/VIctory-xmem#680](https://github.com/lobomfz/VIctory-xmem/pull/680) | chefulano | Inspect/override native RAGE 9 graphics settings (`LARP_RAGE_SETTINGS`) |
| [SpaYco/OceanDrive](https://oceanport.site/SpaYco/OceanDrive) (`4a03cec`, `88b17e0`) | SpaYco | Static root CBV/SRV data (opt-in here); no build path in the binary |
| [iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd) 4.5.1 (`a3c5441`) | larp-amd | Card-backed windows not let go after 2 s (RX 6800 XT fault, larp-amd#236) |
| [lobomfz/VIctory-xmem#661](https://github.com/lobomfz/VIctory-xmem/pull/661) | tevanc14 | Shared XMA2 scale factor tables |
| [iceboerg00/larp-amd#18](https://github.com/iceboerg00/larp-amd/pull/18) | 9070XT-enjoyer | FidelityFX swap chain pacing (`LARP_FSR_PROXY`) |
| [iceboerg00/larp-amd#61](https://github.com/iceboerg00/larp-amd/pull/61) | hsiebsudbdu | Unify pixel-shader discard exits |
| [ReTerryDavis/ReVIctory#87](https://github.com/ReTerryDavis/ReVIctory/pull/87) | JonasGMorsch | FSR frame generation on async compute |
| [ReTerryDavis/ReVIctory#113](https://github.com/ReTerryDavis/ReVIctory/pull/113) | SovietBearz0r | Opt-in RAGE 9 shadow/LOD switches |
| [ReTerryDavis/ReVIctory](https://github.com/ReTerryDavis/ReVIctory) | ReVIctory contributors | `LARP_VIGNETTE=0` (post-FX vignette) |
| [wizard369op/wizardslop `e32cea6`](https://github.com/wizard369op/wizardslop/commit/e32cea6) | wizard369op | RDNA 2: first-lane heap reads in pixel programs only |
| larpcity/larp #1165 (closed, `596c4f63`), parts 1 and 3 | professional-pussy-eater | Cross-queue fence waits ordered on the host GPU timeline (`LARP_FENCE_GPU_ORDER`), 4-row texture detiling, failing HRESULT on a timed-out null-event wait |
| [larpcity/larp#1509](https://github.com/larpcity/larp/pull/1509), [#1511](https://github.com/larpcity/larp/pull/1511) | yarraklar | Coalesced `rawBufferLoad.f32`, bounded `UMin` folds; fewer `v_mul_legacy_f32` zero guards |
| [larpcity/larp#759](https://github.com/larpcity/larp/pull/759) | ExzoTikStyle | Native SM 6.2 FP16 lowering where the card supports it (`LARP_NATIVE_FP16`) |
| [larpcity/larp#1717](https://github.com/larpcity/larp/pull/1717) | eipastel | Small GPU-owned host copies in shared heaps (`LARP_OWNED_SLAB`) |
| [larpcity/larp#3169](https://github.com/larpcity/larp/pull/3169) | Kicsizee | Small host copies packed four to a 256 KiB heap on AMD (`LARP_PACK_COPIES`) |
| [larpcity/larp#2712](https://github.com/larpcity/larp/pull/2712) (pools part) | huangzhuoyue | Empty pool heaps handed back over the card's budget (`LARP_OVERBUDGET_RECLAIM`) |
| [larpcity/larp#1000](https://github.com/larpcity/larp/pull/1000) | ambrosia-works | F9 memory row reads private bytes |
| [larpcity/larp#1329](https://github.com/larpcity/larp/pull/1329) | ZOThings | Swap chain made again when its window is destroyed |
| [larpcity/larp#1492](https://github.com/larpcity/larp/pull/1492) | smacket-dev | Queue suspend/resume answered |
| [larpcity/larp#1070](https://github.com/larpcity/larp/pull/1070) | biega-dev | Last writer kept for repeated identical copy spans |
| [larpcity/larp#1200](https://github.com/larpcity/larp/pull/1200), [#1596](https://github.com/larpcity/larp/pull/1596), [#1602](https://github.com/larpcity/larp/pull/1602), [#1587](https://github.com/larpcity/larp/pull/1587) | eyyun | Idle query mutex skip; title views seqlock; heap feed coalescing; watch fast paths |
| [larpcity/larp#1277](https://github.com/larpcity/larp/pull/1277), [#1640](https://github.com/larpcity/larp/pull/1640) | Bud-Open, hederbrian | Quad mask pipeline variants never hold the frame |
| [larpcity/larp#1662](https://github.com/larpcity/larp/pull/1662) | vanya890 | Mip detile scratch reused across slices |
| [larpcity/larp#983](https://github.com/larpcity/larp/pull/983) | Kal0s-design | Menu-changed settings keep their inline comment |
| [SpaYco/OceanDrive](https://oceanport.site/SpaYco/OceanDrive) (`ae7291a`) | SpaYco | RT shadow controls in the F10 Picture tab |

The commit that brought each change in names the pull request it came from. Upstream authorship
is kept in the git history.

</details>

## Building from source

Windows 10/11 x64, Rust (pinned in `rust-toolchain.toml`), Visual Studio 2022 C++ Build Tools and
the Windows 10/11 SDK (`dxc.exe`).

```powershell
cargo build --release -p larp
# copy target\release\larp.exe into Larp\bin\ and target\shader-replace\* recursively (including heap-2097152\) into Larp\bin\shader-replace
```

The upstream README (setup, troubleshooting, exit codes, controls) is in
[docs/upstream-README.md](docs/upstream-README.md).

## License

Licensed under **GPL-3.0-or-later**, as upstream. See [LICENSE](LICENSE). The third-party
libraries in release packages are under their own licenses, not the GPL; each package lists them
with their notices in `THIRD-PARTY-NOTICES.txt`: AMD FidelityFX (`bin\fsr`, MIT), Microsoft's
DirectX 12 Agility SDK runtime (`bin\D3D12\D3D12Core.dll`) and Visual C++ runtime, and SDL 3
(`bin\SDL3.dll`, zlib). Packages carry no NVIDIA DLSS files: their license does not allow
distribution with GPL software, and DLSS needs an NVIDIA card. On an NVIDIA card, use upstream.
