use crate::i18n::I18n;
use crate::model::{
    format_count, format_percent, format_size, DisplayMode, NodeId, NodeMetrics, ScanTree, SizeUnit,
};
use crate::theme::{
    category_color, folder_tile_color, font_body, font_bold, font_display, font_mono,
    truncate_ellipsis, BG_ELEVATED, BG_PANEL, BG_SELECTED, BG_VOID, BORDER_ACCENT, BORDER_SUBTLE,
    SCARLET_BRIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use egui::{Align, Align2, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreemapDock {
    Right,
    Bottom,
}

#[derive(Debug, Clone)]
pub struct TreemapOptions {
    pub visible: bool,
    pub dock: TreemapDock,
    pub detail_level: u32, // 1..=6
    pub show_single_files: bool,
    pub cushion_3d: bool,
    pub show_hierarchy: bool,
    pub show_legend: bool,
    pub show_labels: bool,
    pub show_free_space: bool,
}

impl Default for TreemapOptions {
    fn default() -> Self {
        Self {
            visible: true,
            dock: TreemapDock::Right,
            detail_level: 3,
            show_single_files: true,
            cushion_3d: false,
            show_hierarchy: false,
            show_legend: true,
            show_labels: true,
            show_free_space: false,
        }
    }
}

pub struct TreemapAction {
    pub select_node: Option<NodeId>,
    pub zoom_node: Option<NodeId>,
    pub zoom_out: bool,
}

#[derive(Clone)]
struct TileItem {
    node_id: Option<NodeId>, // None = Free Space tile
    label: String,
    weight: f64,
    size_bytes: u64,
    is_dir: bool,
    color: Color32,
}

struct RenderedTile {
    node_id: Option<NodeId>,
    rect: Rect,
    label: String,
    size_bytes: u64,
    pct_of_view: f64,
    is_dir: bool,
    color: Color32,
}

#[allow(clippy::too_many_arguments)]
pub fn render_treemap(
    ui: &mut Ui,
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    focus_node: NodeId,
    selected_node: Option<NodeId>,
    opts: &mut TreemapOptions,
    display_mode: DisplayMode,
    unit: SizeUnit,
    decimals: usize,
    advanced_mode: bool,
    i18n: &I18n,
) -> TreemapAction {
    let mut action = TreemapAction {
        select_node: None,
        zoom_node: None,
        zoom_out: false,
    };

    // Clean Header (minimal in Simple Mode, full controls in Advanced Mode)
    ui.horizontal(|ui| {
        let focus_name = tree
            .nodes
            .get(focus_node)
            .map(|n| n.name.as_str())
            .unwrap_or("");
        ui.label(
            egui::RichText::new(i18n.t("treemap.title").to_uppercase())
                .font(font_display(13.5))
                .color(TEXT_PRIMARY),
        );
        if !focus_name.is_empty() {
            ui.label(
                egui::RichText::new(format!("/ {}", truncate_ellipsis(focus_name, 22)))
                    .font(font_mono(11.5))
                    .color(TEXT_MUTED),
            );
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Subtle dock toggle
            let next_dock = match opts.dock {
                TreemapDock::Right => TreemapDock::Bottom,
                TreemapDock::Bottom => TreemapDock::Right,
            };
            let dock_label = match opts.dock {
                TreemapDock::Right => i18n.t("treemap.dockBottom"),
                TreemapDock::Bottom => i18n.t("treemap.dockRight"),
            };
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(dock_label).size(11.5).color(TEXT_SECONDARY))
                        .fill(Color32::TRANSPARENT)
                        .rounding(Rounding::same(6.0)),
                )
                .clicked()
            {
                opts.dock = next_dock;
            }

            if tree.root_id.is_some_and(|r| r != focus_node) {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(i18n.t("treemap.zoomOut"))
                                .size(11.5)
                                .color(SCARLET_BRIGHT),
                        )
                        .fill(BG_SELECTED)
                        .stroke(Stroke::new(1.0_f32, BORDER_ACCENT))
                        .rounding(Rounding::same(6.0)),
                    )
                    .clicked()
                {
                    action.zoom_out = true;
                }
            }
        });
    });

    if advanced_mode {
        ui.add_space(4.0);
        egui::Frame::none()
            .fill(BG_ELEVATED)
            .inner_margin(egui::Margin::symmetric(8.0, 5.0))
            .rounding(Rounding::same(8.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(i18n.t("treemap.lod"))
                            .small()
                            .color(TEXT_MUTED),
                    );
                    for lvl in 1..=6u32 {
                        let sel = opts.detail_level == lvl;
                        let btn = egui::Button::new(
                            egui::RichText::new(lvl.to_string())
                                .size(11.5)
                                .color(if sel { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if sel { BG_SELECTED } else { Color32::TRANSPARENT })
                        .stroke(if sel {
                            Stroke::new(1.0_f32, BORDER_ACCENT)
                        } else {
                            Stroke::NONE
                        })
                        .rounding(Rounding::same(5.0));
                        if ui.add(btn).clicked() {
                            opts.detail_level = lvl;
                        }
                    }

                    ui.separator();
                    pill_toggle(ui, &mut opts.cushion_3d, &i18n.t("treemap.cushion3d"));
                    pill_toggle(ui, &mut opts.show_hierarchy, &i18n.t("treemap.hierarchy"));
                    pill_toggle(ui, &mut opts.show_single_files, &i18n.t("treemap.singleFiles"));
                    pill_toggle(ui, &mut opts.show_labels, &i18n.t("treemap.labels"));
                    pill_toggle(ui, &mut opts.show_legend, &i18n.t("treemap.legend"));
                    if tree.drive_free > 0 {
                        pill_toggle(ui, &mut opts.show_free_space, &i18n.t("treemap.freeSpace"));
                    }
                });
            });
    }

    ui.add_space(6.0);

    let legend_h = if opts.show_legend { 26.0 } else { 0.0 };
    let avail = ui.available_size();
    let canvas_size = Vec2::new(avail.x.max(120.0), (avail.y - legend_h - 4.0).max(120.0));
    let (response, painter) = ui.allocate_painter(canvas_size, Sense::click());
    let canvas_rect = response.rect;

    painter.rect_filled(canvas_rect, Rounding::same(4.0), BG_PANEL);
    painter.rect_stroke(
        canvas_rect,
        Rounding::same(4.0),
        Stroke::new(1.0_f32, BORDER_SUBTLE),
    );

    let Some(root_node) = tree.nodes.get(focus_node) else {
        painter.text(
            canvas_rect.center(),
            Align2::CENTER_CENTER,
            i18n.t("treemap.empty"),
            font_body(13.0),
            TEXT_MUTED,
        );
        return action;
    };

    let focus_metric = metrics.get(focus_node).cloned().unwrap_or_default();
    let view_total = metric_weight(&focus_metric, display_mode)
        + if opts.show_free_space && tree.drive_free > 0 && tree.root_id == Some(focus_node) {
            tree.drive_free as f64
        } else {
            0.0
        };

    if view_total <= 0.0 {
        painter.text(
            canvas_rect.center(),
            Align2::CENTER_CENTER,
            i18n.t("treemap.empty"),
            font_body(13.0),
            TEXT_MUTED,
        );
        return action;
    }

    let mut tiles: Vec<RenderedTile> = Vec::new();
    let inner = canvas_rect.shrink(6.0);

    let mut root_items = build_children_items(
        tree,
        metrics,
        root_node.id,
        0,
        display_mode,
        opts.show_single_files,
    );

    if opts.show_free_space && tree.drive_free > 0 && tree.root_id == Some(focus_node) {
        let free_label = i18n.tf(
            "treemap.freeSpaceTile",
            &[("size", &format_size(tree.drive_free, unit, decimals))],
        );
        root_items.push(TileItem {
            node_id: None,
            label: free_label,
            weight: tree.drive_free as f64,
            size_bytes: tree.drive_free,
            is_dir: false,
            color: Color32::from_rgb(32, 26, 29),
        });
    }

    layout_recursive(
        tree,
        metrics,
        &root_items,
        inner,
        0,
        opts,
        display_mode,
        view_total,
        &mut tiles,
    );

    let hover_pos = response.hover_pos();
    let mut hovered_tile: Option<usize> = None;

    for (idx, tile) in tiles.iter().enumerate() {
        let is_selected = tile.node_id.is_some() && tile.node_id == selected_node;
        let is_hovered = hover_pos.is_some_and(|p| tile.rect.contains(p));
        if is_hovered {
            hovered_tile = Some(idx);
        }

        // Crisp 1.5px obsidian gap between tiles for modern breathing room
        let gap = if tile.rect.width() > 8.0 && tile.rect.height() > 8.0 {
            1.5
        } else {
            0.5
        };
        let draw_rect = tile.rect.shrink(gap);
        if draw_rect.width() < 1.5 || draw_rect.height() < 1.5 {
            continue;
        }
        let rounding = if draw_rect.width() > 14.0 && draw_rect.height() > 14.0 {
            Rounding::same(2.5)
        } else {
            Rounding::same(1.0)
        };

        painter.rect_filled(draw_rect, rounding, tile.color);

        if opts.cushion_3d && draw_rect.width() > 8.0 && draw_rect.height() > 8.0 {
            let hi = Color32::from_rgba_unmultiplied(255, 228, 232, 46);
            let lo = Color32::from_rgba_unmultiplied(8, 2, 4, 108);
            painter.line_segment(
                [
                    draw_rect.left_top() + Vec2::new(3.0, 1.0),
                    draw_rect.right_top() + Vec2::new(-3.0, 1.0),
                ],
                Stroke::new(1.2_f32, hi),
            );
            painter.line_segment(
                [
                    draw_rect.left_bottom() + Vec2::new(3.0, -1.0),
                    draw_rect.right_bottom() + Vec2::new(-3.0, -1.0),
                ],
                Stroke::new(1.4_f32, lo),
            );
        } else if draw_rect.width() > 14.0 && draw_rect.height() > 14.0 {
            // Modern subtle luminous top sheen
            painter.line_segment(
                [
                    draw_rect.left_top() + Vec2::new(4.0, 1.0),
                    draw_rect.right_top() + Vec2::new(-4.0, 1.0),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 235, 240, 34)),
            );
        }

        if tile.is_dir && opts.show_hierarchy && draw_rect.height() > 22.0 {
            let hdr = Rect::from_min_size(draw_rect.min, Vec2::new(draw_rect.width(), 17.0));
            painter.rect_filled(
                hdr,
                Rounding {
                    nw: 5.0,
                    ne: 5.0,
                    sw: 0.0,
                    se: 0.0,
                },
                Color32::from_rgba_unmultiplied(11, 7, 9, 138),
            );
        }

        if is_selected {
            painter.rect_stroke(draw_rect, rounding, Stroke::new(2.0_f32, SCARLET_BRIGHT));
        } else {
            painter.rect_stroke(
                draw_rect,
                rounding,
                Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(255, 220, 228, 16)),
            );
        }

        // Clean, strictly-fitted label with proper ellipsis (never clipped mid-character)
        if opts.show_labels && draw_rect.width() > 54.0 && draw_rect.height() > 22.0 {
            let max_chars = ((draw_rect.width() - 12.0) / 6.6).floor() as usize;
            if max_chars >= 3 {
                let clip = painter.with_clip_rect(draw_rect.shrink(4.0));
                let title = truncate_ellipsis(&tile.label, max_chars);
                let text_pos = if tile.is_dir && opts.show_hierarchy {
                    Pos2::new(draw_rect.left() + 6.0, draw_rect.top() + 2.0)
                } else {
                    Pos2::new(draw_rect.left() + 7.0, draw_rect.top() + 6.0)
                };
                clip.text(
                    text_pos,
                    Align2::LEFT_TOP,
                    title,
                    font_bold(11.5),
                    TEXT_PRIMARY,
                );
                if draw_rect.height() > 40.0
                    && draw_rect.width() > 64.0
                    && (!tile.is_dir || !opts.show_hierarchy)
                {
                    let sz = format_size(tile.size_bytes, unit, decimals);
                    let max_sz_ch = ((draw_rect.width() - 12.0) / 6.0).floor() as usize;
                    clip.text(
                        Pos2::new(draw_rect.left() + 7.0, draw_rect.top() + 22.0),
                        Align2::LEFT_TOP,
                        truncate_ellipsis(&sz, max_sz_ch.max(4)),
                        font_mono(10.5),
                        Color32::from_rgba_unmultiplied(245, 232, 236, 195),
                    );
                }
            }
        }
    }

    // Hover highlight & crisp floating tooltip
    if let Some(h_idx) = hovered_tile {
        let tile = &tiles[h_idx];
        let draw_rect = tile.rect.shrink(1.5);
        painter.rect_stroke(
            draw_rect,
            Rounding::same(2.5),
            Stroke::new(1.8_f32, TEXT_PRIMARY),
        );

        if response.double_clicked() {
            if let Some(nid) = tile.node_id {
                if tree.nodes[nid].is_dir {
                    action.zoom_node = Some(nid);
                } else {
                    action.select_node = Some(nid);
                }
            }
        } else if response.clicked() {
            if let Some(nid) = tile.node_id {
                action.select_node = Some(nid);
            }
        }

        let tip_title = tile.label.clone();
        let tip_size = format_size(tile.size_bytes, unit, decimals);
        let tip_pct = format_percent(tile.pct_of_view);
        let tip_extra = tile.node_id.map(|nid| {
            let n = &tree.nodes[nid];
            let m = &metrics[nid];
            (
                n.path.to_string_lossy().into_owned(),
                format_size(m.allocated, unit, decimals),
                format_count(m.file_count),
            )
        });

        response.on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(340.0);
            ui.label(
                egui::RichText::new(&tip_title)
                    .font(font_bold(13.0))
                    .color(TEXT_PRIMARY),
            );
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&tip_size)
                        .font(font_mono(12.0))
                        .color(SCARLET_BRIGHT),
                );
                ui.label(
                    egui::RichText::new(format!("({tip_pct})"))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
            if let Some((path, alloc, files)) = tip_extra {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}  ·  {}: {}",
                        i18n.t("columns.allocated"),
                        alloc,
                        i18n.t("columns.files"),
                        files
                    ))
                    .small()
                    .color(TEXT_SECONDARY),
                );
                ui.label(egui::RichText::new(path).small().color(TEXT_MUTED));
            }
        });
    }

    // Minimal Legend Strip (compact spacing so all items fit cleanly on a single row)
    if opts.show_legend {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
            let entries = [
                ("treemap.catBinaries", category_color("exe", 0)),
                ("treemap.catMedia", category_color("mp4", 0)),
                ("treemap.catImages", category_color("png", 0)),
                ("treemap.catArchives", category_color("zip", 0)),
                ("treemap.catCode", category_color("rs", 0)),
                ("treemap.catDocs", category_color("pdf", 0)),
                ("treemap.catOther", category_color("other", 0)),
            ];
            for (key, color) in entries {
                let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.2, color);
                ui.label(egui::RichText::new(i18n.t(key)).size(10.5).color(TEXT_MUTED));
                ui.add_space(2.0);
            }
        });
    }

    action
}

