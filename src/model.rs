use chrono::{Local, TimeZone};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type NodeId = usize;

pub const ISO_SECTOR_BYTES: u64 = 2048;
pub const LARGE_ELEMENT_PCT_THRESHOLD: f64 = 15.0;

#[derive(Debug, Clone)]
pub struct FsNode {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: u32,
    pub size: u64,
    pub allocated: u64,
    pub optical_size: u64,
    pub file_count: u64,
    pub folder_count: u64,
    pub subdirs: Vec<NodeId>,
    pub direct_files: Vec<NodeId>,
    pub modified: i64,
    pub accessed: i64,
    pub created: i64,
    #[allow(dead_code)]
    pub attributes: u32,
    pub attr_string: String,
    pub is_compressed: bool,
    pub is_partially_compressed: bool,
    pub extension: String,
    pub file_type: String,
    pub owner: String,
}

#[derive(Debug, Clone, Default)]
pub struct NodeMetrics {
    pub size: u64,
    pub allocated: u64,
    pub optical_size: u64,
    pub file_count: u64,
    pub folder_count: u64,
    pub visible: bool,
}

#[derive(Debug, Clone)]
pub struct ScanError {
    pub path: PathBuf,
    pub message: String,
    pub is_access_denied: bool,
}

#[derive(Debug, Clone)]
pub struct ScanTree {
    pub root_path: PathBuf,
    pub nodes: Vec<FsNode>,
    pub root_id: Option<NodeId>,
    pub cluster_size: u64,
    pub drive_total: u64,
    pub drive_free: u64,
    pub errors: Vec<ScanError>,
    pub elapsed_ms: u128,
    pub complete: bool,
    pub stopped: bool,
}

impl ScanTree {
    pub fn empty(root_path: PathBuf) -> Self {
        Self {
            root_path,
            nodes: Vec::new(),
            root_id: None,
            cluster_size: 4096,
            drive_total: 0,
            drive_free: 0,
            errors: Vec::new(),
            elapsed_ms: 0,
            complete: false,
            stopped: false,
        }
    }

    #[allow(dead_code)]
    pub fn total_size(&self) -> u64 {
        self.root_id
            .and_then(|id| self.nodes.get(id))
            .map(|n| n.size)
            .unwrap_or(0)
    }

    pub fn total_files(&self) -> u64 {
        self.root_id
            .and_then(|id| self.nodes.get(id))
            .map(|n| n.file_count)
            .unwrap_or(0)
    }

    pub fn total_folders(&self) -> u64 {
        self.root_id
            .and_then(|id| self.nodes.get(id))
            .map(|n| n.folder_count)
            .unwrap_or(0)
    }

    pub fn access_denied_count(&self) -> usize {
        self.errors.iter().filter(|e| e.is_access_denied).count()
    }

    pub fn compute_metrics(
        &self,
        rules: &[FilterRule],
        hide_empty: bool,
    ) -> (Vec<NodeMetrics>, u64) {
        let len = self.nodes.len();
        let mut metrics = vec![NodeMetrics::default(); len];
        let active_rules: Vec<CompiledRule> = rules
            .iter()
            .filter(|r| r.enabled && !r.pattern.trim().is_empty())
            .filter_map(CompiledRule::compile)
            .collect();

        let has_include = active_rules.iter().any(|r| r.is_include());
        let mut excluded_files = 0u64;

        if let Some(root) = self.root_id {
            compute_recursive(
                self,
                root,
                &active_rules,
                has_include,
                hide_empty,
                &mut metrics,
                &mut excluded_files,
            );
            if let Some(m) = metrics.get_mut(root) {
                m.visible = true;
            }
        }
        (metrics, excluded_files)
    }
}

