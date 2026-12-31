use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let app_dir = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("app root");

    let payload_zip = app_dir
        .join("dist")
        .join("CrimsonTree-0.2.0-Portable-win64.zip");
    println!("cargo:rerun-if-changed={}", payload_zip.display());
    println!("cargo:rustc-env=CRIMSON_PAYLOAD_ZIP={}", payload_zip.display());

    #[cfg(windows)]
    embed_setup_icon(app_dir);
}

#[cfg(windows)]
fn embed_setup_icon(app_dir: &Path) {
    let icon_path = app_dir.join("assets").join("icon.ico");
    if !icon_path.is_file() {
        return;
    }
    println!("cargo:rerun-if-changed={}", icon_path.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = out_dir.join("setup.rc");
    let res_file = out_dir.join("setup.res");

    let icon_escaped = icon_path.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!(
        r#"1 ICON "{icon_escaped}"

1 VERSIONINFO
FILEVERSION 0,2,0,0
PRODUCTVERSION 0,2,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Julian Schulte"
      VALUE "FileDescription", "CrimsonTree v0.2.0 Setup"
      VALUE "FileVersion", "0.2.0.0"
      VALUE "InternalName", "CrimsonTree-Setup"
      VALUE "OriginalFilename", "CrimsonTree-0.2.0-Setup.exe"
      VALUE "ProductName", "CrimsonTree"
      VALUE "ProductVersion", "0.2.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    if std::fs::write(&rc_file, rc_content).is_err() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else { return };
    let ok = Command::new(rc_exe)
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
