use crate::model::{round_up_block, FsNode, NodeId, ScanError, ScanTree, ISO_SECTOR_BYTES};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub path: PathBuf,
    pub label: String,
    pub fs_name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    #[allow(dead_code)]
    pub cluster_size: u64,
}

impl DriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn used_ratio(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64) as f32
        }
    }
}

pub enum ScanEvent {
    Progress {
        files_scanned: u64,
        folders_scanned: u64,
        bytes_scanned: u64,
        current_path: String,
    },
    Finished(ScanTree),
}

pub struct ScanHandle {
    pub cancel: Arc<AtomicBool>,
    pub rx: Receiver<ScanEvent>,
}

impl ScanHandle {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn is_permission_denied(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::PermissionDenied || err.raw_os_error() == Some(5)
}

/// Returns true when the current process already runs with Administrator / root privileges.
pub fn is_running_as_admin() -> bool {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elev as *mut TOKEN_ELEVATION).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elev.TokenIsElevated != 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn list_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        list_windows_drives()
    }
    #[cfg(not(windows))]
    {
        vec![DriveInfo {
            path: PathBuf::from("/"),
            label: "Root".to_owned(),
            fs_name: "POSIX".to_owned(),
            total_bytes: 0,
            free_bytes: 0,
            cluster_size: 4096,
        }]
    }
}

pub fn start_scan(root: PathBuf, single_thread: bool) -> ScanHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        let start = Instant::now();
        let (drive_total, drive_free, cluster_size) = query_volume_stats(&root);

        let files_counter = Arc::new(AtomicU64::new(0));
        let folders_counter = Arc::new(AtomicU64::new(0));
        let bytes_counter = Arc::new(AtomicU64::new(0));
        let errors: Arc<Mutex<Vec<ScanError>>> = Arc::new(Mutex::new(Vec::new()));
        let last_path: Arc<Mutex<String>> =
            Arc::new(Mutex::new(root.to_string_lossy().into_owned()));

        let progress_done = Arc::new(AtomicBool::new(false));
        let p_done = Arc::clone(&progress_done);
        let p_files = Arc::clone(&files_counter);
        let p_folders = Arc::clone(&folders_counter);
        let p_bytes = Arc::clone(&bytes_counter);
        let p_path = Arc::clone(&last_path);
        let tx_prog = tx.clone();

        let reporter = thread::spawn(move || {
            while !p_done.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(80));
                if p_done.load(Ordering::Relaxed) {
                    break;
                }
                let current_path = p_path.lock().map(|s| s.clone()).unwrap_or_default();
                let _ = tx_prog.send(ScanEvent::Progress {
                    files_scanned: p_files.load(Ordering::Relaxed),
                    folders_scanned: p_folders.load(Ordering::Relaxed),
                    bytes_scanned: p_bytes.load(Ordering::Relaxed),
                    current_path,
                });
            }
        });

        let ctx = WalkContext {
            cluster_size,
            single_thread,
            cancel: Arc::clone(&cancel_worker),
            files_counter,
            folders_counter,
            bytes_counter,
            errors: Arc::clone(&errors),
            last_path,
        };

        let raw_root = scan_dir_recursive(&root, 0, &ctx);

        progress_done.store(true, Ordering::Relaxed);
        let _ = reporter.join();

        let mut tree = ScanTree::empty(root);
        tree.cluster_size = cluster_size;
        tree.drive_total = drive_total;
        tree.drive_free = drive_free;
        tree.elapsed_ms = start.elapsed().as_millis();
        tree.stopped = cancel_worker.load(Ordering::Relaxed);
        tree.complete = !tree.stopped;
        if let Ok(mut errs) = errors.lock() {
            tree.errors = std::mem::take(&mut *errs);
        }

        if let Some(raw) = raw_root {
            let root_id = flatten_raw(raw, None, &mut tree.nodes);
            tree.root_id = Some(root_id);
        }

        let _ = tx.send(ScanEvent::Finished(tree));
    });

    ScanHandle { cancel, rx }
}

struct WalkContext {
    cluster_size: u64,
    single_thread: bool,
    cancel: Arc<AtomicBool>,
    files_counter: Arc<AtomicU64>,
    folders_counter: Arc<AtomicU64>,
    bytes_counter: Arc<AtomicU64>,
    errors: Arc<Mutex<Vec<ScanError>>>,
    last_path: Arc<Mutex<String>>,
}