fn pill_toggle(ui: &mut Ui, val: &mut bool, label: &str) {
    let on = *val;
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(11.5)
            .color(if on { TEXT_PRIMARY } else { TEXT_SECONDARY }),
    )
    .fill(if on { BG_SELECTED } else { BG_VOID })
    .stroke(Stroke::new(
        1.0_f32,
        if on { BORDER_ACCENT } else { BORDER_SUBTLE },
    ))
    .rounding(Rounding::same(6.0));
    if ui.add(btn).clicked() {
        *val = !*val;
    }
}

fn metric_weight(m: &NodeMetrics, mode: DisplayMode) -> f64 {
    match mode {
        DisplayMode::Size | DisplayMode::Percent => m.size as f64,
        DisplayMode::Allocated => m.allocated as f64,
        DisplayMode::FileCount => m.file_count.max(1) as f64,
    }
}

fn build_children_items(
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    dir_id: NodeId,
    depth: u32,
    mode: DisplayMode,
    include_files: bool,
) -> Vec<TileItem> {
    let node = &tree.nodes[dir_id];
    let mut items = Vec::new();

    for (idx, &cid) in node.subdirs.iter().enumerate() {
        let m = &metrics[cid];
        if !m.visible {
            continue;
        }
        let w = metric_weight(m, mode);
        if w <= 0.0 {
            continue;
        }
        items.push(TileItem {
            node_id: Some(cid),
            label: tree.nodes[cid].name.clone(),
            weight: w,
            size_bytes: if mode == DisplayMode::Allocated {
                m.allocated
            } else {
                m.size
            },
            is_dir: true,
            color: folder_tile_color(depth, idx),
        });
    }

    if include_files {
        for &fid in &node.direct_files {
            let m = &metrics[fid];
            if !m.visible {
                continue;
            }
            let w = metric_weight(m, mode);
            if w <= 0.0 {
                continue;
            }
            let f = &tree.nodes[fid];
            items.push(TileItem {
                node_id: Some(fid),
                label: f.name.clone(),
                weight: w,
                size_bytes: if mode == DisplayMode::Allocated {
                    m.allocated
                } else {
                    m.size
                },
                is_dir: false,
                color: category_color(&f.extension, depth),
            });
        }
    }

    items.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    items
}

