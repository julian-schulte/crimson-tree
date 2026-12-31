use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn resolve_blood_binary() -> PathBuf {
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

fn main() -> ExitCode {
    let blood_bin = resolve_blood_binary();
    let args: Vec<_> = env::args_os().skip(1).collect();
    match Command::new(&blood_bin).args(args).status() {
        Ok(st) => match st.code() {
            Some(code) => ExitCode::from((code & 0xFF) as u8),
            None => ExitCode::FAILURE,
        },
        Err(err) => {
            eprintln!("Failed to launch Blood binary {}: {err}", blood_bin.display());
            ExitCode::FAILURE
        }
    }
}