struct RawNode {
    name: String,
    path: PathBuf,
    is_dir: bool,
    depth: u32,
    size: u64,
    allocated: u64,
    optical_size: u64,
    file_count: u64,
    folder_count: u64,
    subdirs: Vec<RawNode>,
    direct_files: Vec<RawNode>,
    modified: i64,
    accessed: i64,
    created: i64,
    attributes: u32,
    attr_string: String,
    is_compressed: bool,
    is_partially_compressed: bool,
    extension: String,
    file_type: String,
    owner: String,
}

fn scan_dir_recursive(path: &Path, depth: u32, ctx: &WalkContext) -> Option<RawNode> {
    if ctx.cancel.load(Ordering::Relaxed) {
        return None;
    }

    let name = display_name(path);
    let meta = fs::symlink_metadata(path).ok();
    let (mut modified, mut accessed, created, attrs, is_comp) = extract_meta(meta.as_ref(), true);

    // Prevent symlink / junction loop recursion (except when root itself is a junction)
    if depth > 0 && is_reparse_point(attrs, meta.as_ref()) {
        return None;
    }

    ctx.folders_counter.fetch_add(1, Ordering::Relaxed);
    if depth <= 2 {
        if let Ok(mut lp) = ctx.last_path.try_lock() {
            *lp = path.to_string_lossy().into_owned();
        }
    }

    let entries = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(e) => {
            if let Ok(mut errs) = ctx.errors.lock() {
                if errs.len() < 5000 {
                    errs.push(ScanError {
                        path: path.to_path_buf(),
                        is_access_denied: is_permission_denied(&e),
                        message: e.to_string(),
                    });
                }
            }
            return Some(RawNode {
                name,
                path: path.to_path_buf(),
                is_dir: true,
                depth,
                size: 0,
                allocated: 0,
                optical_size: 0,
                file_count: 0,
                folder_count: 0,
                subdirs: Vec::new(),
                direct_files: Vec::new(),
                modified,
                accessed,
                created,
                attributes: attrs,
                attr_string: format_attributes(attrs, true),
                is_compressed: is_comp,
                is_partially_compressed: false,
                extension: String::new(),
                file_type: "Folder".to_owned(),
                owner: String::new(),
            });
        }
    };

    let mut child_dirs: Vec<PathBuf> = Vec::new();
    let mut direct_files: Vec<RawNode> = Vec::new();

    for entry_res in entries {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                if let Ok(mut errs) = ctx.errors.lock() {
                    if errs.len() < 5000 {
                        errs.push(ScanError {
                            path: path.to_path_buf(),
                            is_access_denied: is_permission_denied(&e),
                            message: e.to_string(),
                        });
                    }
                }
                continue;
            }
        };

        let child_path = entry.path();
        let child_meta = match fs::symlink_metadata(&child_path) {
            Ok(m) => m,
            Err(e) => {
                if let Ok(mut errs) = ctx.errors.lock() {
                    if errs.len() < 5000 {
                        errs.push(ScanError {
                            path: child_path,
                            is_access_denied: is_permission_denied(&e),
                            message: e.to_string(),
                        });
                    }
                }
                continue;
            }
        };

        let (f_mod, f_acc, f_cre, f_attrs, f_comp) =
            extract_meta(Some(&child_meta), child_meta.is_dir());

        if child_meta.is_dir() {
            if is_reparse_point(f_attrs, Some(&child_meta)) {
                continue;
            }
            child_dirs.push(child_path);
        } else {
            if child_meta.file_type().is_symlink() {
                continue;
            }
            let size = child_meta.len();
            let allocated = query_allocated_size(&child_path, size, ctx.cluster_size, f_attrs);
            let optical = round_up_block(size, ISO_SECTOR_BYTES);
            let ext = child_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let ftype = describe_file_type(&ext);

            ctx.files_counter.fetch_add(1, Ordering::Relaxed);
            ctx.bytes_counter.fetch_add(size, Ordering::Relaxed);

            direct_files.push(RawNode {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: child_path,
                is_dir: false,
                depth: depth + 1,
                size,
                allocated,
                optical_size: optical,
                file_count: 1,
                folder_count: 0,
                subdirs: Vec::new(),
                direct_files: Vec::new(),
                modified: f_mod,
                accessed: f_acc,
                created: f_cre,
                attributes: f_attrs,
                attr_string: format_attributes(f_attrs, false),
                is_compressed: f_comp || (size > 0 && allocated < size),
                is_partially_compressed: false,
                extension: ext,
                file_type: ftype,
                owner: String::new(),
            });
        }
    }

    let subdirs: Vec<RawNode> = if ctx.single_thread || child_dirs.len() <= 1 || depth > 4 {
        child_dirs
            .iter()
            .filter_map(|p| scan_dir_recursive(p, depth + 1, ctx))
            .collect()
    } else {
        child_dirs
            .par_iter()
            .filter_map(|p| scan_dir_recursive(p, depth + 1, ctx))
            .collect()
    };

    let mut total_size = 0u64;
    let mut total_alloc = 0u64;
    let mut total_opt = 0u64;
    let mut total_files = 0u64;
    let mut total_folders = 0u64;
    let mut any_comp = is_comp;
    let mut all_comp = is_comp;

    for f in &direct_files {
        total_size = total_size.saturating_add(f.size);
        total_alloc = total_alloc.saturating_add(f.allocated);
        total_opt = total_opt.saturating_add(f.optical_size);
        total_files = total_files.saturating_add(1);
        modified = modified.max(f.modified);
        accessed = accessed.max(f.accessed);
        if f.is_compressed {
            any_comp = true;
        } else {
            all_comp = false;
        }
    }

    for d in &subdirs {
        total_size = total_size.saturating_add(d.size);
        total_alloc = total_alloc.saturating_add(d.allocated);
        total_opt = total_opt.saturating_add(d.optical_size);
        total_files = total_files.saturating_add(d.file_count);
        total_folders = total_folders.saturating_add(1 + d.folder_count);
        modified = modified.max(d.modified);
        accessed = accessed.max(d.accessed);
        if d.is_compressed || d.is_partially_compressed {
            any_comp = true;
        }
        if !d.is_compressed {
            all_comp = false;
        }
    }

    let is_compressed = all_comp && (total_files > 0 || is_comp);
    let is_partially_compressed = any_comp && !is_compressed;

    Some(RawNode {
        name,
        path: path.to_path_buf(),
        is_dir: true,
        depth,
        size: total_size,
        allocated: total_alloc,
        optical_size: total_opt,
        file_count: total_files,
        folder_count: total_folders,
        subdirs,
        direct_files,
        modified,
        accessed,
        created,
        attributes: attrs,
        attr_string: format_attributes(attrs, true),
        is_compressed,
        is_partially_compressed,
        extension: String::new(),
        file_type: "Folder".to_owned(),
        owner: query_owner_fast(path, depth),
    })
}

