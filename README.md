<p align="center">
  <img src="assets/logo.svg" alt="CrimsonTree Logo" width="112" height="112" />
</p>

# CrimsonTree

> Modern disk space analyzer written in **[Blood](https://blood-lang.org)** with native GPU UI (`pkg/ui` — Direct3D 12 + DirectWrite on Windows, Metal on macOS, Vulkan/wgpu on Linux), squarified storage map, deep storage analytics, and `i18next` localization.

Repository: [github.com/julian-schulte/crimson-tree](https://github.com/julian-schulte/crimson-tree)

## Highlights

- **100% Native Blood (`v0.0.28`)**: Built with Blood's first-party `ui`, `ui.app`, `image`, `regex`, and `csv` packages — memory-safe without a garbage collector, compiled straight to native code.
- **Editorial Blood Aesthetic (`blood-lang.org` inspired)**: Pure ink-black canvas (`#0A0A0A`), warm graphite 1px hairlines (`#23211E`), Red Ink Stamp badges (`#DC1F3A` + `#090909` ink), and restrained 3-color hierarchy where red immediately calls out real storage hogs.
- **Simple Mode + One-Click Advanced Mode**:
  - **Simple Mode (Default)**: Calm workspace with Explorer (`Allocated`, `Share %`, `Files` + Storage Map), Top 100 Largest Files, File Types, Drive capacity sidebar, interactive breadcrumbs, and live search (`Ctrl+F`).
  - **Advanced Mode (Sidebar Switch or `Ctrl+Shift+A`)**: Unlocks Display Modes (`Allocated / Size / Files / %`), Units (`Auto / TB / GB / MB / KB / B`), Expand Levels (`L1–L3 / All / Collapse`), Pattern Filter drawer, SHA-256 Duplicates (`std.crypto.Sha256`), Storage Age buckets, full Treemap options, and HTML/CSV/JSON/Markdown exports.
- **Real Allocated Disk Space Default**: Measures real on-disk cluster-aligned space (`Allocated` / `Belegt`) matching TreeSize Free, with optional switch to logical size in Advanced Mode.
- **Automatic OS Language Detection (`i18next`)**: Detects Windows/POSIX system language automatically on startup (`Auto (Deutsch)` / `Auto (English)`), backed by standard `i18next` JSON resources (`locales/en/translation.json`, `locales/de/translation.json`).
- **Proactive Administrator Elevation Prompt**: Tracks `Access Denied` scan errors and prompts non-elevated Windows users with a banner and dialog to restart as Administrator on the exact same path.

## Build & Run

### Prerequisites
- [Blood](https://github.com/anomalyco/blood) `0.0.28+` (`blood --version`)

### Commands

```bash
# Type-check & lint
blood check
blood lint

# Run unit & security tests
blood test

# Build native executable
blood build crimson_tree.main -o crimson-tree.exe

# Run
./crimson-tree.exe

# Non-interactive headless GPU screenshot
./crimson-tree.exe --screenshot shots/now.png
```

## Rust (`main`) vs. Blood (`feat/blood-refactor`) — Practical Comparison

Both branches implement CrimsonTree with the same core feature set. Measured directly on this codebase:

| Metric | Rust (`main`, v1.1.0) | Blood (`feat/blood-refactor`, v2.0.0) |
|---|---|---|
| Source size | 7,496 lines (9 files) | 5,417 lines (11 files, ~28% leaner) + 165 lines C FFI |
| Direct external packages | 12 crates (`eframe`, `egui`, `rayon`, `rfd`, `serde`, `chrono`, `sha2`, `trash`, `windows-sys`, …) | 5 official packages (`ui`, `ui.app`, `image`, `regex`, `csv`) |
| Native binary size | ~10–15 MB (release) | **3.64 MB** (native D3D12 + DirectWrite) |
| Incremental build time | ~8–15 s (cold ~45–90 s) | **~3–5 s** |
| Rendering backend | `egui` (OpenGL / wgpu) | Native `pkg/ui` (Direct3D 12 + DirectWrite + GPU Bezier canvas) |
| Effects & safety | Ownership/borrow checker, `Result<T, E>` | Ownership + linear types + explicit `needs`/`fails` effects |

### Blood — Pros
- **Batteries-included `std` & native GPU UI**: JSON, SHA-256, Base64, Channels/Atomics/Tasks, and a real Direct3D 12 + DirectWrite + Bezier vector canvas (`ui.canvas`) ship first-party with tiny 3.6 MB binaries.
- **Fast iteration & lean code**: ~28% fewer lines than the Rust version and ~3–5 s incremental builds with strict compile-time `needs`/`fails` effect checking and linear resource cleanup (no forgotten channel/handle leaks).
- **Clean C FFI**: Small Win32 helpers (`GetCompressedFileSizeW` for NTFS sparse files, `ShellExecuteExW` UAC, `TokenElevation`, `WM_SETICON`) link cleanly without heavy bindings.

### Blood — Cons
- **Early ecosystem (`v0.0.28`)**: Small third-party package ecosystem; desktop helpers like `ui.desktop` still have Windows MSVC rough edges (`__asm__`), requiring small custom Win32/PowerShell bridges for file dialogs, drives, and Recycle Bin.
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
- **Safe File Operations**: Deletions always go to the OS Recycle Bin behind a confirmation modal; folder creation rejects path traversal (`..`, `/`, `\`) and Windows reserved device names (`CON`, `NUL`, `COM1`, etc.); Explorer reveal normalizes Windows paths without quoting bugs.
- **Safe Exports**: CSV cells neutralize spreadsheet formula injection (CWE-1236); HTML reports enforce strict entity escaping (CWE-79) and an inline Content-Security-Policy (`default-src 'none'`).
- **Repo Hygiene**: `.gitignore` excludes binaries, build artifacts, screenshots, logs, user scan reports, and secret/key/token files.

## License

MIT
