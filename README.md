<p align="center">
  <img src="assets/logo.svg" alt="CrimsonTree Logo" width="112" height="112" />
</p>

# CrimsonTree

> Modern local disk space analyzer (`v0.2.0`) written in **[Blood](https://blood-lang.org)** (toolchain `v0.0.28`) with native GPU UI (`pkg/ui` — Direct3D 12 + DirectWrite on Windows, Metal on macOS, Vulkan/wgpu on Linux), real-time non-blocking scanning, interactive squarified storage map, streaming SHA-256 duplicate detection, and `i18next` localization (EN/DE).

Repository: [github.com/julian-schulte/crimson-tree](https://github.com/julian-schulte/crimson-tree)

## Download (Windows x64)

- **Installer (v0.2.0):** [`releases/v0.2.0/CrimsonTree-0.2.0-Setup.exe`](releases/v0.2.0/CrimsonTree-0.2.0-Setup.exe) (self-contained Windows GUI setup — installs to `%LOCALAPPDATA%\Programs\CrimsonTree`, creates Start Menu & Desktop shortcuts with the CrimsonTree icon, and registers clean uninstall in Windows Settings -> Apps)
- **Checksums:** [`releases/v0.2.0/SHA256SUMS.txt`](releases/v0.2.0/SHA256SUMS.txt)

## Highlights

- **100% Native Blood (`v0.0.28`)**: Built with Blood's first-party `ui`, `ui.app`, `image`, `regex`, and `csv` packages — memory-safe without a garbage collector, compiled straight to a compact native Windows GUI binary (`/SUBSYSTEM:WINDOWS`, zero console window).
- **Editorial Dark Crimson Design**: Pure ink-black canvas (`#0A0A0A`), warm graphite 1px hairlines (`#23211E`), unified Windows 11 typography (`Segoe UI Variable` + tabular numerals), custom Blood Drop & Carved Tree icon, WCAG AA primary CTAs (`#FFFFFF` on `#C41832`, 5.56:1), 2:1 horizontal-to-vertical button padding, and >=44px/48px touch targets.
- **Non-Blocking Background Scanner & Filigree Crimson Roots**:
  - Scans full drives on a dedicated `PoolTasks` background thread with iterative, stack-safe, NTFS-junction-cycle-safe traversal and instant cancellation (**Stop Scan**).
  - Queries real per-volume cluster sizes via Win32 `GetDiskFreeSpaceW` and physical on-disk allocated bytes via `GetCompressedFileSizeW` with full `\\?\` long-path support (>260 chars) — exact for NTFS sparse, compressed, and cloud files.
  - Zero startup PowerShell calls: OS locale, drives, CWD, volume cluster sizes, UAC status, and Drag-and-Drop (`WM_DROPFILES`) run directly through native Win32 FFI.
- **Interactive Storage Map (Treemap)**: Real hover tooltips (name, localized size & share %), click-to-select synchronization with Explorer, double-click zoom, dock toggle (`Dock Bottom` / `Dock Right`), and full 7-category legend.
- **Background Streaming SHA-256 Duplicates**: Runs off the UI thread with live progress and cancellation, hashing arbitrarily large files (>64 MB / multi-GB) in bounded 256 KiB chunks (`std.crypto.Sha256`), with paginated group loading and CSV/JSON duplicate report export.
- **Simple Mode + One-Click Advanced Mode**:
  - **Simple Mode (Default)**: Calm workspace with Explorer, Unit Switcher (`Auto/GB/MB/KB/B/TB`), Top 100 Largest Files, File Types, Drag-and-Drop folder scanning, Recent Scans, Drive capacity sidebar, interactive breadcrumbs, and live search (`Ctrl+F`).
  - **Advanced Mode (Sidebar Switch or `Ctrl+Shift+A`)**: Unlocks Display Modes, Expand Levels, pre-compiled Pattern Filter drawer, extended columns (Compression, Attributes, File Type, Avg. File, Level, Path Len, Optical Size), Duplicates, Storage Age, Treemap options, and HTML/CSV/JSON/Markdown exports.
- **Locale-Aware i18n (`i18next`) & Full Settings Persistence**: Automatic OS language detection (EN/DE) with localized decimal/thousands formatting (`1.234.567` / `196,1 GB` in DE; `1,234,567` / `196.1 GB` in EN), and persistent preferences saved in `%APPDATA%\CrimsonTree\settings.json`.
- **Smart Administrator Elevation**: Automatically prompts for UAC only before scanning protected Windows system locations (`C:\`, `C:\Windows`, `C:\Program Files`, `C:\ProgramData`), plus optional **"Always run as Administrator"** in Settings.

## Build & Run

### Prerequisites
- [Blood](https://github.com/anomalyco/blood) `0.0.28+` (`blood --version`)

### Commands

```bash
# Type-check & lint
blood check --all-errors
blood lint

# Run all unit, security, streaming-hash & deterministic async scan tests
blood test

# Build native Windows GUI executable
blood build crimson_tree.main --release --lto=thin -o crimson-tree.exe

# Build installable Windows Release v0.2.0 (Setup.exe + Portable ZIP + SHA256SUMS)
powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1

# Run interactively
./crimson-tree.exe

# Non-interactive headless GPU screenshot
./crimson-tree.exe --screenshot shots/now.png
```

> **Note on `Cargo.toml` / `build.rs`:** `package.blood` is the primary project manifest. The zero-dependency Cargo bridge invokes `blood build crimson_tree.main`, embeds `assets/icon.ico`, and launches the compiled Blood executable for runners that auto-detect Cargo manifests.

## Architecture

| Module | Responsibility |
|---|---|
| `main.blood` | CLI validation (`--screenshot`), font/icon/drag-drop setup, auto-elevation, `PoolTasks` scan & duplicate workers |
| `app.blood` | Declarative GPU UI (Simple & Advanced modes, Explorer pagination, interactive Treemap hit-testing, analytics, modals) |
| `scanner.blood` | Iterative cycle-safe scanner, Win32 FFI bindings, real cluster sizes, settings JSON persistence, Recycle Bin/Explorer helpers |
| `roots.blood` | High-detail fractal crimson root filigree canvas (`ui.canvas`) with top fade-to-black |
| `model.blood` | Tree structures, pre-compiled regex/wildcard filters, locale-aware number/size formatting, input validation, `AppSettings` |
| `analytics.blood` | Bounded Top-100 collector, file types, storage age, background streaming-chunk SHA-256 duplicate worker |
| `treemap.blood` | Squarified treemap layout engine |
| `export.blood` | Hardened HTML (CSP + escaping + truncation banner), CSV (CWE-1236), JSON (RFC-8259), Markdown (newline-safe + truncation note), and Duplicate CSV/JSON exports |
| `i18n.blood` | `i18next`-compatible JSON flattener, interpolation, pluralization, and EN/DE fallbacks |
| `theme.blood` | Editorial Dark Crimson WCAG AA palette, typography helpers, and fallback emblem renderer |
| `native/win_icon.c` | Minimal Win32 FFI (`\\?\` long-path `GetCompressedFileSizeW`, `GetDiskFreeSpaceW`, `GetUserDefaultLocaleName`, `GetLogicalDriveStringsW`, `WM_DROPFILES`, `TokenElevation`, `ShellExecuteExW`, `WM_SETICON`) |
| `crimson_tree_tests.blood` | Automated unit, security, export, streaming SHA-256, and deterministic async scan tests |

## Rust Prototype vs. Blood Rewrite — Practical Comparison

CrimsonTree began as an initial Rust (`eframe`/`egui`) prototype and was rebuilt natively in Blood (`v0.0.28`, `pkg/ui`):

| Metric | Rust Prototype (`eframe`/`egui`) | Blood Rewrite (`v0.0.28`, `pkg/ui`) |
|---|---|---|
| Direct external packages | 12 crates (`eframe`, `egui`, `rayon`, `rfd`, `serde`, `chrono`, `sha2`, `trash`, `windows-sys`, …) | **5 official packages** (`ui`, `ui.app`, `image`, `regex`, `csv`) |
| Native binary size | ~10–15 MB (release) | **~3.6 MB** (native D3D12 + DirectWrite) |
| Incremental build time | ~8–15 s (cold ~45–90 s) | **~3–5 s** |
| Rendering backend | `egui` (OpenGL / wgpu) | Native `pkg/ui` (Direct3D 12 + DirectWrite + GPU Bezier canvas) |
| Effects & safety | Ownership/borrow checker, `Result<T, E>` | Ownership + linear types + explicit `needs`/`fails` effects |

## Security & Privacy

See [`SECURITY.md`](SECURITY.md) for the full security baseline and hardening checklist:
- **Zero Telemetry / Zero Secrets**: 100% offline, no network calls, no embedded keys or tokens.
- **Hardened Installer & Uninstaller**: Strict `--dir` validation, trailing-backslash Zip-Slip prefix verification, escaped `UninstallString`, and injection-safe Base64 PowerShell uninstall (zero `cmd.exe`).
- **Safe File & Export Handling**: Recycle Bin-only deletion with concrete confirmations, length-bounded input validation, CWE-1236 CSV neutralization, CWE-79 HTML escaping + CSP, and Markdown newline sanitization.

## License

MIT
