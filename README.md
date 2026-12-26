<div align="center">

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ui/icons/logo-full-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="ui/icons/logo-full-light.svg">
    <img alt="RustLeech" src="ui/icons/logo-full-light.svg" width="260">
  </picture>

  <p><strong>Lightweight Windows BitTorrent downloader built with Rust, librqbit, and Slint.</strong></p>

  <p>
    <a href="https://github.com/SrPitaya/RustLeech/releases/latest"><img src="https://img.shields.io/github/v/release/SrPitaya/RustLeech?style=flat-square&color=FE5822" alt="Latest release"></a>
    <a href="https://github.com/SrPitaya/RustLeech/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/SrPitaya/RustLeech/ci.yml?style=flat-square" alt="CI"></a>
    <a href="LICENSE"><img src="https://img.shields.io/github/license/SrPitaya/RustLeech?style=flat-square" alt="License"></a>
    <a href="https://github.com/SrPitaya/RustLeech/releases"><img src="https://img.shields.io/github/downloads/SrPitaya/RustLeech/total?style=flat-square&color=22C55E" alt="Downloads"></a>
  </p>

  <p>
    <a href="#download">Download</a> |
    <a href="#features">Features</a> |
    <a href="#verify-checksums">Checksums</a> |
    <a href="#build-from-source">Build from Source</a> |
    <a href="CONTRIBUTING.md">Contributing</a>
  </p>

</div>

---

<div align="center">
  <img src="docs/screenshots/main-window.png" alt="RustLeech main window" width="820">
</div>

<details>
  <summary>Empty state screenshot</summary>
  <br>
  <div align="center">
    <img src="docs/screenshots/empty-state.png" alt="RustLeech empty state" width="820">
  </div>
</details>

## Features

- **Low footprint:** software-rendered Slint UI with a statically linked C runtime (`+crt-static`) — no Rust, Python, .NET, GPU drivers, or `VCRUNTIME140.dll` required on Windows 10/11 (x64).
- **Flexible torrent input:** drag-and-drop, file picker, magnet links, and optional `.torrent` / `magnet:` associations.
- **File control:** pre-download file selection modal and read-only per-file progress breakdown.
- **Speed management:** global download limiter (`Max`, `5`, `10`, `25 MB/s`) and auto-pause on completion.
- **Desktop integration:** system tray background mode and native Windows toast notifications when hidden or unfocused.
- **Compact artifacts:** single binary (`~10.6 MB`), portable zip (`~5.8 MB`), and Inno Setup installer (`~6.2 MB`).

## Who It's For

RustLeech is for Windows users who just want a **simple, minimal, low-RAM BitTorrent downloader** to drop a `.torrent` or `magnet:` link, pick files, optionally cap download speed, and close the window to the tray.

**What it intentionally leaves out:** no built-in torrent search, no RSS feeds, no plugin ecosystem, no web UI, and no multi-protocol bloat. If you need those power-user features, full-featured clients like qBittorrent are a better fit.

## Measured Memory Footprint

| Client / State | Private Memory | Working Set | Threads |
| :--- | :---: | :---: | :---: |
| **RustLeech (idle)** | `10.40 MB` | `39.01 MB` | `22` |
| **RustLeech (downloading 1.27 GB ISO)** | `20.62 MB` | `48.93 MB` | `26` |
| qBittorrent (idle, reference) | `32.98 MB` | `68.36 MB` | `33` |

*Single-machine Windows benchmark snapshot (same PC). Actual usage varies with peer count, torrent size, and OS caching.*

## Download

Grab the latest Windows 64-bit build from the [Releases page](https://github.com/SrPitaya/RustLeech/releases/latest):

- **Installer:** `RustLeech-Setup-vX.Y.Z-x64.exe` (Start Menu shortcut, optional Desktop shortcut, optional `.torrent` and `magnet:` associations, uninstaller).
- **Portable:** `RustLeech-vX.Y.Z-x64-portable.zip` (extract and run `RustLeech.exe`).

> **Note about Windows SmartScreen:** binaries are currently unsigned because code-signing certificates are paid. On first launch Windows may show *"Windows protected your PC"*. Click **More info** and then **Run anyway** — or inspect the source and build it yourself below.

## Verify Checksums

Each release includes a `checksums.txt` file with SHA-256 hashes. Verify your download in PowerShell:

```powershell
Get-FileHash .\RustLeech-Setup-vX.Y.Z-x64.exe -Algorithm SHA256
```

Compare the output with the matching line in `checksums.txt`.

## Build from Source

Requires [Rust](https://rustup.rs/) (MSVC toolchain on Windows). [Inno Setup 6](https://jrsoftware.org/isinfo.php) is only needed to build the installer.

```powershell
git clone https://github.com/SrPitaya/RustLeech.git
cd RustLeech

cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings -W dead_code -W unused_imports -W unused_variables
cargo test --bin RustLeech
cargo run --example render_snapshot
cargo build --release
```

Build the installer:

```powershell
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\RustLeech.iss
```

## Project Structure

- `src/` — Engine (`engine.rs`, `engine_models.rs`), OS integration (`tray.rs`, `notify.rs`, `config.rs`), UI bridge (`ui_bridge.rs`, `ui_format.rs`), handlers (`handlers.rs`), and entrypoint (`main.rs`).
- `ui/` — Theme palette (`theme.slint`), shared types (`types.slint`), components (`components/*.slint`), and vector icons/logos (`icons/*.svg`).
- `assets/` — Windows icon (`.ico`), embedded tray RGBA icon, and installer banners.
- `docs/screenshots/` — Images used in this README (not bundled into the binary).
- `installer/` — Inno Setup script (`RustLeech.iss`).
- `.cargo/config.toml` — Static CRT configuration for standalone Windows binaries.

## FAQ

**Does RustLeech require Rust, Python, .NET, or `VCRUNTIME140.dll`?**
No. Release binaries are native x64 code with the C runtime statically linked (`+crt-static`) and a software-rendered Slint UI, so they run on a clean Windows 10/11 PC with no extra installs.

**Is there a portable version?**
Yes. Download `RustLeech-vX.Y.Z-x64-portable.zip` from Releases, extract it, and run `RustLeech.exe`.

**Why does Windows SmartScreen show a warning?**
Binaries are currently unsigned because code-signing certificates are paid. Click **More info** and then **Run anyway**, verify the SHA-256 hash against `checksums.txt`, or build it from source.

**How is it different from qBittorrent?**
qBittorrent is a full-featured BitTorrent suite with RSS, search plugins, remote Web UI, and advanced seeding tools. RustLeech focuses strictly on fast, simple, low-footprint downloading with only the essentials.

**Does it support macOS or Linux?**
Not yet. RustLeech currently targets Windows 10/11 (x64) because of native toast notification and packaging integrations.

## License

Released under the [MIT License](LICENSE).
