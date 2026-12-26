# Changelog

All notable changes to RustLeech will be documented in this file.

## [0.1.0] - 2026-12-26

### Added
- Native Windows BitTorrent desktop client built with Rust, `librqbit`, and software-rendered Slint UI.
- Drag-and-drop, file picker, magnet link input, and optional `.torrent` / `magnet:` protocol associations.
- Pre-download file selection modal and read-only per-file progress breakdown.
- Global download speed limiter (`Max`, `5`, `10`, `25 MB/s`) and auto-pause on completion.
- System tray background mode with native Windows toast notifications when hidden or unfocused.
- Vectorized RustLeech branding (`logo-mark.svg`, `logo-full-dark.svg`, `logo-full-light.svg`, `.ico`, tray RGBA icon, and installer banners).
- Statically linked C runtime (`+crt-static`) so Windows 10/11 (x64) users do not need `VCRUNTIME140.dll`.
- Inno Setup 6 installer (`RustLeech-Setup.exe`) and clean single-binary release (`RustLeech.exe`).
- Centralized Slint palette (`ui/theme.slint`), typed UI enums, and modular Rust backend/UI bridge.
