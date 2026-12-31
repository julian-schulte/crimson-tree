#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const PAYLOAD_ZIP: &[u8] = include_bytes!(env!("CRIMSON_PAYLOAD_ZIP"));
const APP_NAME: &str = "CrimsonTree";
const APP_VERSION: &str = "0.2.0";
const PUBLISHER: &str = "Julian Schulte";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

#[cfg(windows)]
const MB_OK: u32 = 0x0000_0000;
#[cfg(windows)]
const MB_YESNO: u32 = 0x0000_0004;
#[cfg(windows)]
const MB_ICONINFORMATION: u32 = 0x0000_0040;
#[cfg(windows)]
const MB_ICONQUESTION: u32 = 0x0000_0020;
#[cfg(windows)]
const MB_ICONERROR: u32 = 0x0000_0010;
#[cfg(windows)]
const IDYES: i32 = 6;

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn msg_box(title: &str, body: &str, flags: u32) -> i32 {
    let wt = to_wide(title);
    let wb = to_wide(body);
    unsafe { MessageBoxW(core::ptr::null_mut(), wb.as_ptr(), wt.as_ptr(), flags) }
}

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn ps_utf16le_b64(script: &str) -> String {
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() {
        bytes.push((u & 0xFF) as u8);
        bytes.push((u >> 8) as u8);
    }
    b64_encode(&bytes)
}

fn run_ps(script: &str) -> Result<String, String> {
    let enc = ps_utf16le_b64(script);
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        &enc,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| format!("PowerShell error: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Setup step exited with {}", out.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn is_german_os() -> bool {
    if let Ok(lang) = env::var("CRIMSON_LANG") {
        return lang.to_ascii_lowercase().starts_with("de");
    }
    run_ps("[System.Globalization.CultureInfo]::CurrentUICulture.Name")
        .map(|s| s.to_ascii_lowercase().starts_with("de"))
        .unwrap_or(false)
}

fn default_install_dir() -> PathBuf {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join(APP_NAME);
    }
    PathBuf::from(r"C:\Program Files").join(APP_NAME)
}

fn validate_install_dir(dir: &Path) -> Result<PathBuf, String> {
    let raw = dir.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Install directory must not be empty.".to_string());
    }
    if trimmed.len() > 200 {
        return Err("Install directory path exceeds 200 characters.".to_string());
    }
    for ch in trimmed.chars() {
        if ch.is_control()
            || matches!(
                ch,
                '"' | '\'' | '`' | '$' | ';' | '|' | '&' | '<' | '>' | '*' | '?'
            )
        {
            return Err(format!(
                "Install directory contains disallowed character: {:?}",
                ch
            ));
        }
    }
    for comp in dir.components() {
        if matches!(comp, std::path::Component::ParentDir) {
            return Err("Install directory must not contain '..' path traversal.".to_string());
        }
    }
    if !dir.is_absolute() {
        return Err("Install directory must be an absolute path.".to_string());
    }
    Ok(PathBuf::from(trimmed))
}