#[allow(clippy::too_many_arguments)]
fn layout_recursive(
    tree: &ScanTree,
    metrics: &[NodeMetrics],
    items: &[TileItem],
    bounds: Rect,
    depth: u32,
    opts: &TreemapOptions,
    mode: DisplayMode,
    view_total: f64,
    out: &mut Vec<RenderedTile>,
) {
    if items.is_empty() || bounds.width() < 5.0 || bounds.height() < 5.0 {
        return;
    }
    let min_area = match opts.detail_level {
        1 => 1400.0,
        2 => 700.0,
        3 => 360.0,
        4 => 180.0,
        5 => 95.0,
        _ => 48.0,
    };

    let rects = squarify(items, bounds);
    for (item, rect) in items.iter().zip(rects.into_iter()) {
        if rect.width() < 3.0 || rect.height() < 3.0 {
            continue;
        }
        let area = rect.width() * rect.height();
        let pct = if view_total > 0.0 {
            (item.weight / view_total) * 100.0
        } else {
            0.0
        };

        let dominant_passthrough = pct > 65.0 && depth < opts.detail_level + 3;
        let can_recurse = item.is_dir
            && (depth + 1 < opts.detail_level || dominant_passthrough)
            && area > min_area * 1.8
            && rect.width() > 30.0
            && rect.height() > 28.0;

        if opts.show_hierarchy || !can_recurse {
            out.push(RenderedTile {
                node_id: item.node_id,
                rect,
                label: item.label.clone(),
                size_bytes: item.size_bytes,
                pct_of_view: pct,
                is_dir: item.is_dir,
                color: item.color,
            });
        }

        if can_recurse {
            if let Some(nid) = item.node_id {
                let child_items =
                    build_children_items(tree, metrics, nid, depth + 1, mode, opts.show_single_files);
                if !child_items.is_empty() {
                    let inset = if opts.show_hierarchy {
                        Rect::from_min_max(
                            Pos2::new(rect.left() + 3.0, rect.top() + 19.0),
                            Pos2::new(rect.right() - 3.0, rect.bottom() - 3.0),
                        )
                    } else {
                        rect.shrink(1.0)
                    };
                    if inset.width() > 8.0 && inset.height() > 8.0 {
                        layout_recursive(
                            tree,
                            metrics,
                            &child_items,
                            inset,
                            depth + 1,
                            opts,
                            mode,
                            view_total,
                            out,
                        );
                    }
                }
            }
        }
    }
}

