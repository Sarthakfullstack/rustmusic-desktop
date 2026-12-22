<div align="center">

# RustMusic — Performance & Lyrics Fork

**Optimized fork of [larevuegeek/rustmusic-desktop](https://github.com/larevuegeek/rustmusic-desktop) (`v0.5.11`, native `karbon-ui` + Direct3D 11).**
Smaller binary, lower CPU/GPU/RAM footprint, fixed thumbnail & word-by-word lyrics sync, and a quieter Apple Music–inspired lyrics & stage interface.

[![Upstream](https://img.shields.io/badge/upstream-larevuegeek%2Frustmusic--desktop-22c55e)](https://github.com/larevuegeek/rustmusic-desktop)
[![Base](https://img.shields.io/badge/base-v0.5.11-22c55e)](https://github.com/larevuegeek/rustmusic-desktop/releases/tag/v0.5.11)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-22c55e)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-22c55e)](https://rustmusic.dev/downloads)

[**Upstream Website**](https://rustmusic.dev) · [**Branch `perf-fixes`**](https://github.com/Sarthakfullstack/rustmusic-desktop/tree/perf-fixes) · [**Changelog**](CHANGELOG.md) · [**License**](LICENSE)

</div>

---

## What Changed in This Fork

This branch (`perf-fixes`) builds on upstream **`v0.5.11`** — the native Rust UI (`karbon-ui`) release without WebView2 — and ships three focused commit groups:

### 1. Runtime Performance & Footprint (`47a3bc4`)
- **Smaller release binary:** Enabled `strip = true` and `lto = "thin"` in `[profile.release]` (`114.24 MiB` → **`84.77 MiB`**, `-25.8%`).
- **Tighter RAM ceilings:**
  - Lowered gapless next-track uncompressed PCM preload cap from `256 MiB` → **`96 MiB`** (still holds ~9 min stereo 44.1 kHz or ~4.2 min 96 kHz) and shrunk overshot `Vec` allocations.
  - Added `fb.shrink_to_fit()` on track stop/end so `FullBuffer` capacity returns immediately instead of staying reserved.
  - Lowered per-connection SQLite `cache_size` from `64 MB` → **`8 MB`** (avoids multiplying `64 MB × N` pool connections).
  - Lowered decoded cover cache budget from `128 MiB` → **`48 MiB`** and `max_in_flight` from `24` → **`8`**.
- **Smarter background polling & repaints:**
  - Changed Phase 6 audio-end polling from `5 ms` (200 Hz) throughout the entire track to **`50 ms`**, tightening to `5 ms` only in the final 2 seconds when a preloaded track is ready.
  - Slowed steady-state UI tick from `250 ms` → **`500 ms`** (`50 ms` while word-synced lyrics are visible).
  - Suppressed UI repaints while the window is minimized or hidden and snapped immediately back to live playback position on restore.

### 2. Bug Fixes & Word-by-Word Lyrics Sync (`058df8b`)
- **Thumbnail temp-file race fixed:** Replaced the shared `.part` and `.{pid}.tmp` filenames in `generate_thumbnail` and `blurred_cover` with a PID + atomic sequence counter, ensured parent directories exist (including artist `1x`/`2x` folders), handled concurrent rename completion cleanly, and added an 8-thread regression test (`concurrent_generate_thumbnail_has_no_temp_collision`).
- **Accurate word-by-word lyrics timing:**
  - Aligned `line.at` with the first word when a word begins slightly earlier than the line timestamp.
  - Clamped overlapping word `end_ms` values to the next word's `start_ms` so two words never highlight at the same time (+ regression test `overlapping_words_and_early_first_word_are_normalized`).
  - Switched active-line lookup from `take_while` to binary search (`partition_point`).
  - Lowered `FAST` tick to **`50 ms`** (`0.02 s` minimum step) and triggered `set_fast(...)` immediately when async LRCLIB word sync arrives.
  - Added a configurable **`lyrics_offset_ms`** setting (`-2000..=2000 ms`) for Bluetooth / DAC latency compensation.
  - Replaced multi-hue fallback wash gradients with a calm neutral graphite gradient.

### 3. Lyrics, Stage & App UI Polish (`954f6fe`)
- **Apple Music–inspired lyrics:** Left-aligned `26px` semibold lines in `LyricsTab` (matching calm hierarchy in `MiniLyrics`), smooth top/bottom fade mask, clean sung / active / upcoming word progression, no jittery per-line scaling, quiet metadata header, and an inline **Sync offset** (`−50 ms` / `Reset` / `+50 ms`) control inside the Lyrics `···` menu.
- **Quieter stage & app chrome:** Removed the giant radial glow behind the album cover, rainbow format pills, and bouncy `hover:scale` transforms from `NowPlayingStageBody`, `PanelBackdrop`, `SidePanelBody`, `Player`, and CSS stylesheets (`player.css`, `sidebar.css`, `home.css`, `detail.css`, `pages.css`).
- **Removed wasted GPU blur passes:** Dropped `backdrop-blur-xl` from 95–98% opaque popover menus, toasts, and banners, and cleared large decorative `blur-[60–130px]` / `blur-xl animate-pulse` blobs across library, home, and feedback views.

---

## Benchmarks

Measured on **Windows 11 Pro (Build 26300)** · AMD Ryzen 5 5500 (6C/12T) · 16 GB RAM · AMD Radeon RX 7600 · identical cold `/play` launches with 20-second steady-state sampling windows (`01_i_really_do_.flac`, 44.1 kHz / 16-bit FLAC for Windows 11 Media Player).

| Metric | Stock `v0.5.11` | **This Fork (`perf-fixes`)** | Win11 Media Player | Change vs Stock |
| --- | ---: | ---: | ---: | --- |
| **Executable size** | 114.24 MiB | **84.77 MiB** | 36.38 MB *(app dir)* | **-25.8%** |
| **CPU — Visible play** | 0.52% *(6.28% 1-core)* | **0.35%** *(4.18% 1-core)* | 0.62% *(7.39% 1-core)* | **-32.7%** |
| **CPU — Minimized play** | 0.20% *(2.39% 1-core)* | **0.02%** *(0.23% 1-core)* | — | **-90.0% (10× lower)** |
| **GPU Total — Visible** | 0.79% *(0.64% 3D + 0.15% Copy)* | **0.61%** *(0.51% 3D + 0.10% Copy)* | 0.00% | **-22.8%** |
| **GPU Total — Minimized** | 0.15% *(0.04% 3D + 0.11% Copy)* | **0.00%** *(0.00% 3D + 0.00% Copy)* | 0.00% | **-100%** |
| **VRAM — Visible / Min** | 93.45 / 71.70 MB | **88.95 / 85.95 MB** | 20.51 MB | **-4.8% visible** |
| **Shared GPU Mem — Visible** | 32.72 MB | **14.72 MB** | 0.91 MB | **-55.0%** |
| **RAM WS — Visible (Peak)** | 279.45 MB *(289.62)* | **251.05 MB** *(255.75)* | 151.04 MB | **-28.4 MB (-33.9 peak)** |
| **RAM WS — Minimized** | 273.65 MB | **245.73 MB** | — | **-27.9 MB** |
| **RAM Private — Visible (Peak)** | 398.91 MB *(419.55)* | **384.38 MB** *(391.32)* | 73.15 MB | **-14.5 MB (-28.2 peak)** |
| **RAM Private — Minimized** | 386.07 MB | **371.49 MB** | — | **-14.6 MB** |
| **Thumbnail race errors** | Repeating `os error 2` | **0** | — | **Fixed** |

> **Cold launch note:** Measured `204 ms` to `895 ms` depending on OS file cache / audio endpoint warmup (compared to `355 ms` stock and `608–1,088 ms` for Windows 11 Media Player).

---

## Core Features (from Upstream RustMusic)

- **Bit-perfect audiophile playback:** WASAPI exclusive (Windows), direct ALSA (Linux), CoreAudio hog mode (macOS).
- **High-res & DSD:** FLAC, ALAC, WAV, AIFF, MP3, AAC/M4A, OGG Vorbis, Opus (`libopus`), DSF, DFF (native DSD over DoP), multichannel SACD downmix, [rubato](https://github.com/HEnquist/rubato) resampling, ReplayGain, and gapless playback.
- **Library & tags:** Multi-profile incremental scanning, instant search (`Ctrl+K`), smart playlists, batch/spreadsheet tag workshop, cover lookup, and Deezer/MusicBrainz integration.
- **Lyrics:** Local `.lrc` / `.lyricsfile.yaml` sidecars, embedded tags, [LRCLIB](https://lrclib.net) line & word-by-word sync, printing, and live sync offset adjustment.
- **Network & OS integration:** Built-in DLNA/UPnP server, RustMusic Server / Subsonic / Navidrome / Jellyfin / Emby support, AirPlay & amp remote control, Windows SMTC / macOS Now Playing / Linux MPRIS, mini & micro players.

---

## Building from Source (Windows)

### Prerequisites
- [Rust](https://rustup.rs/) (stable toolchain)
- [CMake](https://cmake.org/) (required to compile `opusic-sys` / `libopus`)
- C/C++ toolchain (`llvm-mingw` / `gnullvm` or MSVC Build Tools)

### Build & Test
```powershell
git clone https://github.com/Sarthakfullstack/rustmusic-desktop.git
cd rustmusic-desktop
git checkout perf-fixes

# Run targeted unit tests for the changed modules
cargo test --lib -- lyricsfile mapper::player::lyrics thumbnail_helper app_state preload main_window

# Build the optimized, stripped release binary (target/release/rustmusic.exe)
cargo build --release --bin rustmusic
```

> **Note on `Cargo.lock`:** Upstream develops with a path-patched `../karbon-ui`; this branch intentionally keeps `Cargo.lock` untouched to stay clean for upstream PRs.

### Export UI Previews
RustMusic supports headless preview exports for checking UI changes:
```powershell
.\target\release\rustmusic.exe --export home.png
.\target\release\rustmusic.exe --export lyrics.png --open lyrics-words
.\target\release\rustmusic.exe --export stage.png --open lyrics:stage
```

---

## Verification

Targeted suite after the final changes:
```text
cargo test --lib -- lyricsfile mapper::player::lyrics thumbnail_helper app_state preload main_window
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; finished in 0.32s
```

---

## Credits & License

- Original project: [**RustMusic (`larevuegeek/rustmusic-desktop`)**](https://github.com/larevuegeek/rustmusic-desktop) by **LaRevueGeeK** ([rustmusic.dev](https://rustmusic.dev))
- UI framework: `karbon-ui`
- License: [**GPL-3.0-only**](LICENSE) — free, open-source, no account, no ads, no telemetry.
