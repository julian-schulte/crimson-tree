use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_blood_bin() -> PathBuf {
    if let Ok(p) = env::var("BLOOD_BIN") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return pb;
        }
    }
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        let candidate = Path::new(&local_app_data)
            .join("Programs")
            .join("Blood")
            .join("bin")
            .join("blood.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("blood")
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    for file in [
        "package.blood",
        "package.lock",
        "main.blood",
        "app.blood",
        "theme.blood",
        "i18n.blood",
        "model.blood",
        "scanner.blood",
        "analytics.blood",
        "export.blood",
        "treemap.blood",
        "roots.blood",
        "crimson_tree_tests.blood",
        "native/win_icon.c",
        "assets/icon.png",
        "assets/icon.ico",
        "assets/crimsontree.rc",
        "locales/en/translation.json",
        "locales/de/translation.json",
    ] {
        println!("cargo:rerun-if-changed={}", manifest_dir.join(file).display());
    }

    // Embed Windows Explorer AppIcon into the launcher executable when rc.exe is available
    #[cfg(windows)]
    embed_windows_icon(&manifest_dir);

    let blood = find_blood_bin();
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    // Clean up older unlocked staged binaries in OUT_DIR
    if let Ok(entries) = std::fs::read_dir(&out_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.starts_with("crimson-tree-blood") && name.ends_with(".exe") {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let staged_exe = out_dir.join(format!("crimson-tree-blood-{stamp}.exe"));
    let status = Command::new(&blood)
        .current_dir(&manifest_dir)
        .args(["build", "crimson_tree.main", "-o"])
        .arg(&staged_exe)
        .status()
        .unwrap_or_else(|e| panic!("failed to invoke Blood compiler ({}): {e}", blood.display()));

    if !status.success() {
        panic!("blood build crimson_tree.main failed with status {status}");
    }

    // Best-effort sync to app/crimson-tree.exe (never fails if an elevated copy is currently open)
    let root_exe = manifest_dir.join("crimson-tree.exe");
    let _ = std::fs::copy(&staged_exe, &root_exe);

    println!("cargo:rustc-env=CRIMSON_BLOOD_BIN={}", staged_exe.display());
}

#[cfg(windows)]
fn embed_windows_icon(manifest_dir: &Path) {
    let rc_file = manifest_dir.join("assets").join("crimsontree.rc");
    if !rc_file.is_file() {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let res_file = out_dir.join("crimsontree.res");

    let rc_bin = find_rc_exe();
    let Some(rc_exe) = rc_bin else { return };

    let ok = Command::new(rc_exe)
        .current_dir(manifest_dir)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if ok && res_file.is_file() {
        println!("cargo:rustc-link-arg={}", res_file.display());
    }
}

#[cfg(windows)]
fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for v in versions.into_iter().rev() {
            let cand = v.join("x64").join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
