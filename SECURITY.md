# Security Policy & Baseline — CrimsonTree

CrimsonTree is an offline, local-only disk space analyzer built in Blood with minimal native Win32 FFI. It makes **zero network requests**, collects **zero telemetry**, and contains **zero API keys, tokens, or embedded secrets**.

## Security Architecture & Hardening Checklist

- **Input Validation**
  - **Folder Creation**: Names are strictly validated against length limits (`<= 128` chars), trailing dots/spaces, path separators, control characters, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1–9`, `LPT1–9`).
  - **Filter & Regex Rules**: Patterns are bounded in length (`<= 256` chars), pre-compiled once before traversal (preventing per-file recompilation overhead), and evaluated safely without shell execution.
  - **Search & CLI Paths**: Search inputs are trimmed and length-bounded; `--dir` installer paths reject control characters, shell metacharacters, relative paths, and `..` traversal segments.
  - **Installer Zip-Slip Protection**: The setup stub normalizes destination roots with a mandatory trailing backslash before `OrdinalIgnoreCase` prefix verification and rejects control characters, drive-qualified entries, rooted paths, and `..` segments.
  - **Injection-Safe Uninstaller**: `Uninstall.ps1` removes the install directory via Base64-encoded PowerShell `Remove-Item -LiteralPath` — zero `cmd.exe` and zero shell string interpolation.
- **Export Safety**
  - **CSV (CWE-1236)**: Cells beginning with `=`, `+`, `-`, `@`, `|`, tab, or CR are neutralized with a leading apostrophe and RFC-4180 escaped.
  - **HTML (CWE-79)**: Strict entity escaping plus `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline';`.
  - **Markdown**: Line breaks (`\r`, `\n`), pipes (`|`), and backticks are sanitized so untrusted filenames cannot break table structure; truncation notices explicitly disclose depth/row caps.
- **Resource Bounds & Resilience**
  - **Streaming SHA-256**: Duplicate detection hashes files in bounded 256 KiB chunks on a cancellable background worker thread — no unbounded RAM loading and no 64 MB ceiling.
  - **Scan & UI Caps**: Reparse points/junctions are skipped to prevent infinite filesystem loops; scan errors cap at 5,000 stored entries while accurately counting `dropped_errors`; UI tables paginate cleanly instead of silently dropping rows.
  - **Long Paths**: Native Win32 size queries (`ct_allocated_size`) dynamically prepend `\\?\` / `\\?\UNC\` for paths exceeding `MAX_PATH` (260 chars).
  - **Native Win32 Startup**: Locale detection, drive discovery, volume cluster sizes, UAC checks, and drag-and-drop run directly via Win32 APIs rather than spawning startup PowerShell processes.
- **Secrets & Repository Hygiene**
  - Verified zero hardcoded credentials, tokens, private keys, or `.env` files in source and history.
  - `.gitignore` excludes build artifacts (`target/`, `dist/`, `*.exe`, `*.pdb`), local shots, and secret files.

## Reporting a Vulnerability

Please open a private security advisory or contact the repository maintainer via GitHub (`julian-schulte/crimson-tree`).
