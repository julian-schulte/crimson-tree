<p align="center">
  <img src="assets/logo.svg" alt="CrimsonTree Logo" width="112" height="112" />
</p>

# CrimsonTree

> Modern, Blood-styled disk space analyzer built in Rust (`eframe` / `egui`) — delivering complete TreeSize Free feature parity plus fast storage analytics, interactive 3D-cushion squarified treemaps, and `i18next` localization.

Repository: [github.com/julian-schulte/crimson-tree](https://github.com/julian-schulte/crimson-tree)

## Highlights

- **Modern Blood Design System**: Clean Obsidian (`#0B090A` / `#110D0F`) and Arterial Crimson (`#C81E3A` / `#F23856`) interface with native OS typography (`Segoe UI` + `Cascadia Mono`), left navigation/drives rail, clickable breadcrumbs, rounded pill progress bars, and crisp custom geometric vector icons.
- **Clean Simple Mode + One-Click Advanced Mode**:
  - **Simple Mode (Default)**: Calm, uncluttered workspace with Explorer (Name, Size, Share %, Files + Storage Map), Top 100 Largest Files, File Types, Drive capacity sidebar, and live search.
  - **Advanced Mode (Toggle in Sidebar or Settings)**: Unlocks all power-user controls — 4 display modes (`Size / Allocated / Files / %`), units & decimals, expand levels, recent scans, multi-rule Pattern Filter, all 18 customizable TreeSize columns, SHA-256 Duplicates, Storage Age, full Treemap options (`Depth 1–6`, `3D Cushion`, `Headers`, `Free Space`), and report exports.
- **Automatic Administrator Elevation Prompt**: Detects Windows elevation (`TokenElevation`) and tracks `Access Denied` scan errors; when protected folders cannot be read, proactively prompts to restart as Administrator and immediately resumes scanning the exact same location.
- **Full TreeSize Free Feature Parity**:
  - Multi-threaded recursive scanner (`rayon`) with optional single-thread mode, live progress streaming, **Stop** (retaining partial data), and **Refresh**.
  - **Drive Quick-Selector Strip** with live capacity bars + native folder picker + **Recently Scanned** list.
  - **Value Modes**: Logical Size, Allocated Space (Windows `GetCompressedFileSizeW` + NTFS cluster alignment), File Count, and % of Parent.
  - **Units & Precision**: Auto, TB, GB, MB, KB, B with 0–3 decimals.
  - **Customizable Details View**: 18 toggleable, sortable columns (Size, Allocated, Files, Folders, % of Parent, Modified, Accessed, Created, Compression %, Attributes `R H S D A C P T O L E`, File Type, Avg. File Size, Dir Level, Path Length, Optical Media Size, Full Path, Containing Path, Owner).
  - **Directory Tree**: Virtual `[N Files]` grouping, Back/Forward/Parent history, Expand to Level (1–4 / All / Collapse), bold large items (`>= 15%`), blue NTFS compressed highlighting, and context menu actions.
  - **Interactive Squarified Treemap**: Dockable Right or Bottom, Detail Level (1–5), 2D flat or 3D cushion shading, Hierarchy headers, Single Files toggle, Labels, Legend, Free Space tile, click-to-select, and double-click zoom.
  - **Pattern Filter Manager**: Multi-rule Include/Exclude filters on File Name, Folder Name, Full Path, or Extension using Wildcards, Regex, or Exact Match + Hide Empty Folders.
  - **Exports**: Blood-styled printable HTML report, CSV, JSON, and Markdown.
- **Modern Improvements Beyond TreeSize Free**:
  - **Top 100 Largest Files** instant ranking tab.
  - **File Types / Extensions** breakdown with crimson share bars.
  - **SHA-256 Duplicate File Finder** (size-bucketed → 64 KB head hash → full SHA-256 verification).
  - **Storage Age Buckets** (`< 7d`, `7–30d`, `1–6m`, `6–12m`, `> 1y Stale`).
  - **Safe Recycle Bin Deletion** via OS trash with explicit confirmation modal.

## Localization (`i18next`)

All UI strings are externalized in standard `i18next` v4 JSON resources with short, concise English source strings (`en` fallback) and German (`de`) translations, supporting `{{variable}}` interpolation and `_one` / `_other` pluralization:

- `i18next.config.json` — standard `i18next` schema manifest
- `locales/en/translation.json` — English source strings
- `locales/de/translation.json` — German translations

CrimsonTree **automatically detects your system language** on startup (Windows NLS / POSIX locale) and lets you switch between `Auto (System)`, `English`, and `Deutsch` anytime inside **Settings**.

## Build & Run

### Prerequisites
- Rust 1.78+ (`cargo`)

### Commands

```bash
# Development build & run
cargo run

# Scan a specific folder directly on startup
cargo run -- "C:\Projects"

# Optimized release binary
cargo build --release

# Run unit & security tests
cargo test

# Non-interactive window capture (draws ~120 frames without stealing focus)
cargo run -- --screenshot shots/preview.png
```

## Security & Privacy

- **Zero Telemetry / 100% Local**: No network calls, no analytics, no hardcoded credentials or API keys.
- **Safe File Operations**: Deletions always go to the OS Recycle Bin (`trash`) behind an explicit confirmation modal; new folder names reject path traversal (`..`, `/`, `\`) and Windows reserved device names (`CON`, `NUL`, `COM1`, etc.).
- **Symlink / Junction Protection**: Reparse points and symlinks are skipped during recursion to prevent infinite loops and cross-mount traversal.
- **Safe Exports**: CSV cells neutralize spreadsheet formula injection (CWE-1236); HTML reports enforce strict entity escaping (CWE-79) and an inline Content-Security-Policy header (`default-src 'none'`).
- **ReDoS-Safe Regex**: Uses Rust's linear-time `regex` engine with a 1 MB compiled size cap.
- **Repo Hygiene**: `.gitignore` excludes `target/`, binaries, screenshots, logs, user scan reports, and secret/key/token files (`.env*`, `*.pem`, `*.key`, `*.p12`, `*credentials*`, etc.).

## License

MIT
