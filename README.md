<p align="center">
  <img src="assets/logo.svg" alt="CrimsonTree Logo" width="112" height="112" />
</p>

# CrimsonTree

> Modern disk space analyzer written in **[Blood](https://blood-lang.org)** (`v2.0.0`) with native GPU UI (`pkg/ui` — Direct3D 12 + DirectWrite on Windows, Metal on macOS, Vulkan/wgpu on Linux), real-time non-blocking scanning, squarified storage map, deep storage analytics, and `i18next` localization.

Repository: [github.com/julian-schulte/crimson-tree](https://github.com/julian-schulte/crimson-tree)

## Download (Windows x64)

- **Installer (v0.1.0):** [`releases/v0.1.0/CrimsonTree-0.1.0-Setup.exe`](releases/v0.1.0/CrimsonTree-0.1.0-Setup.exe) (self-contained ~2.2 MB GUI setup — installs to `%LOCALAPPDATA%\Programs\CrimsonTree`, creates Start Menu & Desktop shortcuts with the CrimsonTree icon, and registers clean uninstall in Windows Settings -> Apps)
- **Checksums:** [`releases/v0.1.0/SHA256SUMS.txt`](releases/v0.1.0/SHA256SUMS.txt)

## Highlights

- **100% Native Blood (`v0.0.28`)**: Built with Blood's first-party `ui`, `ui.app`, `image`, `regex`, and `csv` packages — memory-safe without a garbage collector, compiled straight to a compact `~3.6 MB` native Windows GUI binary (`/SUBSYSTEM:WINDOWS`, zero console window).
- **Editorial Blood Aesthetic (`blood-lang.org` inspired)**: Pure ink-black canvas (`#0A0A0A`), warm graphite 1px hairlines (`#23211E`), unified Windows 11 typography (`Segoe UI Variable` + tabular numerals), custom Blood Drop & Carved Tree icon (titlebar, taskbar, Alt+Tab, executable), and Red Ink Stamp accents (`#DC1F3A` + `#090909` ink).
- **Non-Blocking Background Scanner & Filigree Crimson Roots**:
  - Scans massive drives (`C:\`) on a dedicated `PoolTasks` background thread with iterative, stack-safe, NTFS-junction-cycle-safe traversal and instant cancellation (**Stop Scan**).
  - Streams live file/folder/allocated counters and top-level folder sizes over a delicate, real-time fractal crimson root animation that grows organically from the bottom border and fades seamlessly into black toward the top.
- **True Physical Allocated Space (`Belegt`)**: Uses native Win32 `GetCompressedFileSizeW` + `GetFileAttributesW` to report real on-disk allocated bytes for NTFS sparse files (e.g. emulator/VM images), NTFS-compressed files, and cloud placeholders — matching TreeSize Free instead of over-reporting logical sparse sizes.
- **Simple Mode + One-Click Advanced Mode**:
  - **Simple Mode (Default)**: Calm workspace with Explorer (`Allocated`, `Share %`, `Files` + Storage Map), Top 100 Largest Files, File Types, Drive capacity sidebar, interactive breadcrumbs, and live search (`Ctrl+F`).
  - **Advanced Mode (Sidebar Switch or `Ctrl+Shift+A`)**: Unlocks Display Modes (`Allocated / Size / Files / %`), Units (`Auto / TB / GB / MB / KB / B`), Expand Levels (`L1–L3 / All + / All −`), Pattern Filter drawer, SHA-256 Duplicates (`std.crypto.sha256`), Storage Age buckets, full Treemap options, and HTML/CSV/JSON/Markdown exports.
- **Automatic OS Language Detection (`i18next`)**: Detects Windows/POSIX system language automatically on startup (`Auto (Deutsch)` / `Auto (English)`), backed by standard `i18next` JSON resources (`locales/en/translation.json`, `locales/de/translation.json`).
- **Pre-Scan Administrator Elevation & "Always Run as Admin"**: Detects non-elevated sessions via native Win32 `TokenElevation`, prompts before scanning protected locations via native `ShellExecuteExW` UAC, and supports a persistent **"Always run as Administrator"** setting stored cleanly in `%APPDATA%\CrimsonTree\settings.json`.

## Build & Run

### Prerequisites
- [Blood](https://github.com/anomalyco/blood) `0.0.28+` (`blood --version`)

### Commands

```bash
# Type-check & lint
blood check
blood lint

# Run all 13 unit, security, and live async scan tests
blood test

# Build native Windows GUI executable
blood build crimson_tree.main --release --lto=thin -o crimson-tree.exe

# Build installable Windows Release v0.1.0 (Setup.exe + Portable ZIP + SHA256SUMS)
powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1

# Run interactively
./crimson-tree.exe

# Non-interactive headless GPU screenshot
./crimson-tree.exe --screenshot shots/now.png
```

> **Note on `Cargo.toml` / `build.rs`:** `package.blood` is the primary project manifest. The zero-dependency Cargo bridge simply invokes `blood build crimson_tree.main`, embeds `assets/icon.ico`, and launches the compiled Blood executable for runners that auto-detect Cargo manifests.

## Architecture

| Module | Responsibility |
|---|---|
| `main.blood` | CLI parsing (`--screenshot`), font/icon setup, auto-elevation, `PoolTasks` background worker & event loop |
| `app.blood` | Full declarative GPU UI (Simple & Advanced modes, Explorer, Top 100, File Types, Duplicates, Storage Age, modals) |
| `scanner.blood` | Iterative cycle-safe scanner, live progress streaming, instant cancel, Windows Explorer/Recycle Bin/Clipboard helpers |
| `roots.blood` | High-detail fractal crimson root filigree canvas (`ui.canvas`) with smooth top fade-to-black |
| `model.blood` | Tree data structures, iterative fast-path metrics, wildcard/regex filter engine, folder name validation |
| `analytics.blood` | O(N) bounded Top-100 collector, file-type distribution, storage-age buckets, two-stage SHA-256 duplicate finder |
| `treemap.blood` | Interactive squarified treemap layout engine |
| `export.blood` | Security-hardened HTML (CSP + escaping), CSV (CWE-1236 formula defense), JSON (RFC-8259), and Markdown exports |
| `i18n.blood` | `i18next`-compatible nested JSON flattener, interpolation, pluralization, and EN/DE fallbacks |
| `theme.blood` | `blood-lang.org` color palette, unified typography helpers, and fallback emblem renderer |
| `native/win_icon.c` | Minimal Win32 FFI (`GetCompressedFileSizeW`, `TokenElevation`, `ShellExecuteExW` UAC, `WM_SETICON`) |
| `crimson_tree_tests.blood` | 13 automated unit, security, export, and live background-scan cancellation tests |

## Rust (`v1.1.0`) vs. Blood (`v2.0.0`) — Practical Comparison

CrimsonTree was originally built in Rust (`v1.1.0`, `eframe`/`egui`) and then completely rebuilt in Blood (`v2.0.0`, native `pkg/ui`). Measured directly on this codebase:

| Metric | Rust (`v1.1.0`) | Blood (`v2.0.0`) |
|---|---|---|
| Source size | 7,496 lines (9 files) | **5,417 lines** (11 files, ~28% leaner) + 165 lines C FFI |
| Direct external packages | 12 crates (`eframe`, `egui`, `rayon`, `rfd`, `serde`, `chrono`, `sha2`, `trash`, `windows-sys`, …) | **5 official packages** (`ui`, `ui.app`, `image`, `regex`, `csv`) |
| Native binary size | ~10–15 MB (release) | **3.64 MB** (native D3D12 + DirectWrite) |
| Incremental build time | ~8–15 s (cold ~45–90 s) | **~3–5 s** |
| Rendering backend | `egui` (OpenGL / wgpu) | Native `pkg/ui` (Direct3D 12 + DirectWrite + GPU Bezier canvas) |
| Effects & safety | Ownership/borrow checker, `Result<T, E>` | Ownership + linear types + explicit `needs`/`fails` effects |

### Blood — Pros
- **Batteries-included `std` & native GPU UI**: JSON, SHA-256, Base64, Channels/Atomics/Tasks, and a real Direct3D 12 + DirectWrite + Bezier vector canvas (`ui.canvas`) ship first-party with tiny `3.6 MB` binaries.
- **Fast iteration & lean code**: ~28% fewer lines than the Rust version and ~3–5 s incremental builds with strict compile-time `needs`/`fails` effect checking and linear resource cleanup (no forgotten channel/handle leaks).
- **Clean C FFI**: Small Win32 helpers (`GetCompressedFileSizeW`, `ShellExecuteExW` UAC, `TokenElevation`, `WM_SETICON`) link cleanly without heavy bindings.

### Blood — Cons
- **Early ecosystem (`v0.0.28`)**: Small third-party package ecosystem; desktop helpers like `ui.desktop` still have Windows MSVC rough edges, requiring small custom Win32/PowerShell bridges for file dialogs, drives, and Recycle Bin.
- **Layout text measurement**: Public `Scene.step_with` currently relies on fixed-advance `OutlineText` estimates (`HostText` is package-private), which requires careful padding/column tuning for proportional fonts.
- **External tooling**: Build runners, IDEs, and CI ecosystems don't auto-detect `package.blood` yet (requiring a thin build bridge for Cargo-expecting harnesses).

### Rust — Pros
- **Mature ecosystem & OS crates**: Battle-tested crates (`windows-sys`, `rayon`, `rfd`, `trash`, `egui`) work out of the box across platforms with zero custom C glue.
- **Tooling & stability**: First-class IDE support, `cargo`, `clippy`, `crates.io`, and guaranteed backwards compatibility across stable releases.
- **Proportional UI layout**: `egui` measures real glyph widths dynamically with mature scroll virtualization and widgets.

### Rust — Cons
- **Heavy dependency trees & slower builds**: 12 direct crates pull hundreds of transitive dependencies, leading to larger binaries and slower cold/incremental compiles.
- **UI polish ceiling in `egui`**: Immediate-mode widgets look more utilitarian by default and require more boilerplate for modern editorial styling and custom GPU vector animations.

## Security & Privacy

- **Zero Telemetry / 100% Local**: No network calls, no analytics, no hardcoded keys or tokens.
- **Safe File Operations**: Deletions always go to the OS Recycle Bin behind a confirmation modal; folder creation rejects path traversal (`..`, `/`, `\`) and Windows reserved device names (`CON`, `NUL`, `COM1`, etc.); Explorer reveal and UAC relaunch normalize and safely quote Windows paths (including trailing backslashes on drive roots).
- **Safe Exports**: CSV cells neutralize spreadsheet formula injection (`=`, `+`, `-`, `@`, `|`, `\t`, `\r` — CWE-1236); JSON escapes all RFC-8259 control characters; HTML reports enforce strict entity escaping (CWE-79) and an inline Content-Security-Policy (`default-src 'none'`).
- **Repo Hygiene**: `.gitignore` excludes binaries, build artifacts, screenshots, logs, user scan reports, and secret/key/token files.

## License

MIT
