use crate::model::{format_count, format_size, format_timestamp, NodeMetrics, ScanTree, SizeUnit};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Neutralizes spreadsheet formula injection (CWE-1236) and RFC-4180 escapes CSV cells.
pub fn escape_csv_cell(raw: &str) -> String {
    let trimmed = raw.trim_start();
    let safe = if trimmed.starts_with('=')
        || trimmed.starts_with('+')
        || trimmed.starts_with('-')
        || trimmed.starts_with('@')
    {
        format!("'{raw}")
    } else {
        raw.to_owned()
    };
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// Strictly escapes HTML entities to prevent XSS from untrusted filenames (CWE-79).
pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn export_csv(path: &Path, tree: &ScanTree, metrics: &[NodeMetrics]) -> Result<(), String> {
    let mut out = String::from(
        "Type,Level,Name,SizeBytes,AllocatedBytes,Files,Folders,Modified,Attributes,FullPath\n",
    );
    for (idx, node) in tree.nodes.iter().enumerate() {
        let m = match metrics.get(idx) {
            Some(m) if m.visible => m,
            _ => continue,
        };
        let kind = if node.is_dir { "DIR" } else { "FILE" };
        let line = format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            kind,
            node.depth,
            escape_csv_cell(&node.name),
            m.size,
            m.allocated,
            m.file_count,
            m.folder_count,
            escape_csv_cell(&format_timestamp(node.modified, true)),
            escape_csv_cell(&node.attr_string),
            escape_csv_cell(&node.path.to_string_lossy()),
        );
        out.push_str(&line);
    }
    fs::write(path, out).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct JsonExportRow {
    is_dir: bool,
    depth: u32,
    name: String,
    full_path: String,
    size_bytes: u64,
    allocated_bytes: u64,
    files: u64,
    folders: u64,
    modified_epoch: i64,
    attributes: String,
}

pub fn export_json(path: &Path, tree: &ScanTree, metrics: &[NodeMetrics]) -> Result<(), String> {
    let rows: Vec<JsonExportRow> = tree
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, node)| {
            let m = metrics.get(idx)?;
            if !m.visible {
                return None;
            }
            Some(JsonExportRow {
                is_dir: node.is_dir,
                depth: node.depth,
                name: node.name.clone(),
                full_path: node.path.to_string_lossy().into_owned(),
                size_bytes: m.size,
                allocated_bytes: m.allocated,
                files: m.file_count,
                folders: m.folder_count,
                modified_epoch: node.modified,
                attributes: node.attr_string.clone(),
            })
        })
        .collect();
    let payload = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
    fs::write(path, payload).map_err(|e| e.to_string())
}

