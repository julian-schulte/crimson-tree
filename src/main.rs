#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn resolve_blood_binary() -> PathBuf {
    let staged = PathBuf::from(env!("CRIMSON_BLOOD_BIN"));
    if staged.is_file() {
        return staged;
    }
    let manifest_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("crimson-tree.exe");
    if manifest_bin.is_file() {
        return manifest_bin;
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("crimson-tree.exe");
            if sibling.is_file() && sibling != exe {
                return sibling;
            }
        }
    }
    PathBuf::from("crimson-tree.exe")
}

#[cfg(windows)]
fn ps_encode_utf16le_b64(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len() * 2);
    for u in s.encode_utf16() {
        bytes.push((u & 0xFF) as u8);
        bytes.push((u >> 8) as u8);
    }
    b64_encode(&bytes)
}

#[cfg(windows)]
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

#[cfg(windows)]
fn quote_win_arg(raw: &str) -> String {
    let clean = raw.replace(['"', '\r', '\n'], "");
    let trailing_bs = clean.bytes().rev().take_while(|&b| b == b'\\').count();
    let mut out = String::with_capacity(clean.len() + trailing_bs + 2);
    out.push('"');
    out.push_str(&clean);
    for _ in 0..trailing_bs {
        out.push('\\');
    }
    out.push('"');
    out
}

#[cfg(windows)]
fn launch_elevated(blood_bin: &PathBuf, args: &[OsString]) -> ExitCode {
    let exe_str = blood_bin.to_string_lossy();
    let exe_b64 = b64_encode(exe_str.as_bytes());
    let arg_line = args
        .iter()
        .map(|a| quote_win_arg(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let arg_b64 = b64_encode(arg_line.as_bytes());
    let script = if arg_line.is_empty() {
        format!(
            "$e = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String('{exe_b64}')); $p = Start-Process -FilePath $e -Verb RunAs -PassThru; if ($p) {{ $p.WaitForExit(); exit $p.ExitCode }} else {{ exit 0 }}"
        )
    } else {
        format!(
            "$e = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String('{exe_b64}')); $a = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String('{arg_b64}')); $p = Start-Process -FilePath $e -ArgumentList $a -Verb RunAs -PassThru; if ($p) {{ $p.WaitForExit(); exit $p.ExitCode }} else {{ exit 0 }}"
        )
    };
    let enc = ps_encode_utf16le_b64(&script);
    match Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &enc])
        .status()
    {
        Ok(st) => match st.code() {
            Some(code) => ExitCode::from((code & 0xFF) as u8),
            None => ExitCode::SUCCESS,
        },
        Err(err) => {
            eprintln!("Failed to elevate Blood binary {}: {err}", blood_bin.display());
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let blood_bin = resolve_blood_binary();
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut cmd = Command::new(&blood_bin);
    cmd.env("CRIMSON_APP_DIR", env!("CARGO_MANIFEST_DIR"))
        .args(&args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.status() {
        Ok(st) => match st.code() {
            Some(code) => ExitCode::from((code & 0xFF) as u8),
            None => ExitCode::FAILURE,
        },
        Err(err) => {
            #[cfg(windows)]
            if err.raw_os_error() == Some(740) {
                return launch_elevated(&blood_bin, &args);
            }
            eprintln!("Failed to launch Blood binary {}: {err}", blood_bin.display());
            ExitCode::FAILURE
        }
    }
}