fn compute_recursive(
    tree: &ScanTree,
    id: NodeId,
    rules: &[CompiledRule],
    has_include: bool,
    hide_empty: bool,
    out: &mut [NodeMetrics],
    excluded_files: &mut u64,
) {
    let node = &tree.nodes[id];
    if !node.is_dir {
        let matched = matches_rules(node, rules, has_include);
        if matched {
            out[id] = NodeMetrics {
                size: node.size,
                allocated: node.allocated,
                optical_size: node.optical_size,
                file_count: 1,
                folder_count: 0,
                visible: true,
            };
        } else {
            *excluded_files += 1;
            out[id].visible = false;
        }
        return;
    }

    // Folder-level exclusion check
    if !rules.is_empty() && folder_explicitly_excluded(node, rules) {
        *excluded_files += node.file_count;
        out[id].visible = false;
        return;
    }

    let mut size = 0u64;
    let mut allocated = 0u64;
    let mut optical = 0u64;
    let mut files = 0u64;
    let mut folders = 0u64;

    for &fid in &node.direct_files {
        compute_recursive(tree, fid, rules, has_include, hide_empty, out, excluded_files);
        let fm = &out[fid];
        if fm.visible {
            size = size.saturating_add(fm.size);
            allocated = allocated.saturating_add(fm.allocated);
            optical = optical.saturating_add(fm.optical_size);
            files = files.saturating_add(fm.file_count);
        }
    }

    for &did in &node.subdirs {
        compute_recursive(tree, did, rules, has_include, hide_empty, out, excluded_files);
        let dm = &out[did];
        if dm.visible {
            size = size.saturating_add(dm.size);
            allocated = allocated.saturating_add(dm.allocated);
            optical = optical.saturating_add(dm.optical_size);
            files = files.saturating_add(dm.file_count);
            folders = folders.saturating_add(1 + dm.folder_count);
        }
    }

    let visible = if hide_empty && files == 0 {
        false
    } else if has_include && files == 0 {
        false
    } else {
        true
    };

    out[id] = NodeMetrics {
        size,
        allocated,
        optical_size: optical,
        file_count: files,
        folder_count: folders,
        visible,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    Size,
    Allocated,
    FileCount,
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeUnit {
    Auto,
    Tb,
    Gb,
    Mb,
    Kb,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColumnId {
    Size,
    Allocated,
    Files,
    Folders,
    Percent,
    Modified,
    Accessed,
    Created,
    Compression,
    Attributes,
    FileType,
    AvgSize,
    DirLevel,
    PathLen,
    Optical,
    FullPath,
    ContainingPath,
    Owner,
}

impl ColumnId {
    pub const ALL: &'static [ColumnId] = &[
        ColumnId::Size,
        ColumnId::Allocated,
        ColumnId::Files,
        ColumnId::Folders,
        ColumnId::Percent,
        ColumnId::Modified,
        ColumnId::Accessed,
        ColumnId::Created,
        ColumnId::Compression,
        ColumnId::Attributes,
        ColumnId::FileType,
        ColumnId::AvgSize,
        ColumnId::DirLevel,
        ColumnId::PathLen,
        ColumnId::Optical,
        ColumnId::FullPath,
        ColumnId::ContainingPath,
        ColumnId::Owner,
    ];

    pub fn simple_defaults() -> Vec<ColumnId> {
        vec![ColumnId::Allocated, ColumnId::Percent, ColumnId::Files]
    }

    pub fn defaults() -> Vec<ColumnId> {
        vec![
            ColumnId::Size,
            ColumnId::Allocated,
            ColumnId::Files,
            ColumnId::Folders,
            ColumnId::Percent,
            ColumnId::Modified,
            ColumnId::Attributes,
        ]
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            ColumnId::Size => "columns.size",
            ColumnId::Allocated => "columns.allocated",
            ColumnId::Files => "columns.files",
            ColumnId::Folders => "columns.folders",
            ColumnId::Percent => "columns.percent",
            ColumnId::Modified => "columns.modified",
            ColumnId::Accessed => "columns.accessed",
            ColumnId::Created => "columns.created",
            ColumnId::Compression => "columns.compression",
            ColumnId::Attributes => "columns.attributes",
            ColumnId::FileType => "columns.fileType",
            ColumnId::AvgSize => "columns.avgSize",
            ColumnId::DirLevel => "columns.dirLevel",
            ColumnId::PathLen => "columns.pathLen",
            ColumnId::Optical => "columns.optical",
            ColumnId::FullPath => "columns.fullPath",
            ColumnId::ContainingPath => "columns.containingPath",
            ColumnId::Owner => "columns.owner",
        }
    }

    pub fn width(self) -> f32 {
        match self {
            ColumnId::Size | ColumnId::Allocated | ColumnId::Optical | ColumnId::AvgSize => 94.0,
            ColumnId::Files => 96.0,
            ColumnId::Folders => 86.0,
            ColumnId::Percent => 132.0,
            ColumnId::Modified | ColumnId::Accessed | ColumnId::Created => 104.0,
            ColumnId::Compression | ColumnId::DirLevel | ColumnId::PathLen => 68.0,
            ColumnId::Attributes => 74.0,
            ColumnId::FileType => 104.0,
            ColumnId::Owner => 116.0,
            ColumnId::FullPath | ColumnId::ContainingPath => 240.0,
        }
    }

    pub fn right_aligned(self) -> bool {
        matches!(
            self,
            ColumnId::Size
                | ColumnId::Allocated
                | ColumnId::Files
                | ColumnId::Folders
                | ColumnId::Percent
                | ColumnId::Compression
                | ColumnId::AvgSize
                | ColumnId::DirLevel
                | ColumnId::PathLen
                | ColumnId::Optical
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Col(ColumnId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            column: SortColumn::Col(ColumnId::Allocated),
            descending: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTarget {
    FileName,
    FolderName,
    FullPath,
    Extension,
}

impl FilterTarget {
    pub const ALL: &'static [FilterTarget] = &[
        FilterTarget::FileName,
        FilterTarget::FolderName,
        FilterTarget::FullPath,
        FilterTarget::Extension,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            FilterTarget::FileName => "filter.target.fileName",
            FilterTarget::FolderName => "filter.target.folderName",
            FilterTarget::FullPath => "filter.target.fullPath",
            FilterTarget::Extension => "filter.target.extension",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOp {
    WildcardInclude,
    WildcardExclude,
    RegexInclude,
    RegexExclude,
    ExactInclude,
    ExactExclude,
}

impl FilterOp {
    pub const ALL: &'static [FilterOp] = &[
        FilterOp::WildcardInclude,
        FilterOp::WildcardExclude,
        FilterOp::RegexInclude,
        FilterOp::RegexExclude,
        FilterOp::ExactInclude,
        FilterOp::ExactExclude,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            FilterOp::WildcardInclude => "filter.op.wildcardInclude",
            FilterOp::WildcardExclude => "filter.op.wildcardExclude",
            FilterOp::RegexInclude => "filter.op.regexInclude",
            FilterOp::RegexExclude => "filter.op.regexExclude",
            FilterOp::ExactInclude => "filter.op.exactInclude",
            FilterOp::ExactExclude => "filter.op.exactExclude",
        }
    }

    pub fn is_include(self) -> bool {
        matches!(
            self,
            FilterOp::WildcardInclude | FilterOp::RegexInclude | FilterOp::ExactInclude
        )
    }
}

#[derive(Debug, Clone)]
pub struct FilterRule {
    pub enabled: bool,
    pub target: FilterTarget,
    pub op: FilterOp,
    pub pattern: String,
}

impl Default for FilterRule {
    fn default() -> Self {
        Self {
            enabled: true,
            target: FilterTarget::FileName,
            op: FilterOp::WildcardInclude,
            pattern: String::new(),
        }
    }
}

enum CompiledMatcher {
    Wildcard(String),
    Regex(regex::Regex),
    Exact(String),
}

struct CompiledRule {
    target: FilterTarget,
    op: FilterOp,
    matcher: CompiledMatcher,
}

impl CompiledRule {
    fn compile(rule: &FilterRule) -> Option<Self> {
        let pat = rule.pattern.trim();
        if pat.is_empty() {
            return None;
        }
        let matcher = match rule.op {
            FilterOp::WildcardInclude | FilterOp::WildcardExclude => {
                CompiledMatcher::Wildcard(pat.to_lowercase())
            }
            FilterOp::RegexInclude | FilterOp::RegexExclude => {
                // ReDoS-safe linear-time Rust regex with bounded DFA size
                let re = RegexBuilder::new(pat)
                    .case_insensitive(true)
                    .size_limit(1 << 20)
                    .build()
                    .ok()?;
                CompiledMatcher::Regex(re)
            }
            FilterOp::ExactInclude | FilterOp::ExactExclude => {
                CompiledMatcher::Exact(pat.to_lowercase())
            }
        };
        Some(Self {
            target: rule.target,
            op: rule.op,
            matcher,
        })
    }

    fn is_include(&self) -> bool {
        self.op.is_include()
    }

    fn test_str(&self, value: &str) -> bool {
        match &self.matcher {
            CompiledMatcher::Wildcard(p) => wildcard_match(p, &value.to_lowercase()),
            CompiledMatcher::Regex(re) => re.is_match(value),
            CompiledMatcher::Exact(p) => value.to_lowercase() == *p,
        }
    }
}

pub fn validate_regex_pattern(pattern: &str) -> bool {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(1 << 20)
        .build()
        .is_ok()
}

fn folder_explicitly_excluded(node: &FsNode, rules: &[CompiledRule]) -> bool {
    for r in rules {
        if r.is_include() {
            continue;
        }
        match r.target {
            FilterTarget::FolderName => {
                if r.test_str(&node.name) {
                    return true;
                }
            }
            FilterTarget::FullPath => {
                if r.test_str(&node.path.to_string_lossy()) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn matches_rules(node: &FsNode, rules: &[CompiledRule], has_include: bool) -> bool {
    if rules.is_empty() {
        return true;
    }
    let path_str = node.path.to_string_lossy();
    let mut included = !has_include;

    for r in rules {
        let candidate: &str = match r.target {
            FilterTarget::FileName => &node.name,
            FilterTarget::FolderName => {
                // Check parent folder path segments for file matching
                &path_str
            }
            FilterTarget::FullPath => &path_str,
            FilterTarget::Extension => &node.extension,
        };
        let hit = r.test_str(candidate);
        if r.is_include() {
            if hit {
                included = true;
            }
        } else if hit {
            return false;
        }
    }
    included
}

/// Iterative O(N*M) wildcard matcher supporting `*` and `?` (safe from stack overflow or ReDoS).
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn round_up_block(bytes: u64, block: u64) -> u64 {
    if bytes == 0 || block == 0 {
        return 0;
    }
    bytes.div_ceil(block).saturating_mul(block)
}

pub fn format_size(bytes: u64, unit: SizeUnit, decimals: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;
    let d = decimals.min(3);
    let b = bytes as f64;

    match unit {
        SizeUnit::B => format!("{} B", format_count(bytes)),
        SizeUnit::Kb => format!("{:.*} KB", d, b / KB),
        SizeUnit::Mb => format!("{:.*} MB", d, b / MB),
        SizeUnit::Gb => format!("{:.*} GB", d, b / GB),
        SizeUnit::Tb => format!("{:.*} TB", d, b / TB),
        SizeUnit::Auto => {
            if b >= TB {
                format!("{:.*} TB", d, b / TB)
            } else if b >= GB {
                format!("{:.*} GB", d, b / GB)
            } else if b >= MB {
                format!("{:.*} MB", d, b / MB)
            } else if b >= KB {
                format!("{:.*} KB", d, b / KB)
            } else {
                format!("{} B", format_count(bytes))
            }
        }
    }
}

pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &ch) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch as char);
    }
    out
}

pub fn format_timestamp(epoch_secs: i64, show_time: bool) -> String {
    if epoch_secs <= 0 {
        return "-".to_owned();
    }
    match Local.timestamp_opt(epoch_secs, 0).single() {
        Some(dt) => {
            if show_time {
                dt.format("%Y-%m-%d %H:%M").to_string()
            } else {
                dt.format("%Y-%m-%d").to_string()
            }
        }
        None => "-".to_owned(),
    }
}

pub fn format_percent(pct: f64) -> String {
    format!("{:.1}%", pct.clamp(0.0, 100.0))
}

/// Validates a new single directory name against path traversal and Windows reserved names.
pub fn validate_folder_name(name: &str) -> Result<(), &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("empty_or_dot");
    }
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return Err("trailing_dot_or_space");
    }
    const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if trimmed.chars().any(|c| c.is_control() || FORBIDDEN.contains(&c)) {
        return Err("forbidden_char");
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&stem.as_str()) {
        return Err("reserved_name");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matching_works() {
        assert!(wildcard_match("*.rs", "main.rs"));
        assert!(wildcard_match("*node_modules*", "c:\\proj\\node_modules\\pkg"));
        assert!(wildcard_match("file_?.txt", "file_1.txt"));
        assert!(!wildcard_match("*.log", "main.rs"));
    }

    #[test]
    fn folder_name_validation_blocks_traversal_and_reserved() {
        assert!(validate_folder_name("Reports_2026").is_ok());
        assert!(validate_folder_name("../escape").is_err());
        assert!(validate_folder_name("a\\b").is_err());
        assert!(validate_folder_name("CON").is_err());
        assert!(validate_folder_name("nul.txt").is_err());
        assert!(validate_folder_name("bad.").is_err());
        assert!(validate_folder_name("").is_err());
    }

    #[test]
    fn size_formatting_matches_binary_units() {
        assert_eq!(format_size(0, SizeUnit::Auto, 1), "0 B");
        assert_eq!(format_size(1536, SizeUnit::Auto, 1), "1.5 KB");
        assert_eq!(format_size(1024 * 1024 * 2, SizeUnit::Mb, 1), "2.0 MB");
        assert_eq!(format_count(1234567), "1,234,567");
    }
}