pub fn export_markdown(
    path: &Path,
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    unit: SizeUnit,
    decimals: usize,
) -> Result<(), String> {
    let total = tree
        .root_id
        .and_then(|id| metrics.get(id))
        .map(|m| m.size)
        .unwrap_or(0);
    let safe_root = tree
        .root_path
        .to_string_lossy()
        .replace('`', "\\`")
        .replace(['\r', '\n'], " ");
    let mut out = format!(
        "# CrimsonTree Disk Report\n\n- **Root:** `{}`\n- **Total Size:** {}\n- **Files:** {}\n- **Folders:** {}\n\n| Folder | Size | Allocated | % | Files | Modified |\n|---|---:|---:|---:|---:|---|\n",
        safe_root,
        format_size(total, unit, decimals),
        format_count(tree.total_files()),
        format_count(tree.total_folders()),
    );

    let mut dirs: Vec<(usize, u64)> = tree
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.is_dir && n.depth <= 2 && metrics.get(*i).is_some_and(|m| m.visible))
        .map(|(i, _)| (i, metrics[i].size))
        .collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1));

    for (idx, _) in dirs.into_iter().take(200) {
        let n = &tree.nodes[idx];
        let m = &metrics[idx];
        let pct = if total > 0 {
            (m.size as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let safe_name = n.name.replace('|', "\\|");
        out.push_str(&format!(
            "| {} | {} | {} | {:.1}% | {} | {} |\n",
            safe_name,
            format_size(m.size, unit, decimals),
            format_size(m.allocated, unit, decimals),
            pct,
            format_count(m.file_count),
            format_timestamp(n.modified, false),
        ));
    }
    fs::write(path, out).map_err(|e| e.to_string())
}

pub fn export_html(
    path: &Path,
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    unit: SizeUnit,
    decimals: usize,
) -> Result<(), String> {
    let total = tree
        .root_id
        .and_then(|id| metrics.get(id))
        .map(|m| m.size)
        .unwrap_or(0);
    let mut rows_html = String::new();

    let mut dirs: Vec<(usize, u64)> = tree
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.is_dir && n.depth <= 3 && metrics.get(*i).is_some_and(|m| m.visible))
        .map(|(i, _)| (i, metrics[i].size))
        .collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1));

    for (idx, _) in dirs.into_iter().take(300) {
        let n = &tree.nodes[idx];
        let m = &metrics[idx];
        let pct = if total > 0 {
            (m.size as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        rows_html.push_str(&format!(
            "<tr><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\"><div class=\"bar\"><span style=\"width:{:.1}%\"></span><em>{:.1}%</em></div></td><td class=\"num\">{}</td><td>{}</td></tr>\n",
            escape_html(&n.path.to_string_lossy()),
            escape_html(&format_size(m.size, unit, decimals)),
            escape_html(&format_size(m.allocated, unit, decimals)),
            pct.clamp(0.0, 100.0),
            pct,
            format_count(m.file_count),
            escape_html(&format_timestamp(n.modified, false)),
        ));
    }

    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">
<title>CrimsonTree Report — {root}</title>
<style>
body {{ background:#0A0708; color:#F4ECEE; font-family:-apple-system,Segoe UI,sans-serif; margin:32px; }}
h1 {{ color:#EF2D47; margin:0 0 6px; letter-spacing:-0.02em; }}
.meta {{ color:#A88B91; margin-bottom:24px; font-size:14px; }}
table {{ width:100%; border-collapse:collapse; background:#120C0E; border:1px solid #2E1A20; }}
th,td {{ padding:8px 12px; border-bottom:1px solid #231418; text-align:left; font-size:13px; }}
th {{ background:#1A1114; color:#D8BFC4; font-weight:600; }}
.num {{ text-align:right; font-variant-numeric:tabular-nums; white-space:nowrap; }}
.bar {{ position:relative; background:#1F1216; height:18px; border-radius:3px; min-width:90px; overflow:hidden; }}
.bar span {{ position:absolute; left:0; top:0; bottom:0; background:linear-gradient(90deg,#7A1020,#C81E35); }}
.bar em {{ position:relative; font-style:normal; font-size:11px; padding-right:6px; line-height:18px; }}
@media print {{ body {{ background:#fff; color:#111; }} table {{ border-color:#ccc; background:#fff; }} th {{ background:#f5e8ea; color:#6b0f1c; }} }}
</style>
</head>
<body>
<h1>CrimsonTree Disk Report</h1>
<div class="meta">{root} &middot; Total: {total} &middot; {files} files &middot; {folders} folders</div>
<table>
<thead><tr><th>Path</th><th class="num">Size</th><th class="num">Allocated</th><th class="num">% of Total</th><th class="num">Files</th><th>Modified</th></tr></thead>
<tbody>
{rows}
</tbody>
</table>
</body>
</html>"#,
        root = escape_html(&tree.root_path.to_string_lossy()),
        total = escape_html(&format_size(total, unit, decimals)),
        files = format_count(tree.total_files()),
        folders = format_count(tree.total_folders()),
        rows = rows_html,
    );
    fs::write(path, html).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_neutralizes_formula_injection() {
        assert_eq!(escape_csv_cell("=CMD|' /C calc'!A0"), "'=CMD|' /C calc'!A0");
        assert_eq!(escape_csv_cell("+1+1"), "'+1+1");
        assert_eq!(escape_csv_cell("hello,world"), "\"hello,world\"");
    }

    #[test]
    fn html_escapes_script_injection() {
        assert_eq!(
            escape_html("<script>alert('x')</script>"),
            "&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"
        );
    }
}