fn flatten_raw(raw: RawNode, parent: Option<NodeId>, out: &mut Vec<FsNode>) -> NodeId {
    let id = out.len();
    out.push(FsNode {
        id,
        parent,
        name: raw.name,
        path: raw.path,
        is_dir: raw.is_dir,
        depth: raw.depth,
        size: raw.size,
        allocated: raw.allocated,
        optical_size: raw.optical_size,
        file_count: raw.file_count,
        folder_count: raw.folder_count,
        subdirs: Vec::new(),
        direct_files: Vec::new(),
        modified: raw.modified,
        accessed: raw.accessed,
        created: raw.created,
        attributes: raw.attributes,
        attr_string: raw.attr_string,
        is_compressed: raw.is_compressed,
        is_partially_compressed: raw.is_partially_compressed,
        extension: raw.extension,
        file_type: raw.file_type,
        owner: raw.owner,
    });

    let mut subdir_ids = Vec::with_capacity(raw.subdirs.len());
    for d in raw.subdirs {
        subdir_ids.push(flatten_raw(d, Some(id), out));
    }

    let mut file_ids = Vec::with_capacity(raw.direct_files.len());
    for f in raw.direct_files {
        file_ids.push(flatten_raw(f, Some(id), out));
    }

    // Default initial sort: largest allocated space on disk first (matches TreeSize Free)
    subdir_ids.sort_by(|&a, &b| {
        out[b]
            .allocated
            .cmp(&out[a].allocated)
            .then_with(|| out[b].size.cmp(&out[a].size))
    });
    file_ids.sort_by(|&a, &b| {
        out[b]
            .allocated
            .cmp(&out[a].allocated)
            .then_with(|| out[b].size.cmp(&out[a].size))
    });

    out[id].subdirs = subdir_ids;
    out[id].direct_files = file_ids;
    id
}

