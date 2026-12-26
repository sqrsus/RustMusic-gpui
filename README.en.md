**Language / 语言**: [简体中文](README.md) | [English](README.en.md)

# RGmusic 🎵

A native desktop music player built entirely in **Rust + GPUI** — no WebView, no Node toolchain. The playback engine, business core, and UI are all Rust; the shipping release currently targets **Windows x64**.

![Release](https://img.shields.io/badge/release-v0.6.0-f0a24a) ![Rust](https://img.shields.io/badge/Rust-1.87%2B-DEA584?logo=rust&logoColor=white) ![GPUI](https://img.shields.io/badge/GPUI-0.3-9CA2F3) ![Platform](https://img.shields.io/badge/platform-Windows-0078D6) ![License](https://img.shields.io/badge/license-Apache--2.0-blue)

![RGmusic v0.6.0 Four UI Themes Showcase](docs/images/themes-showcase-en.webp)

### 🐏 Year of the Sheep · Dual-Mode Dynamic Theme

**Vermilion Blossom** (Light) and **Moonlit Jade** (Dark) combine original ink-landscape artwork with hairline gold filigree. The Now Playing stage features a jade astrolabe, cloud-striding sheep, and soaring cranes driven by live FFT audio energy, with an independent stage-motion toggle.

![Year of the Sheep Light and Dark Modes](docs/images/sheep-dual-en.webp)

## ✨ Features

![RGmusic Core Capabilities Overview](docs/images/features-overview-en.png)

| Area | Highlights |
| --- | --- |
| **Pure-Rust Playback Engine** | Zero-FFmpeg decoding via `symphonia` (MP3 / FLAC / WAV / OGG / M4A / AAC / ALAC / Bilibili DASH fMP4), `O(1)` seeking, seamless local track preloading, 10-band EQ + anti-clipping + WSOLA pitch-preserving speed, **real-time loudness leveling for Bilibili**, hot-swappable output devices, and **Windows WASAPI Exclusive passthrough** |
| **Multi-Source Library & ID** | Local library (`rayon` parallel incremental scan, folder watcher, built-in tag editor); NetEase / QQ Music / Kugou (search, charts, playlists, per-source quality, QR login); Bilibili / Navidrome; direct URLs & batch downloads; **NetEase AFP + Shazam song recognition** |
| **Word-Synced & Desktop Lyrics** | `.lrc` / embedded tags / `yrc` / `QRC` / `KRC` karaoke, official bilingual translations, auto matching for local tracks; **Full-Screen Now Playing, Floating Desktop Overlay, Windows Direct2D Taskbar Lyrics** |
| **Themes & Skins** | **Four UI Themes** (Standard / Skeuomorphic / Liquid Glass / Year of the Sheep) × Light & Dark, custom accent color, **15 built-in skin artworks** (including 36-band FFT Vinyl) + custom image skins, skin opacity & audio-reactivity toggle |
| **OS Integration & Security** | Windows SMTC / native `RegisterHotKey` global shortcuts / system tray / single-instance guard; OS keyring credential storage; **SHA-256 + Ed25519 (`.sig`) verified auto-updater** |

<details>
<summary><b>Expand shortcuts & implementation notes</b></summary>

### Shortcuts
- **In-App**: `Space` Play/Pause, `Ctrl + ←/→` Prev/Next, `←/→` Seek ±5s, `↑/↓` Volume, `M` Mute, `L` Desktop Lyrics, `Ctrl + F` Focus Search, `Ctrl + K` Cross-Source Quick Search.
- **Windows Global Hotkeys**: Native Win32 `RegisterHotKey`, functional from any foreground app while minimized to tray.

### Sources & Updates
- **NetEase / QQ Music / Kugou**: Multi-category search, live suggestions, charts, playlists, per-source audio quality respecting account entitlements, QR sign-in.
- **Bilibili & Navidrome**: Keyword search, BV / short links, creator spaces & favorites, subtitles as lyrics, QR sign-in, downloads; Navidrome Subsonic / OpenSubsonic support.
- **Song Recognition**: WASAPI Loopback or microphone capture with NetEase AFP primary engine + Shazam fallback.
- **Local Library**: SQLite WAL, `mtime`/`size` incremental scan, live folder watcher, embedded tag editing, deduplicated cover cache.
- **Verified Updates**: Default update repo is `sqrsus/RustMusic-gpui`, overridable via `RGMUSIC_UPDATE_REPO` (`owner/name`).

</details>

## 🏗️ Architecture

![RGmusic GPUI Architecture](docs/images/architecture-en.png)

**Why GPUI**: A pure-Rust Cargo Workspace (`rgmusic-core` business core + `rgmusic-platform` OS adapters + `rgmusic-app` GPUI UI) rendering directly through DirectX 11, with no WebView2 / Chromium / Node runtime.

<details>
<summary><b>Expand project directory structure</b></summary>

```text
├── Cargo.toml / Cargo.lock       # Workspace manifest & lockfile
├── crates/
│   ├── rgmusic-core/           # UI-agnostic core
│   │   ├── src/api/              #   Stable API surface for the UI
│   │   ├── src/engine/           #   Playback core, output hot-swap, WASAPI exclusive, stream cache
│   │   ├── src/eq/               #   10-band EQ, anti-clip, loudness leveling, WSOLA
│   │   ├── src/db/               #   SQLite WAL (tracks / playlists / online / settings)
│   │   ├── src/library/          #   Local scanner, tags & covers
│   │   ├── src/netease/ qq/ kugou/ bilibili/ navidrome.rs
│   │   ├── src/recognize/        #   Song recognition (AFP + Shazam)
│   │   ├── src/updater.rs        #   GitHub Release updater & Ed25519 verification
│   │   └── examples/asset_signer.rs  # Offline .sig signer
│   ├── rgmusic-platform/       # Tray, hotkeys, SMTC, single instance, taskbar lyrics
│   └── rgmusic-app/            # GPUI desktop shell & UI
│       ├── assets/               #   Built-in skin artworks, sheep artwork & installer icon
│       ├── shaders/              #   Precompiled GPUI shaders (.cso)
│       └── src/                  #   MainWindow, theme/skins, texture cache, CoreService, settings
├── docs/                         # Migration plan, API mapping & showcase images
├── installer/                    # Windows Inno Setup script, build script & release notes
└── .github/workflows/            # CI (3-platform Cargo checks) & Release (Windows draft build)
```

</details>

## 📦 Download & Install

Head to [Releases](https://github.com/sqrsus/RustMusic-gpui/releases/latest) (see [DOWNLOAD.en.md](DOWNLOAD.en.md)):

| Platform | Architecture / Notes | Installer Filename | Auto-Update |
| --- | --- | --- | --- |
| **Windows** | 10 / 11 x64 (Inno Setup installer) | `RGmusic_<version>_x64-setup.exe` | ✅ Verified silent upgrade |

> Linux and macOS platform completion and packaging are tracked under P8 in `docs/GPUI-MIGRATION-PLAN.md`; CI currently verifies compilation and unit tests on those platforms.

## 🚀 Development & Build

Requirements: Rust **1.87+** (latest stable). On native Windows builds, MinGW `windres` embeds the icon and PE version resource; if unavailable, resource embedding is skipped automatically.

```bash
cargo test --workspace --locked                       # Full unit test suite (matches CI)
cargo run -p rgmusic-app -- --demo                  # Offline fixture preview
cargo build -p rgmusic-app --release --locked       # Release build (target/release/rgmusic.exe)
```

Windows installer and offline signature (requires [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

Outputs the installer and `.sig` to `installer/output/`; pass `-SkipBuild` to repackage. Pushing a `v<version>` tag triggers `release.yml` to build the Windows installer into a draft Release; the maintainer signs it offline with `installer/signing.key` before publishing.

> Rust tests marked `#[ignore]` require network access or local app data and are skipped by default.

## ⚖️ Sources & Copyright

NetEase Cloud Music, QQ Music, and Kugou integrations access each platform solely using your own account according to your existing entitlements, and **contain no features to bypass VIP or copyright restrictions**. Please support licensed music.

## 📌 Roadmap

- [ ] Queue drag-to-reorder, taskbar lyrics text overlay
- [ ] Linux / macOS windows, desktop lyrics & packaging (P8)
- [x] Four UI themes and 15 built-in skin artworks (P6)
- [x] Full GPUI migration and Windows Cargo / Inno Setup release pipeline (P7)

## 📄 License

Released under the [Apache-2.0](LICENSE) license.

`crates/rgmusic-core/src/qrc.rs` (QQ QRC encrypted lyrics decoder) is adapted from the open-source [navidrome-lyrics-plugin](https://github.com/J0R6IT0/navidrome-lyrics-plugin) (MIT), integrated under Apache-2.0 while preserving the original copyright header.