#[cfg(test)]
fn is_safe_zip_target(root: &str, candidate: &str) -> bool {
    let mut prefix = root.to_ascii_lowercase();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    candidate.to_ascii_lowercase().starts_with(&prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_slip_requires_trailing_backslash_boundary() {
        assert!(is_safe_zip_target(r"C:\Apps\CrimsonTree", r"C:\Apps\CrimsonTree\crimson-tree.exe"));
        assert!(!is_safe_zip_target(r"C:\Apps\CrimsonTree", r"C:\Apps\CrimsonTreeEvil\evil.exe"));
        assert!(!is_safe_zip_target(r"C:\Apps\CrimsonTree", r"C:\Windows\System32\evil.dll"));
    }

    #[test]
    fn validate_install_dir_blocks_traversal_and_shell_chars() {
        assert!(validate_install_dir(Path::new(r"C:\Users\Test\Programs\CrimsonTree")).is_ok());
        assert!(validate_install_dir(Path::new(r"relative\path")).is_err());
        assert!(validate_install_dir(Path::new(r"C:\Apps\..\Windows")).is_err());
        assert!(validate_install_dir(Path::new("C:\\Apps\\bad\"quote")).is_err());
        assert!(validate_install_dir(Path::new("C:\\Apps\\bad&cmd")).is_err());
        assert!(validate_install_dir(Path::new("C:\\Apps\\bad\nline")).is_err());
    }
}

fn install_to(install_dir: &Path, create_shortcuts: bool, register_uninstall: bool) -> Result<PathBuf, String> {
    let clean_dir = validate_install_dir(install_dir)?;
    fs::create_dir_all(&clean_dir).map_err(|e| format!("Failed to create install folder: {e}"))?;

    let tmp_zip = env::temp_dir().join(format!("crimsontree-setup-{}.zip", std::process::id()));
    fs::write(&tmp_zip, PAYLOAD_ZIP).map_err(|e| format!("Failed to stage payload: {e}"))?;

    let zip_b64 = b64_encode(tmp_zip.to_string_lossy().as_bytes());
    let dst_b64 = b64_encode(clean_dir.to_string_lossy().as_bytes());
    let shortcuts_flag = if create_shortcuts { "$true" } else { "$false" };
    let reg_flag = if register_uninstall { "$true" } else { "$false" };

    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$zip = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String('{zip_b64}'))
$dst = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String('{dst_b64}'))
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (!(Test-Path -LiteralPath $dst)) {{ New-Item -ItemType Directory -Path $dst -Force | Out-Null }}
$fullRoot = [System.IO.Path]::GetFullPath($dst)
if (!$fullRoot.EndsWith('\')) {{ $fullRoot = $fullRoot + '\' }}
$archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
try {{
    foreach ($entry in $archive.Entries) {{
        $rawName = $entry.FullName
        if ([string]::IsNullOrWhiteSpace($rawName)) {{ continue }}
        if ($rawName -match '[\x00-\x1F]') {{
            throw "Blocked zip entry with control characters."
        }}
        $rel = $rawName -replace '/', '\'
        if ($rel.StartsWith('\') -or $rel.Contains(':')) {{
            throw "Blocked rooted or drive-qualified zip entry: $rel"
        }}
        foreach ($seg in ($rel -split '\\')) {{
            if ($seg -eq '..') {{
                throw "Blocked zip traversal segment: $rel"
            }}
        }}
        $target = Join-Path $dst $rel
        $fullTarget = [System.IO.Path]::GetFullPath($target)
        if (!$fullTarget.StartsWith($fullRoot, [System.StringComparison]::OrdinalIgnoreCase)) {{
            throw "Blocked zip traversal entry: $rel"
        }}
        if ($rel.EndsWith('\')) {{
            if (!(Test-Path -LiteralPath $fullTarget)) {{ New-Item -ItemType Directory -Path $fullTarget -Force | Out-Null }}
        }} else {{
            $parent = Split-Path -Parent $fullTarget
            if (!(Test-Path -LiteralPath $parent)) {{ New-Item -ItemType Directory -Path $parent -Force | Out-Null }}
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $fullTarget, $true)
        }}
    }}
}} finally {{
    $archive.Dispose()
}}

$exe = Join-Path $dst 'crimson-tree.exe'
$ico = Join-Path $dst 'assets\icon.ico'

if ({shortcuts_flag}) {{
    $wsh = New-Object -ComObject WScript.Shell
    $startMenu = [Environment]::GetFolderPath('Programs')
    $smLink = $wsh.CreateShortcut((Join-Path $startMenu '{APP_NAME}.lnk'))
    $smLink.TargetPath = $exe
    $smLink.WorkingDirectory = $dst
    if (Test-Path -LiteralPath $ico) {{ $smLink.IconLocation = "$ico,0" }}
    $smLink.Description = '{APP_NAME} v{APP_VERSION} Disk Space Analyzer'
    $smLink.Save()

    $desktop = [Environment]::GetFolderPath('Desktop')
    $dkLink = $wsh.CreateShortcut((Join-Path $desktop '{APP_NAME}.lnk'))
    $dkLink.TargetPath = $exe
    $dkLink.WorkingDirectory = $dst
    if (Test-Path -LiteralPath $ico) {{ $dkLink.IconLocation = "$ico,0" }}
    $dkLink.Description = '{APP_NAME} v{APP_VERSION} Disk Space Analyzer'
    $dkLink.Save()
}}

if ({reg_flag}) {{
    $uninstPs = Join-Path $dst 'Uninstall.ps1'
    $uninstKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_NAME}'
    if (!(Test-Path $uninstKey)) {{ New-Item -Path $uninstKey -Force | Out-Null }}
    $sizeKb = [int]((Get-ChildItem -LiteralPath $dst -Recurse -File | Measure-Object -Property Length -Sum).Sum / 1024)
    Set-ItemProperty -Path $uninstKey -Name 'DisplayName' -Value '{APP_NAME}'
    Set-ItemProperty -Path $uninstKey -Name 'DisplayVersion' -Value '{APP_VERSION}'
    Set-ItemProperty -Path $uninstKey -Name 'Publisher' -Value '{PUBLISHER}'
    Set-ItemProperty -Path $uninstKey -Name 'InstallLocation' -Value $dst
    if (Test-Path -LiteralPath $ico) {{ Set-ItemProperty -Path $uninstKey -Name 'DisplayIcon' -Value $ico }}
    Set-ItemProperty -Path $uninstKey -Name 'EstimatedSize' -Value $sizeKb -Type DWord
    Set-ItemProperty -Path $uninstKey -Name 'NoModify' -Value 1 -Type DWord
    Set-ItemProperty -Path $uninstKey -Name 'NoRepair' -Value 1 -Type DWord
    $escapedUninst = $uninstPs.Replace('"', '\"')
    $uninstCmd = 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + $escapedUninst + '"'
    Set-ItemProperty -Path $uninstKey -Name 'UninstallString' -Value $uninstCmd
}}
'OK'
"#
    );

    let res = run_ps(&script);
    let _ = fs::remove_file(&tmp_zip);
    res?;
    Ok(clean_dir.join("crimson-tree.exe"))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut silent = false;
    let mut custom_dir: Option<PathBuf> = None;
    let mut no_shortcuts = false;
    let mut no_register = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--silent" | "/S" | "/s" => silent = true,
            "--no-shortcuts" => no_shortcuts = true,
            "--no-register" => no_register = true,
            "--dir" if i + 1 < args.len() => {
                custom_dir = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let install_dir = custom_dir.unwrap_or_else(default_install_dir);
    let de = is_german_os();

    if !silent {
        #[cfg(windows)]
        {
            let title = format!("{APP_NAME} v{APP_VERSION} Setup");
            let prompt = if de {
                format!(
                    "{APP_NAME} v{APP_VERSION} wird in folgenden Ordner installiert:\n\n{}\n\n• Startmenü- & Desktop-Verknüpfung mit CrimsonTree-Icon\n• Saubere Deinstallation über Windows-Einstellungen -> Apps\n\nJetzt installieren?",
                    install_dir.display()
                )
            } else {
                format!(
                    "Install {APP_NAME} v{APP_VERSION} to:\n\n{}\n\n• Start Menu & Desktop shortcuts with CrimsonTree icon\n• Clean uninstall via Windows Settings -> Apps\n\nInstall now?",
                    install_dir.display()
                )
            };
            if msg_box(&title, &prompt, MB_YESNO | MB_ICONQUESTION) != IDYES {
                return ExitCode::SUCCESS;
            }
        }
    }

    match install_to(&install_dir, !no_shortcuts, !no_register) {
        Ok(exe_path) => {
            if !silent {
                #[cfg(windows)]
                {
                    let title = format!("{APP_NAME} v{APP_VERSION} Setup");
                    let done_msg = if de {
                        format!(
                            "{APP_NAME} v{APP_VERSION} wurde erfolgreich installiert!\n\nZielordner: {}\n\nMöchtest du {APP_NAME} jetzt starten?",
                            install_dir.display()
                        )
                    } else {
                        format!(
                            "{APP_NAME} v{APP_VERSION} has been installed successfully!\n\nLocation: {}\n\nLaunch {APP_NAME} now?",
                            install_dir.display()
                        )
                    };
                    if msg_box(&title, &done_msg, MB_YESNO | MB_ICONINFORMATION) == IDYES {
                        let mut cmd = Command::new(&exe_path);
                        cmd.current_dir(&install_dir);
                        let _ = cmd.spawn();
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if !silent {
                #[cfg(windows)]
                {
                    let title = format!("{APP_NAME} v{APP_VERSION} Setup");
                    let msg = if de {
                        format!("Installation fehlgeschlagen:\n\n{err}")
                    } else {
                        format!("Installation failed:\n\n{err}")
                    };
                    let _ = msg_box(&title, &msg, MB_OK | MB_ICONERROR);
                }
            } else {
                eprintln!("{err}");
            }
            ExitCode::FAILURE
        }
    }
}