fn display_name(path: &Path) -> String {
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        if !name.is_empty() {
            return name.to_owned();
        }
    }
    path.to_string_lossy().into_owned()
}

fn sys_time_to_epoch(t: std::io::Result<SystemTime>) -> i64 {
    t.ok()
        .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn extract_meta(meta: Option<&fs::Metadata>, is_dir: bool) -> (i64, i64, i64, u32, bool) {
    let Some(m) = meta else {
        return (0, 0, 0, if is_dir { 0x10 } else { 0 }, false);
    };
    let modified = sys_time_to_epoch(m.modified());
    let accessed = sys_time_to_epoch(m.accessed());
    let created = sys_time_to_epoch(m.created());

    #[cfg(windows)]
    let attrs = {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes()
    };
    #[cfg(not(windows))]
    let attrs = if is_dir { 0x10 } else { 0 };

    let is_comp = (attrs & 0x0800) != 0; // FILE_ATTRIBUTE_COMPRESSED
    (modified, accessed, created, attrs, is_comp)
}

fn is_reparse_point(attrs: u32, meta: Option<&fs::Metadata>) -> bool {
    if (attrs & 0x0400) != 0 {
        return true; // FILE_ATTRIBUTE_REPARSE_POINT
    }
    meta.map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

fn format_attributes(attrs: u32, is_dir: bool) -> String {
    let mut s = String::with_capacity(8);
    if (attrs & 0x0001) != 0 {
        s.push('R');
    }
    if (attrs & 0x0002) != 0 {
        s.push('H');
    }
    if (attrs & 0x0004) != 0 {
        s.push('S');
    }
    if is_dir || (attrs & 0x0010) != 0 {
        s.push('D');
    }
    if (attrs & 0x0020) != 0 {
        s.push('A');
    }
    if (attrs & 0x0800) != 0 {
        s.push('C');
    }
    if (attrs & 0x0200) != 0 {
        s.push('P');
    }
    if (attrs & 0x0100) != 0 {
        s.push('T');
    }
    if (attrs & 0x1000) != 0 {
        s.push('O');
    }
    if (attrs & 0x0400) != 0 {
        s.push('L');
    }
    if (attrs & 0x4000) != 0 {
        s.push('E');
    }
    s
}

fn describe_file_type(ext: &str) -> String {
    match ext {
        "" => "File".to_owned(),
        "exe" | "msi" | "com" => "Application".to_owned(),
        "dll" | "sys" | "ocx" => "System Binary".to_owned(),
        "rs" | "py" | "js" | "ts" | "tsx" | "c" | "cpp" | "h" | "cs" | "go" | "java" => {
            "Source Code".to_owned()
        }
        "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" => "Config / Data".to_owned(),
        "md" | "txt" | "log" | "csv" => "Text Document".to_owned(),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => "Office / PDF".to_owned(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "ico" | "psd" => {
            "Image".to_owned()
        }
        "mp4" | "mkv" | "mov" | "avi" | "webm" => "Video".to_owned(),
        "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" => "Audio".to_owned(),
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "iso" => "Archive".to_owned(),
        "pdb" | "rlib" | "rmeta" | "o" | "obj" | "lib" | "class" => "Build Artifact".to_owned(),
        other => format!("{} File", other.to_ascii_uppercase()),
    }
}

fn query_owner_fast(_path: &Path, depth: u32) -> String {
    // Keep scanning fast: expose local user env for root/top levels without per-file ACL stalls
    if depth <= 1 {
        std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "-".to_owned())
    } else {
        String::new()
    }
}

#[cfg(windows)]
fn to_wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

#[cfg(windows)]
fn query_allocated_size(path: &Path, size: u64, cluster_size: u64, attrs: u32) -> u64 {
    if size == 0 {
        return 0;
    }
    const FILE_ATTR_SPARSE: u32 = 0x0200;
    const FILE_ATTR_REPARSE: u32 = 0x0400;
    const FILE_ATTR_COMPRESSED: u32 = 0x0800;
    const FILE_ATTR_OFFLINE: u32 = 0x1000;
    const FILE_ATTR_RECALL_ON_OPEN: u32 = 0x0004_0000;
    const FILE_ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

    let cloud_placeholder =
        (attrs & (FILE_ATTR_OFFLINE | FILE_ATTR_RECALL_ON_OPEN | FILE_ATTR_RECALL_ON_DATA_ACCESS))
            != 0;
    let special_storage = (attrs & (FILE_ATTR_COMPRESSED | FILE_ATTR_SPARSE | FILE_ATTR_REPARSE))
        != 0
        || cloud_placeholder;

    // Query exact physical size for sparse, NTFS/WOF-compressed, cloud-placeholder, or large (>=1 MiB) files.
    if special_storage || size >= 1_048_576 {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE};
        let wide = to_wide(path);
        let mut high: u32 = 0;
        let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
        if low != INVALID_FILE_SIZE || unsafe { GetLastError() } == 0 {
            let physical = ((high as u64) << 32) | (low as u64);
            return if physical < 700 {
                physical
            } else {
                round_up_block(physical, cluster_size)
            };
        }
        if cloud_placeholder {
            return 0;
        }
    }
    // Resident NTFS files < ~700 bytes fit inside the MFT record; larger files round to cluster size.
    if size < 700 {
        size
    } else {
        round_up_block(size, cluster_size)
    }
}

#[cfg(not(windows))]
fn query_allocated_size(_path: &Path, size: u64, cluster_size: u64, _attrs: u32) -> u64 {
    round_up_block(size, cluster_size)
}

#[cfg(windows)]
fn query_volume_stats(path: &Path) -> (u64, u64, u64) {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDiskFreeSpaceW};

    let root = extract_drive_root(path).unwrap_or_else(|| path.to_path_buf());
    let wide = to_wide(&root);

    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;
    let ok_space = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };

    let mut sectors_per_cluster: u32 = 0;
    let mut bytes_per_sector: u32 = 0;
    let mut free_clusters: u32 = 0;
    let mut total_clusters: u32 = 0;
    let ok_cluster = unsafe {
        GetDiskFreeSpaceW(
            wide.as_ptr(),
            &mut sectors_per_cluster,
            &mut bytes_per_sector,
            &mut free_clusters,
            &mut total_clusters,
        )
    };

    let cluster = if ok_cluster != 0 && sectors_per_cluster > 0 && bytes_per_sector > 0 {
        (sectors_per_cluster as u64) * (bytes_per_sector as u64)
    } else {
        4096
    };

    if ok_space != 0 {
        (total, free, cluster)
    } else {
        (0, 0, cluster)
    }
}

