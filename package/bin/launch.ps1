# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on
# -Intro, which keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (configure.cmd writes it), the frame-rate cap and the
# stream budget from options.ini, both in the package's folder, at each launch. The shader cache, the
# game's saves and settings, and the log stay there too: cache\, data\, logs\play.log (written anew at
# each launch).
param([switch]$Intro, [switch]$SeriesS, [switch]$Preload)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: run configure.cmd first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run configure.cmd again" }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
$opt = @{ frame_rate = '60'; stream_budget = 'default' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
if ($opt['frame_rate'] -notin '30', '40', '60') {
    throw "${ini}: frame_rate is 30, 40 or 60, not $($opt['frame_rate'])"
}
if ($opt['stream_budget'] -notmatch '^(default|[1-9][0-9]{0,6})$') {
    throw "${ini}: stream_budget is default or a number of MB (as 2000), not $($opt['stream_budget'])"
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
# FSR 4 Lite (ReVictory-RDNA3#95, 5faa6fa): a FidelityFX build of your own in a `fidelityfx` folder
# (in the game's folder or beside bin\) with amd_fidelityfx_loader_dx12.dll in it is used in place of
# bin\fsr. Copy bin\fsr there and replace amd_fidelityfx_upscaler_dx12.dll with the build's; delete the
# folder to go back. Nothing third-party is shipped for it.
foreach ($own in (Join-Path $gameDir 'fidelityfx'), (Join-Path $here 'fidelityfx')) {
    if (Test-Path (Join-Path $own 'amd_fidelityfx_loader_dx12.dll')) {
        $env:LARP_FSR_PATH = $own
        Write-Host "FSR: own FidelityFX build from $own"
        break
    }
}
$env:LARP_FSR_VERSION = '4'
$env:LARP_FSR_AUTO_EXPOSURE = '0'
# Optional: uncomment if FSR 4 shadows look too dark/washed with AUTO_EXPOSURE=0:
# $env:LARP_FSR_PRE_EXPOSURE = '0.25'
$env:LARP_FSR_FG_VERSION = '3.1'
$env:LARP_FSR_PROXY = '1'
$env:LARP_FSR_FG_ASYNC = '1'
$env:LARP_HEAP_MB = '32'
$env:LARP_TEX_BLOCK_MB = '16'
$env:LARP_COMPUTE_NONUNIFORM = '0'
$env:LARP_SUBRENDER_WORKERS = '6'
$env:LARP_PIPELINE_WAIT_MS = '8'
$env:LARP_KEEP_USED = '1'
$env:LARP_KEEP_USED_MAX = '4096'
$env:LARP_DSTORAGE_STAGING_MB = '64'
# Pooled host copies on AMD; slabs shrink to 16 MiB on 8 GB cards:
$env:LARP_COPY_SLAB = '1'
# Measured slower on an RX 6650 XT at our fixed save point (06/12), so kept off here:
# #1001 wave-uniform scalar loads (23.2 vs 28.3 fps), #905 descriptor sweep (~3.5 fps),
# #1143 FTZ/DAZ (~2.6 fps; it targets audio crackle in long sessions).
$env:LARP_UNIFORM_LOADS = '0'
$env:LARP_KEPT_SWEEP = '0'
$env:LARP_DENORMALS = 'keep'
# Memory & audio stability (#468 orphaned numbered copies, 69d088d APU working-set lock):
$env:LARP_MEMORY_ORPHANS = '1'
$env:LARP_AUDIO_LOCK = '1'
# 1.4.0, measured on an RX 6650 XT (8 GB) driving the same route (see the README):
# native SM 6.2 FP16 shader math (#759) on cards that report 16-bit shader ops;
# empty buffer-pool heaps handed back while the card is over its memory budget (#2712, pools part).
# Small host copies share heaps on AMD cards by default (#1717 LARP_OWNED_SLAB, #3169 LARP_PACK_COPIES).
$env:LARP_NATIVE_FP16 = '1'
$env:LARP_OVERBUDGET_RECLAIM = '1'
# Opt-in, not on by default: skip host lists with nothing for the card (ReVictory-RDNA3#95; our
# must_run fix), and read-only root CBVs/SRVs static while set (OceanDrive 4a03cec; every pipeline
# compiles again the first time, not tested in game yet):
# $env:LARP_SKIP_EMPTY_LISTS = '1'
# $env:LARP_STATIC_ROOT_DATA = '1'
# Optional: uncomment to fall back to the 1M view heap or log VRAM allocations:
# $env:LARP_VIEW_HEAP = '1m'
# $env:LARP_MEM_LOG = '1'
# RAGE 9 GPU shadow trim & PostFX (byte-checked opt-in):
$env:LARP_SHADOW_CASCADES = '3'
# Host ray tracing off by default since 1.3.1: every ray the game traces misses, no RT structure is
# built (RX 6650 XT: 34.2 fps / p99 31.6 ms against 30.8 / 35.9 with it on, see the README).
# Comment this line out to bring RT shadows/reflections/GI back:
$env:LARP_RT = 'off'
# LARP_VIGNETTE left unset so F10 controls the vignette (uncomment to force it off):
# $env:LARP_VIGNETTE = '0'
# Optional: uncomment if you see horizontal screen tearing (e.g. non-FreeSync or above monitor Hz):
# $env:LARP_VSYNC = '1'
# Optional extra trims if you want even more GPU headroom:
# $env:LARP_SHADOW_DIST = 'low'
# $env:LARP_LOW_SHADOWS = '1024'
# $env:LARP_LOW_VOLUMETRIC = '1'
if ($Preload) { $env:LARP_PRELOAD = '1' }
$env:LARP_DS_TRIGGERS = '1'
# LARP_PROMPTS left unset so F10 controls the button icons (auto by default):
# $env:LARP_PROMPTS = 'auto'
$env:LARP_TRAINER = '1'
# Optional: uncomment for HDR10 output:
# $env:LARP_HDR = '1'

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
Set-Location $here
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "options.ini: $($opt['frame_rate']) frames a second, stream budget $($opt['stream_budget'])"
Write-Host "log:  $log"
$p = Start-Process -FilePath (Join-Path $bin 'larp.exe') -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
