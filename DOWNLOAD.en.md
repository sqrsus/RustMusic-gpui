**Language / 语言**: [简体中文](DOWNLOAD.md) | [English](DOWNLOAD.en.md)

# RGmusic Download Guide

Visit the [Releases page](https://github.com/sqrsus/RustMusic-gpui/releases/latest) and look under **Assets** at the bottom of the release.

## Quick Reference

| Operating System | Device / Architecture | File to Download | Notes |
| --- | --- | --- | --- |
| **Windows** | Windows 10 / 11 (64-bit x64) | `RGmusic_<version>_x64-setup.exe` | Inno Setup wizard; double-click and follow prompts. **No WebView2 Runtime required.** |

> Linux and macOS installers are not yet published (platform completion is tracked under P8 in `docs/GPUI-MIGRATION-PLAN.md`); CI currently verifies compilation and unit tests on those platforms.

## Files You Do Not Need to Download Manually

- **`*.sig` files** (e.g. `RGmusic_<version>_x64-setup.exe.sig`)  
  Ed25519 digital signatures used by the in-app auto-updater to verify integrity and authenticity. You do **not** need them when installing manually.
- **`Source code (zip)` / `Source code (tar.gz)`**  
  Source archives generated automatically by GitHub for developers building from source; they are not runnable installers.

## First Launch & Update Notes

- **Windows**: The installer does not currently use a commercial code-signing certificate. If Windows SmartScreen displays *"Windows protected your PC"*, click **More info → Run anyway**.
- After installation, in-app update checks and silent installation are supported after SHA-256 and Ed25519 `.sig` verification.