#[cfg(not(windows))]
fn query_volume_stats(_path: &Path) -> (u64, u64, u64) {
    (0, 0, 4096)
}

#[cfg(windows)]
fn extract_drive_root(path: &Path) -> Option<PathBuf> {
    let s = path.to_string_lossy();
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        let letter = bytes[0] as char;
        return Some(PathBuf::from(format!("{letter}:\\")));
    }
    None
}

#[cfg(windows)]
fn list_windows_drives() -> Vec<DriveInfo> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };

    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();

    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root_str = format!("{letter}:\\");
        let root = PathBuf::from(&root_str);
        let wide = to_wide(&root);
        let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
        // Fixed (3), Removable (2), Remote (4), Ramdisk (6)
        if !matches!(dtype, 2 | 3 | 4 | 6) {
            continue;
        }
        let (total_bytes, free_bytes, cluster_size) = query_volume_stats(&root);
        if total_bytes == 0 {
            continue;
        }

        let mut vol_name = [0u16; 128];
        let mut fs_name = [0u16; 64];
        let mut serial = 0u32;
        let mut max_comp = 0u32;
        let mut flags = 0u32;

        let ok = unsafe {
            GetVolumeInformationW(
                wide.as_ptr(),
                vol_name.as_mut_ptr(),
                vol_name.len() as u32,
                &mut serial,
                &mut max_comp,
                &mut flags,
                fs_name.as_mut_ptr(),
                fs_name.len() as u32,
            )
        };

        let label = if ok != 0 {
            let end = vol_name.iter().position(|&c| c == 0).unwrap_or(0);
            String::from_utf16_lossy(&vol_name[..end])
        } else {
            String::new()
        };

        let fs = if ok != 0 {
            let end = fs_name.iter().position(|&c| c == 0).unwrap_or(0);
            String::from_utf16_lossy(&fs_name[..end])
        } else {
            "NTFS".to_owned()
        };

        drives.push(DriveInfo {
            path: root,
            label: if label.is_empty() {
                format!("Local Disk ({letter}:)")
            } else {
                format!("{label} ({letter}:)")
            },
            fs_name: fs,
            total_bytes,
            free_bytes,
            cluster_size,
        });
    }
    drives
}