/// Bruls-Huizing-van Wijk Squarified Treemap layout.
fn squarify(items: &[TileItem], bounds: Rect) -> Vec<Rect> {
    let mut results = vec![Rect::NOTHING; items.len()];
    let total_weight: f64 = items.iter().map(|i| i.weight).sum();
    if total_weight <= 0.0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return results;
    }

    let total_area = (bounds.width() as f64) * (bounds.height() as f64);
    let areas: Vec<f64> = items
        .iter()
        .map(|i| (i.weight / total_weight) * total_area)
        .collect();

    let mut rem_rect = bounds;
    let mut idx = 0usize;

    while idx < areas.len() && rem_rect.width() > 0.5 && rem_rect.height() > 0.5 {
        let short_side = (rem_rect.width().min(rem_rect.height()) as f64).max(1.0);
        let mut row_end = idx + 1;
        let mut row_sum = areas[idx];
        let mut best_worst = worst_aspect(row_sum, areas[idx], areas[idx], short_side);
        let mut row_min = areas[idx];
        let mut row_max = areas[idx];

        while row_end < areas.len() {
            let next_a = areas[row_end];
            let cand_sum = row_sum + next_a;
            let cand_min = row_min.min(next_a);
            let cand_max = row_max.max(next_a);
            let cand_worst = worst_aspect(cand_sum, cand_min, cand_max, short_side);
            if cand_worst <= best_worst {
                row_sum = cand_sum;
                row_min = cand_min;
                row_max = cand_max;
                best_worst = cand_worst;
                row_end += 1;
            } else {
                break;
            }
        }

        let horizontal_split = rem_rect.width() >= rem_rect.height();
        if horizontal_split {
            let strip_w = (row_sum / rem_rect.height() as f64).min(rem_rect.width() as f64) as f32;
            let mut y = rem_rect.top();
            for j in idx..row_end {
                let h = if row_sum > 0.0 {
                    ((areas[j] / row_sum) * rem_rect.height() as f64) as f32
                } else {
                    0.0
                };
                let bottom = if j + 1 == row_end {
                    rem_rect.bottom()
                } else {
                    (y + h).min(rem_rect.bottom())
                };
                results[j] = Rect::from_min_max(
                    Pos2::new(rem_rect.left(), y),
                    Pos2::new(rem_rect.left() + strip_w, bottom),
                );
                y = bottom;
            }
            rem_rect.min.x = (rem_rect.min.x + strip_w).min(rem_rect.max.x);
        } else {
            let strip_h = (row_sum / rem_rect.width() as f64).min(rem_rect.height() as f64) as f32;
            let mut x = rem_rect.left();
            for j in idx..row_end {
                let w = if row_sum > 0.0 {
                    ((areas[j] / row_sum) * rem_rect.width() as f64) as f32
                } else {
                    0.0
                };
                let right = if j + 1 == row_end {
                    rem_rect.right()
                } else {
                    (x + w).min(rem_rect.right())
                };
                results[j] = Rect::from_min_max(
                    Pos2::new(x, rem_rect.top()),
                    Pos2::new(right, rem_rect.top() + strip_h),
                );
                x = right;
            }
            rem_rect.min.y = (rem_rect.min.y + strip_h).min(rem_rect.max.y);
        }

        idx = row_end;
    }

    results
}

fn worst_aspect(sum: f64, min_a: f64, max_a: f64, side: f64) -> f64 {
    if sum <= 0.0 || min_a <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = sum * sum;
    let w2 = side * side;
    (w2 * max_a / s2).max(s2 / (w2 * min_a))
}
