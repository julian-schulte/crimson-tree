use crate::model::{NodeId, NodeMetrics, ScanTree};
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub const TOP_FILES_LIMIT: usize = 100;
pub const HEAD_HASH_BYTES: usize = 65_536;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TopFileEntry {
    pub node_id: NodeId,
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub allocated: u64,
    pub modified: i64,
    pub extension: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct FileTypeStat {
    pub extension: String,
    pub total_size: u64,
    pub allocated: u64,
    pub file_count: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeBucketKind {
    Week,
    Month,
    Quarter,
    Year,
    Stale,
}

impl AgeBucketKind {
    pub fn i18n_key(self) -> &'static str {
        match self {
            AgeBucketKind::Week => "analytics.ageWeek",
            AgeBucketKind::Month => "analytics.ageMonth",
            AgeBucketKind::Quarter => "analytics.ageQuarter",
            AgeBucketKind::Year => "analytics.ageYear",
            AgeBucketKind::Stale => "analytics.ageStale",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgeBucket {
    pub kind: AgeBucketKind,
    pub total_size: u64,
    pub file_count: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TreeAnalytics {
    pub top_files: Vec<TopFileEntry>,
    pub file_types: Vec<FileTypeStat>,
    pub age_buckets: Vec<AgeBucket>,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub sha256_short: String,
    pub file_size: u64,
    pub paths: Vec<PathBuf>,
}

impl DuplicateGroup {
    pub fn wasted_bytes(&self) -> u64 {
        self.file_size
            .saturating_mul(self.paths.len().saturating_sub(1) as u64)
    }
}

#[derive(Debug, Clone, Default)]
pub struct DuplicateReport {
    pub groups: Vec<DuplicateGroup>,
    pub total_wasted: u64,
}

pub fn compute_analytics(
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    use_allocated: bool,
) -> TreeAnalytics {
    let mut files: Vec<TopFileEntry> = Vec::new();
    let mut ext_map: HashMap<String, (u64, u64, u64)> = HashMap::new();
    let mut total_size = 0u64;

    let now = Utc::now().timestamp();
    let mut age_totals = [(0u64, 0u64); 5];

    for (idx, node) in tree.nodes.iter().enumerate() {
        if node.is_dir {
            continue;
        }
        if let Some(m) = metrics.get(idx) {
            if !m.visible {
                continue;
            }
        }
        let val = if use_allocated {
            node.allocated
        } else {
            node.size
        };
        total_size = total_size.saturating_add(val);

        let key = if node.extension.is_empty() {
            String::new()
        } else {
            format!(".{}", node.extension)
        };
        let entry = ext_map.entry(key).or_insert((0, 0, 0));
        entry.0 = entry.0.saturating_add(val);
        entry.1 = entry.1.saturating_add(node.allocated);
        entry.2 = entry.2.saturating_add(1);

        let age_days = ((now - node.modified).max(0)) / 86_400;
        let bucket_idx = if age_days < 7 {
            0
        } else if age_days < 30 {
            1
        } else if age_days < 180 {
            2
        } else if age_days < 365 {
            3
        } else {
            4
        };
        age_totals[bucket_idx].0 = age_totals[bucket_idx].0.saturating_add(val);
        age_totals[bucket_idx].1 = age_totals[bucket_idx].1.saturating_add(1);

        files.push(TopFileEntry {
            node_id: idx,
            name: node.name.clone(),
            path: node.path.clone(),
            size: node.size,
            allocated: node.allocated,
            modified: node.modified,
            extension: node.extension.clone(),
        });
    }

    if use_allocated {
        files.sort_by(|a, b| b.allocated.cmp(&a.allocated).then_with(|| b.size.cmp(&a.size)));
    } else {
        files.sort_by(|a, b| b.size.cmp(&a.size));
    }
    files.truncate(TOP_FILES_LIMIT);

    let mut file_types: Vec<FileTypeStat> = ext_map
        .into_iter()
        .map(|(extension, (sz, alloc, count))| FileTypeStat {
            extension,
            total_size: sz,
            allocated: alloc,
            file_count: count,
            share_pct: if total_size > 0 {
                (sz as f64 / total_size as f64) * 100.0
            } else {
                0.0
            },
        })
        .collect();
    file_types.sort_by(|a, b| b.total_size.cmp(&a.total_size));

    let kinds = [
        AgeBucketKind::Week,
        AgeBucketKind::Month,
        AgeBucketKind::Quarter,
        AgeBucketKind::Year,
        AgeBucketKind::Stale,
    ];
    let age_buckets = kinds
        .iter()
        .enumerate()
        .map(|(i, &kind)| AgeBucket {
            kind,
            total_size: age_totals[i].0,
            file_count: age_totals[i].1,
            share_pct: if total_size > 0 {
                (age_totals[i].0 as f64 / total_size as f64) * 100.0
            } else {
                0.0
            },
        })
        .collect();

    TreeAnalytics {
        top_files: files,
        file_types,
        age_buckets,
    }
}

pub fn start_duplicate_scan(tree: &ScanTree, metrics: &[NodeMetrics]) -> Receiver<DuplicateReport> {
    let mut candidates: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        if node.is_dir || node.size == 0 {
            continue;
        }
        if let Some(m) = metrics.get(idx) {
            if !m.visible {
                continue;
            }
        }
        candidates
            .entry(node.size)
            .or_default()
            .push(node.path.clone());
    }
    candidates.retain(|_, v| v.len() > 1);

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut groups = Vec::new();
        for (size, paths) in candidates {
            // Stage 1: 64KB head hash
            let mut head_buckets: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
            for p in paths {
                if let Ok(h) = hash_file(&p, Some(HEAD_HASH_BYTES)) {
                    head_buckets.entry(h).or_default().push(p);
                }
            }
            for (head_hash, h_paths) in head_buckets {
                if h_paths.len() < 2 {
                    continue;
                }
                if size <= HEAD_HASH_BYTES as u64 {
                    groups.push(DuplicateGroup {
                        sha256_short: hex_prefix(&head_hash),
                        file_size: size,
                        paths: h_paths,
                    });
                } else {
                    // Stage 2: full SHA-256 verification
                    let mut full_buckets: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
                    for p in h_paths {
                        if let Ok(fh) = hash_file(&p, None) {
                            full_buckets.entry(fh).or_default().push(p);
                        }
                    }
                    for (fh, f_paths) in full_buckets {
                        if f_paths.len() >= 2 {
                            groups.push(DuplicateGroup {
                                sha256_short: hex_prefix(&fh),
                                file_size: size,
                                paths: f_paths,
                            });
                        }
                    }
                }
            }
        }

        groups.sort_by(|a, b| b.wasted_bytes().cmp(&a.wasted_bytes()));
        let total_wasted = groups.iter().map(|g| g.wasted_bytes()).sum();
        let _ = tx.send(DuplicateReport {
            groups,
            total_wasted,
        });
    });

    rx
}

fn hash_file(path: &Path, max_bytes: Option<usize>) -> std::io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16_384];
    let mut remaining = max_bytes.unwrap_or(usize::MAX);
    while remaining > 0 {
        let to_read = buf.len().min(remaining);
        let n = f.read(&mut buf[..to_read])?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        if max_bytes.is_some() {
            remaining = remaining.saturating_sub(n);
        }
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    Ok(out)
}

fn hex_prefix(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(12);
    for b in &bytes[..6] {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
