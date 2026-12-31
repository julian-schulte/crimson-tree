use crate::analytics::{
    compute_analytics, start_duplicate_scan, DuplicateReport, TreeAnalytics,
};
use crate::export::{export_csv, export_html, export_json, export_markdown};
use crate::i18n::{I18n, LanguagePreference};
use crate::model::{
    format_count, format_percent, format_size, format_timestamp, validate_folder_name,
    validate_regex_pattern, ColumnId, DisplayMode, FilterOp, FilterRule, FilterTarget, NodeId,
    NodeMetrics, ScanTree, SizeUnit, SortColumn, SortState, LARGE_ELEMENT_PCT_THRESHOLD,
};
use crate::scanner::{
    is_running_as_admin, list_drives, start_scan, DriveInfo, ScanEvent, ScanHandle,
};
use crate::theme::{
    apply_blood_theme, category_color, font_body, font_bold, font_display, font_mono,
    paint_brand_mark, paint_chevron, paint_file_icon, paint_folder_icon, paint_glyph,
    paint_ink_stamp, paint_pill_bar, paint_subtle_row_bar, toggle_switch, truncate_ellipsis,
    NavGlyph, AMBER_WARN, BG_ELEVATED, BG_HOVER, BG_INPUT, BG_PANEL, BG_ROW_ALT, BG_SELECTED,
    BG_SIDEBAR, BG_VOID, BLOOD_DEEP, BLOOD_TINT, BORDER_ACCENT, BORDER_STRONG, BORDER_SUBTLE,
    CRIMSON_PRIMARY, ICE_COMPRESSED, ICE_PARTIAL, INK_ON_RED, SCARLET_BRIGHT, TEXT_BODY,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::treemap::{render_treemap, TreemapDock, TreemapOptions};
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Explorer,
    TopFiles,
    FileTypes,
    Duplicates,
    Age,
}

#[derive(Debug, Clone)]
struct AppOptions {
    show_size_bars: bool,
    highlight_compressed: bool,
    bold_large_elements: bool,
    show_time_in_dates: bool,
    show_files_in_tree: bool,
    expand_files_groups: bool,
    preceding_value_in_name: bool,
    show_errors_after_scan: bool,
    single_thread_scan: bool,
    spacious_density: bool,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            show_size_bars: true,
            highlight_compressed: true,
            bold_large_elements: true,
            show_time_in_dates: false,
            show_files_in_tree: true,
            expand_files_groups: false,
            preceding_value_in_name: false,
            show_errors_after_scan: false,
            single_thread_scan: false,
            spacious_density: false,
        }
    }
}

#[derive(Debug, Clone)]
enum TreeRowKind {
    Dir(NodeId),
    FilesGroup {
        parent_dir: NodeId,
        file_ids: Vec<NodeId>,
        size: u64,
        allocated: u64,
        optical: u64,
        modified: i64,
    },
    File(NodeId),
}

#[derive(Debug, Clone)]
struct FlatTreeRow {
    kind: TreeRowKind,
    depth: u32,
    parent_value: u64,
}

pub struct CrimsonTreeApp {
    i18n: I18n,
    is_admin: bool,
    advanced_mode: bool,
    drives: Vec<DriveInfo>,
    recent_paths: Vec<PathBuf>,
    tree: ScanTree,
    metrics: Vec<NodeMetrics>,
    excluded_count: u64,
    analytics: TreeAnalytics,

    scan_handle: Option<ScanHandle>,
    scan_progress_files: u64,
    scan_progress_folders: u64,
    scan_progress_bytes: u64,
    scan_progress_path: String,

    dup_rx: Option<Receiver<DuplicateReport>>,
    dup_report: Option<DuplicateReport>,
    dup_scanning: bool,

    active_tab: ActiveTab,
    display_mode: DisplayMode,
    size_unit: SizeUnit,
    decimals: usize,
    visible_columns: Vec<ColumnId>,
    show_details: bool,
    sort: SortState,
    treemap_opts: TreemapOptions,
    options: AppOptions,

    expanded_dirs: HashSet<NodeId>,
    expanded_file_groups: HashSet<NodeId>,
    selected_node: Option<NodeId>,
    treemap_focus: Option<NodeId>,

    nav_history: Vec<NodeId>,
    nav_index: usize,

    search_query: String,
    search_focus_requested: bool,
    filter_drawer_open: bool,
    filter_rules: Vec<FilterRule>,
    hide_empty_folders: bool,
    filter_dirty: bool,

    // Admin elevation prompt state
    admin_prompt_open: bool,
    admin_banner_dismissed: bool,
    admin_prompt_suppressed: bool,

    // Modals
    settings_modal_open: bool,
    recycle_confirm: Option<(PathBuf, String, u64)>,
    new_folder_parent: Option<PathBuf>,
    new_folder_input: String,
    new_folder_error: Option<String>,
    errors_modal_open: bool,

    // Toast feedback
    toast: Option<(String, Instant)>,

    // Screenshot automation mode
    screenshot_path: Option<PathBuf>,
    frame_counter: u32,
    screenshot_requested: bool,
    theme_applied_spacious: Option<bool>,
}

impl CrimsonTreeApp {
    pub fn new(initial_path: PathBuf, screenshot_path: Option<PathBuf>) -> Self {
        let drives = list_drives();
        let is_admin = is_running_as_admin();
        let mut app = Self {
            i18n: I18n::new_auto(),
            is_admin,
            advanced_mode: false,
            drives,
            recent_paths: Vec::new(),
            tree: ScanTree::empty(initial_path.clone()),
            metrics: Vec::new(),
            excluded_count: 0,
            analytics: TreeAnalytics::default(),
            scan_handle: None,
            scan_progress_files: 0,
            scan_progress_folders: 0,
            scan_progress_bytes: 0,
            scan_progress_path: String::new(),
            dup_rx: None,
            dup_report: None,
            dup_scanning: false,
            active_tab: ActiveTab::Explorer,
            display_mode: DisplayMode::Allocated,
            size_unit: SizeUnit::Auto,
            decimals: 1,
            visible_columns: ColumnId::defaults(),
            show_details: true,
            sort: SortState::default(),
            treemap_opts: TreemapOptions::default(),
            options: AppOptions::default(),
            expanded_dirs: HashSet::new(),
            expanded_file_groups: HashSet::new(),
            selected_node: None,
            treemap_focus: None,
            nav_history: Vec::new(),
            nav_index: 0,
            search_query: String::new(),
            search_focus_requested: false,
            filter_drawer_open: false,
            filter_rules: Vec::new(),
            hide_empty_folders: false,
            filter_dirty: false,
            admin_prompt_open: false,
            admin_banner_dismissed: false,
            admin_prompt_suppressed: false,
            settings_modal_open: false,
            recycle_confirm: None,
            new_folder_parent: None,
            new_folder_input: String::new(),
            new_folder_error: None,
            errors_modal_open: false,
            toast: None,
            screenshot_path,
            frame_counter: 0,
            screenshot_requested: false,
            theme_applied_spacious: None,
        };
        app.begin_scan(initial_path);
        app
    }

    fn begin_scan(&mut self, path: PathBuf) {
        if let Some(h) = self.scan_handle.take() {
            h.stop();
        }
        if !self.recent_paths.contains(&path) {
            self.recent_paths.insert(0, path.clone());
            self.recent_paths.truncate(10);
        }
        self.scan_progress_files = 0;
        self.scan_progress_folders = 0;
        self.scan_progress_bytes = 0;
        self.scan_progress_path = path.to_string_lossy().into_owned();
        self.dup_report = None;
        self.dup_rx = None;
        self.dup_scanning = false;
        self.admin_banner_dismissed = false;
        self.admin_prompt_open = false;
        self.scan_handle = Some(start_scan(path, self.options.single_thread_scan));
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        if let Some(handle) = &self.scan_handle {
            let mut finished_tree = None;
            while let Ok(ev) = handle.rx.try_recv() {
                match ev {
                    ScanEvent::Progress {
                        files_scanned,
                        folders_scanned,
                        bytes_scanned,
                        current_path,
                    } => {
                        self.scan_progress_files = files_scanned;
                        self.scan_progress_folders = folders_scanned;
                        self.scan_progress_bytes = bytes_scanned;
                        self.scan_progress_path = current_path;
                    }
                    ScanEvent::Finished(tree) => {
                        finished_tree = Some(tree);
                    }
                }
            }
            if let Some(tree) = finished_tree {
                self.scan_handle = None;
                self.install_tree(tree);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }

        if let Some(rx) = &self.dup_rx {
            if let Ok(report) = rx.try_recv() {
                self.dup_report = Some(report);
                self.dup_rx = None;
                self.dup_scanning = false;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }

        if self.filter_dirty {
            self.recompute_filtered();
            self.filter_dirty = false;
        }

        // If user disables Advanced Mode while viewing an advanced-only tab, switch cleanly back
        if !self.advanced_mode
            && matches!(self.active_tab, ActiveTab::Duplicates | ActiveTab::Age)
        {
            self.active_tab = ActiveTab::Explorer;
        }
        if !self.advanced_mode {
            self.filter_drawer_open = false;
        }
    }

    fn install_tree(&mut self, tree: ScanTree) {
        let has_errors = !tree.errors.is_empty();
        let access_denied = tree.access_denied_count();
        self.tree = tree;
        self.expanded_dirs.clear();
        self.expanded_file_groups.clear();
        self.nav_history.clear();
        self.nav_index = 0;

        if let Some(root) = self.tree.root_id {
            self.expanded_dirs.insert(root);
            let mut cur = root;
            for _ in 0..3 {
                if let Some(&heaviest) = self.tree.nodes[cur].subdirs.first() {
                    self.expanded_dirs.insert(heaviest);
                    cur = heaviest;
                } else {
                    break;
                }
            }
            if let Some(&second) = self.tree.nodes[root].subdirs.get(1) {
                self.expanded_dirs.insert(second);
            }
            self.selected_node = Some(root);
            self.treemap_focus = Some(root);
            self.nav_history.push(root);
        } else {
            self.selected_node = None;
            self.treemap_focus = None;
        }

        self.recompute_filtered();

        if self.screenshot_path.is_none() {
            if access_denied > 0 && !self.is_admin && !self.admin_prompt_suppressed {
                self.admin_prompt_open = true;
            } else if has_errors && self.options.show_errors_after_scan {
                self.errors_modal_open = true;
            }
        }
    }

    fn recompute_filtered(&mut self) {
        let (metrics, excluded) = self
            .tree
            .compute_metrics(&self.filter_rules, self.hide_empty_folders);
        self.metrics = metrics;
        self.excluded_count = excluded;
        self.analytics = compute_analytics(
            &self.tree,
            &self.metrics,
            self.display_mode == DisplayMode::Allocated,
        );
    }

    fn select_node(&mut self, id: NodeId, push_history: bool) {
        self.selected_node = Some(id);
        if self.tree.nodes.get(id).is_some_and(|n| n.is_dir) {
            self.treemap_focus = Some(id);
        } else if let Some(parent) = self.tree.nodes.get(id).and_then(|n| n.parent) {
            self.treemap_focus = Some(parent);
        }
        if push_history {
            if self.nav_history.get(self.nav_index) != Some(&id) {
                if self.nav_index + 1 < self.nav_history.len() {
                    self.nav_history.truncate(self.nav_index + 1);
                }
                self.nav_history.push(id);
                self.nav_index = self.nav_history.len().saturating_sub(1);
            }
        }
    }

    fn expand_to_level(&mut self, max_level: Option<u32>) {
        self.expanded_dirs.clear();
        self.expanded_file_groups.clear();
        for node in &self.tree.nodes {
            if !node.is_dir {
                continue;
            }
            let open = match max_level {
                None => true,
                Some(0) => false,
                Some(lvl) => node.depth < lvl,
            };
            if open {
                self.expanded_dirs.insert(node.id);
                if self.options.expand_files_groups && !node.direct_files.is_empty() {
                    self.expanded_file_groups.insert(node.id);
                }
            }
        }
    }

    fn set_toast(&mut self, msg: String) {
        self.toast = Some((msg, Instant::now()));
    }

    fn trigger_admin_relaunch(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            if relaunch_as_admin(Some(&self.tree.root_path)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.set_toast(self.i18n.t("dialogs.adminNote"));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = ctx;
            self.set_toast(self.i18n.t("dialogs.adminNote"));
        }
    }

    fn handle_screenshot_lifecycle(&mut self, ctx: &egui::Context) {
        let Some(ref target_path) = self.screenshot_path.clone() else {
            return;
        };

        let captured = ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    return Some(image.clone());
                }
            }
            None
        });

        if let Some(img) = captured {
            if let Some(parent) = target_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let w = img.width() as u32;
            let h = img.height() as u32;
            let _ = image::save_buffer(target_path, img.as_raw(), w, h, image::ColorType::Rgba8);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.frame_counter += 1;
        ctx.request_repaint();

        let scan_settled = self.scan_handle.is_none();
        if !self.screenshot_requested
            && ((self.frame_counter >= 120 && scan_settled) || self.frame_counter >= 220)
        {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut focus_search = false;
        let mut do_refresh = false;
        let mut go_up = false;
        let mut toggle_adv = false;
        let mut do_esc = false;

        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::F) {
                focus_search = true;
            }
            if i.key_pressed(egui::Key::F5)
                || (i.modifiers.command && i.key_pressed(egui::Key::R))
            {
                do_refresh = true;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp) {
                go_up = true;
            }
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::A) {
                toggle_adv = true;
            }
            if i.key_pressed(egui::Key::Escape) {
                do_esc = true;
            }
        });

        if focus_search {
            self.search_focus_requested = true;
        }
        if do_refresh && self.scan_handle.is_none() {
            self.begin_scan(self.tree.root_path.clone());
        }
        if go_up {
            if let Some(parent) = self.tree.root_path.parent().map(|p| p.to_path_buf()) {
                self.begin_scan(parent);
            }
        }
        if toggle_adv {
            self.advanced_mode = !self.advanced_mode;
        }
        if do_esc {
            if self.settings_modal_open {
                self.settings_modal_open = false;
            } else if self.errors_modal_open {
                self.errors_modal_open = false;
            } else if self.admin_prompt_open {
                self.admin_prompt_open = false;
            } else if self.recycle_confirm.is_some() {
                self.recycle_confirm = None;
            } else if self.new_folder_parent.is_some() {
                self.new_folder_parent = None;
            } else if !self.search_query.is_empty() {
                self.search_query.clear();
            }
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("crimson_sidebar")
            .exact_width(236.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(16.0, 16.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                // blood-lang.org Editorial Lockup: Blood Drop + Condensed Wordmark + Red Ink Stamp
                ui.horizontal(|ui| {
                    let (mark_rect, _) =
                        ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::hover());
                    paint_brand_mark(ui.painter(), mark_rect);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(self.i18n.t("app.name").to_uppercase())
                                    .font(font_display(16.0))
                                    .color(TEXT_PRIMARY),
                            );
                            if self.is_admin {
                                let (sr, _) =
                                    ui.allocate_exact_size(Vec2::new(42.0, 16.0), Sense::hover());
                                paint_ink_stamp(ui.painter(), sr, &self.i18n.t("admin.badge"), 9.5);
                            }
                        });
                        ui.label(
                            RichText::new(self.i18n.t("app.tagline"))
                                .font(font_mono(10.5))
                                .color(TEXT_MUTED),
                        );
                    });
                });

                ui.add_space(16.0);

                // Primary Scan / Stop CTA (42px authoritative editorial Red Stamp button)
                let cta_w = ui.available_width();
                let (cta_rect, cta_resp) =
                    ui.allocate_exact_size(Vec2::new(cta_w, 42.0), Sense::click());
                if self.scan_handle.is_some() {
                    let bg = if cta_resp.hovered() { BG_HOVER } else { BLOOD_TINT };
                    ui.painter().rect_filled(cta_rect, Rounding::same(4.0), bg);
                    ui.painter().rect_stroke(
                        cta_rect,
                        Rounding::same(4.0),
                        Stroke::new(1.0_f32, AMBER_WARN),
                    );
                    ui.painter().text(
                        cta_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        self.i18n.t("nav.stop").to_uppercase(),
                        font_mono(12.5),
                        AMBER_WARN,
                    );
                    if cta_resp.clicked() {
                        if let Some(h) = &self.scan_handle {
                            h.stop();
                        }
                    }
                } else {
                    let bg = if cta_resp.hovered() {
                        SCARLET_BRIGHT
                    } else {
                        CRIMSON_PRIMARY
                    };
                    ui.painter().rect_filled(cta_rect, Rounding::same(4.0), bg);
                    ui.painter().text(
                        cta_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        self.i18n.t("nav.scan"),
                        font_bold(13.5),
                        INK_ON_RED,
                    );
                    if cta_resp.clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.begin_scan(dir);
                        }
                    }
                }

                ui.add_space(20.0);

                // Views Section (Monospace editorial header)
                ui.label(
                    RichText::new(self.i18n.t("nav.views").to_uppercase())
                        .font(font_mono(10.5))
                        .color(TEXT_MUTED),
                );
                ui.add_space(6.0);

                let mut nav_items = vec![
                    (ActiveTab::Explorer, "tabs.explorer", NavGlyph::Explorer),
                    (ActiveTab::TopFiles, "tabs.topFiles", NavGlyph::TopFiles),
                    (ActiveTab::FileTypes, "tabs.fileTypes", NavGlyph::FileTypes),
                ];
                if self.advanced_mode {
                    nav_items.push((ActiveTab::Duplicates, "tabs.duplicates", NavGlyph::Duplicates));
                    nav_items.push((ActiveTab::Age, "tabs.age", NavGlyph::Age));
                }

                for (tab, key, glyph) in nav_items {
                    let active = self.active_tab == tab;
                    if sidebar_nav_item(ui, &self.i18n.t(key), glyph, active) {
                        self.active_tab = tab;
                    }
                }

                ui.add_space(20.0);

                // Drives Section
                ui.label(
                    RichText::new(self.i18n.t("drives.label").to_uppercase())
                        .font(font_mono(10.5))
                        .color(TEXT_MUTED),
                );
                ui.add_space(6.0);

                let footer_h = 88.0;
                let drives_h = (ui.available_height() - footer_h).max(60.0);
                let drives = self.drives.clone();
                let mut clicked_drive: Option<PathBuf> = None;

                egui::ScrollArea::vertical()
                    .id_salt("sidebar_drives")
                    .max_height(drives_h)
                    .show(ui, |ui| {
                        for drv in &drives {
                            let is_active = self
                                .tree
                                .root_path
                                .to_string_lossy()
                                .to_ascii_uppercase()
                                .starts_with(&drv.path.to_string_lossy().to_ascii_uppercase());
                            let w = ui.available_width();
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
                            let bg = if is_active {
                                BG_ELEVATED
                            } else if resp.hovered() {
                                BG_HOVER
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
                            if is_active {
                                ui.painter().rect_stroke(
                                    rect,
                                    Rounding::same(4.0),
                                    Stroke::new(1.0_f32, BORDER_ACCENT),
                                );
                            }

                            let icon_r = Rect::from_min_size(
                                Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
                                Vec2::new(15.0, 15.0),
                            );
                            paint_glyph(
                                ui.painter(),
                                icon_r,
                                NavGlyph::Drive,
                                if is_active { CRIMSON_PRIMARY } else { TEXT_MUTED },
                            );

                            let letter = drv.path.to_string_lossy();
                            let letter = letter.trim_end_matches('\\');
                            ui.painter().text(
                                Pos2::new(icon_r.right() + 7.0, icon_r.center().y),
                                egui::Align2::LEFT_CENTER,
                                letter,
                                font_mono(12.5),
                                if is_active { TEXT_PRIMARY } else { TEXT_BODY },
                            );

                            let free_str = self.i18n.tf(
                                "drives.freeShort",
                                &[("free", &format_size(drv.free_bytes, SizeUnit::Auto, 0))],
                            );
                            ui.painter().text(
                                Pos2::new(rect.right() - 10.0, icon_r.center().y),
                                egui::Align2::RIGHT_CENTER,
                                free_str,
                                font_mono(11.0),
                                if is_active { TEXT_PRIMARY } else { TEXT_MUTED },
                            );

                            let bar_r = Rect::from_min_max(
                                Pos2::new(rect.left() + 10.0, rect.bottom() - 11.0),
                                Pos2::new(rect.right() - 10.0, rect.bottom() - 7.0),
                            );
                            let accent = if drv.used_ratio() > 0.88 {
                                SCARLET_BRIGHT
                            } else if is_active {
                                CRIMSON_PRIMARY
                            } else {
                                Color32::from_rgb(138, 34, 48)
                            };
                            paint_pill_bar(ui.painter(), bar_r, drv.used_ratio(), accent);

                            let hover_txt = format!(
                                "{} ({})\n{}",
                                drv.label,
                                drv.fs_name,
                                self.i18n.tf(
                                    "drives.freeOf",
                                    &[
                                        ("free", &format_size(drv.free_bytes, SizeUnit::Auto, 1)),
                                        ("total", &format_size(drv.total_bytes, SizeUnit::Auto, 1)),
                                    ],
                                )
                            );
                            if resp.on_hover_text(hover_txt).clicked() {
                                clicked_drive = Some(drv.path.clone());
                            }
                            ui.add_space(4.0);
                        }
                    });

                if let Some(p) = clicked_drive {
                    self.begin_scan(p);
                }

                // Bottom Footer: Advanced Mode Toggle + Settings
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    let w = ui.available_width();
                    let (s_rect, s_resp) =
                        ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                    let s_bg = if self.settings_modal_open {
                        BG_ELEVATED
                    } else if s_resp.hovered() {
                        BG_HOVER
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(s_rect, Rounding::same(4.0), s_bg);
                    let g_rect = Rect::from_min_size(
                        Pos2::new(s_rect.left() + 10.0, s_rect.center().y - 8.0),
                        Vec2::new(15.0, 15.0),
                    );
                    paint_glyph(ui.painter(), g_rect, NavGlyph::Settings, TEXT_SECONDARY);
                    ui.painter().text(
                        Pos2::new(g_rect.right() + 9.0, s_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        self.i18n.t("nav.settings"),
                        font_body(13.0),
                        TEXT_PRIMARY,
                    );
                    // Editorial Red Ink Stamp for active locale
                    let badge_r = Rect::from_min_size(
                        Pos2::new(s_rect.right() - 32.0, s_rect.center().y - 8.5),
                        Vec2::new(24.0, 17.0),
                    );
                    paint_ink_stamp(ui.painter(), badge_r, self.i18n.locale().label(), 10.0);
                    if s_resp.clicked() {
                        self.settings_modal_open = true;
                    }

                    ui.add_space(8.0);

                    // Advanced Mode Toggle Row
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(self.i18n.t("settings.advancedMode"))
                                .size(12.5)
                                .color(if self.advanced_mode {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                }),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            toggle_switch(ui, &mut self.advanced_mode)
                                .on_hover_text(self.i18n.t("settings.advancedHint"));
                        });
                    });

                    ui.add_space(8.0);
                    ui.separator();
                });
            });
    }

    fn render_workspace_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("workspace_header")
            .frame(
                egui::Frame::none()
                    .fill(BG_VOID)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                // Single clean primary row: Nav controls + Breadcrumbs | Search + Map Toggle
                ui.horizontal(|ui| {
                    // Back/Forward only in Advanced Mode
                    if self.advanced_mode {
                        let can_back = self.nav_index > 0;
                        if ui
                            .add_enabled(
                                can_back,
                                egui::Button::new(RichText::new("‹").size(15.0))
                                    .fill(Color32::TRANSPARENT),
                            )
                            .on_hover_text(self.i18n.t("nav.back"))
                            .clicked()
                        {
                            self.nav_index = self.nav_index.saturating_sub(1);
                            if let Some(&nid) = self.nav_history.get(self.nav_index) {
                                self.select_node(nid, false);
                            }
                        }
                        let can_fwd = self.nav_index + 1 < self.nav_history.len();
                        if ui
                            .add_enabled(
                                can_fwd,
                                egui::Button::new(RichText::new("›").size(15.0))
                                    .fill(Color32::TRANSPARENT),
                            )
                            .on_hover_text(self.i18n.t("nav.forward"))
                            .clicked()
                        {
                            self.nav_index += 1;
                            if let Some(&nid) = self.nav_history.get(self.nav_index) {
                                self.select_node(nid, false);
                            }
                        }
                    }

                    // Up & Refresh sleek icon buttons (with clear disabled explanations!)
                    let parent_path = self.tree.root_path.parent().map(|p| p.to_path_buf());
                    let up_tip = if parent_path.is_some() {
                        self.i18n.t("nav.parent")
                    } else {
                        self.i18n.t("nav.atRoot")
                    };
                    if icon_button(ui, NavGlyph::Up, parent_path.is_some(), &up_tip) {
                        if let Some(p) = parent_path {
                            self.begin_scan(p);
                        }
                    }

                    let ref_tip = if self.scan_handle.is_none() {
                        self.i18n.t("nav.refresh")
                    } else {
                        self.i18n.t("nav.scanningBusy")
                    };
                    if icon_button(ui, NavGlyph::Refresh, self.scan_handle.is_none(), &ref_tip) {
                        self.begin_scan(self.tree.root_path.clone());
                    }

                    ui.add_space(8.0);

                    // Interactive Breadcrumb Path (crisp monospace editorial path)
                    let mut nav_target: Option<PathBuf> = None;
                    let crumbs = build_breadcrumbs(&self.tree.root_path);
                    let total_crumbs = crumbs.len();
                    let start_idx = total_crumbs.saturating_sub(4);
                    if start_idx > 0 {
                        ui.label(RichText::new("…").font(font_mono(12.0)).color(TEXT_MUTED));
                        ui.label(RichText::new("/").font(font_mono(12.0)).color(TEXT_MUTED));
                    }
                    for (i, (label, full)) in crumbs.into_iter().enumerate().skip(start_idx) {
                        let is_last = i + 1 == total_crumbs;
                        let text = RichText::new(truncate_ellipsis(&label, 24))
                            .font(if is_last { font_mono(13.0) } else { font_mono(12.5) })
                            .color(if is_last { TEXT_PRIMARY } else { TEXT_SECONDARY });
                        let btn = egui::Button::new(text)
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(4.0));
                        if ui.add(btn).clicked() && !is_last {
                            nav_target = Some(full);
                        }
                        if !is_last {
                            ui.label(RichText::new("/").font(font_mono(12.0)).color(TEXT_MUTED));
                        }
                    }
                    if let Some(p) = nav_target {
                        self.begin_scan(p);
                    }

                    // Right side: Search bar + Map toggle (sharp 4px editorial geometry)
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.active_tab == ActiveTab::Explorer {
                            let map_on = self.treemap_opts.visible;
                            let map_lbl = self.i18n.t("treemap.show");
                            let (m_rect, m_resp) =
                                ui.allocate_exact_size(Vec2::new(82.0, 30.0), Sense::click());
                            let m_bg = if map_on {
                                BG_ELEVATED
                            } else if m_resp.hovered() {
                                BG_HOVER
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(m_rect, Rounding::same(4.0), m_bg);
                            ui.painter().rect_stroke(
                                m_rect,
                                Rounding::same(4.0),
                                Stroke::new(
                                    1.0_f32,
                                    if map_on { BORDER_ACCENT } else { BORDER_SUBTLE },
                                ),
                            );
                            let g_r = Rect::from_min_size(
                                Pos2::new(m_rect.left() + 10.0, m_rect.center().y - 7.0),
                                Vec2::new(14.0, 14.0),
                            );
                            paint_glyph(
                                ui.painter(),
                                g_r,
                                NavGlyph::Treemap,
                                if map_on { CRIMSON_PRIMARY } else { TEXT_SECONDARY },
                            );
                            ui.painter().text(
                                Pos2::new(g_r.right() + 7.0, m_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                map_lbl,
                                if map_on { font_bold(12.5) } else { font_body(12.5) },
                                if map_on { TEXT_PRIMARY } else { TEXT_SECONDARY },
                            );
                            if m_resp.clicked() {
                                self.treemap_opts.visible = !self.treemap_opts.visible;
                            }
                        }

                        // Sharp editorial search box (Ctrl+F focuses it)
                        egui::Frame::none()
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .rounding(Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    let (s_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(14.0, 14.0),
                                        Sense::hover(),
                                    );
                                    paint_glyph(ui.painter(), s_rect, NavGlyph::Search, TEXT_MUTED);
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.search_query)
                                            .frame(false)
                                            .hint_text(self.i18n.t("search.placeholder"))
                                            .desired_width(210.0),
                                    );
                                    if self.search_focus_requested {
                                        resp.request_focus();
                                        self.search_focus_requested = false;
                                    }
                                    if !self.search_query.is_empty()
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("×")
                                                        .size(13.0)
                                                        .color(TEXT_SECONDARY),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .frame(false),
                                            )
                                            .on_hover_text(self.i18n.t("search.clear"))
                                            .clicked()
                                    {
                                        self.search_query.clear();
                                    }
                                });
                            });
                    });
                });

                // Advanced Mode Secondary Power Strip (Hidden in Clean Simple Mode!)
                if self.advanced_mode {
                    ui.add_space(8.0);
                    egui::Frame::none()
                        .fill(BG_PANEL)
                        .rounding(Rounding::same(4.0))
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                // Value Mode segmented buttons
                                for (mode, key) in [
                                    (DisplayMode::Size, "mode.size"),
                                    (DisplayMode::Allocated, "mode.allocated"),
                                    (DisplayMode::FileCount, "mode.files"),
                                    (DisplayMode::Percent, "mode.percent"),
                                ] {
                                    let sel = self.display_mode == mode;
                                    let btn = egui::Button::new(
                                        RichText::new(self.i18n.t(key)).size(12.0).color(
                                            if sel { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                        ),
                                    )
                                    .fill(if sel { BG_SELECTED } else { Color32::TRANSPARENT })
                                    .stroke(if sel {
                                        Stroke::new(1.0_f32, BORDER_ACCENT)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .rounding(Rounding::same(4.0));
                                    if ui.add(btn).clicked() {
                                        if self.display_mode != mode {
                                            self.display_mode = mode;
                                            match mode {
                                                DisplayMode::Allocated => {
                                                    self.sort.column =
                                                        SortColumn::Col(ColumnId::Allocated);
                                                    self.sort.descending = true;
                                                }
                                                DisplayMode::Size => {
                                                    self.sort.column =
                                                        SortColumn::Col(ColumnId::Size);
                                                    self.sort.descending = true;
                                                }
                                                DisplayMode::FileCount => {
                                                    self.sort.column =
                                                        SortColumn::Col(ColumnId::Files);
                                                    self.sort.descending = true;
                                                }
                                                DisplayMode::Percent => {}
                                            }
                                            self.analytics = compute_analytics(
                                                &self.tree,
                                                &self.metrics,
                                                self.display_mode == DisplayMode::Allocated,
                                            );
                                        }
                                    }
                                }

                                ui.separator();

                                // Units + Decimals
                                let unit_label = match self.size_unit {
                                    SizeUnit::Auto => self.i18n.t("units.auto"),
                                    SizeUnit::Tb => self.i18n.t("units.tb"),
                                    SizeUnit::Gb => self.i18n.t("units.gb"),
                                    SizeUnit::Mb => self.i18n.t("units.mb"),
                                    SizeUnit::Kb => self.i18n.t("units.kb"),
                                    SizeUnit::B => self.i18n.t("units.b"),
                                };
                                ui.menu_button(unit_label, |ui| {
                                    for (u, key) in [
                                        (SizeUnit::Auto, "units.auto"),
                                        (SizeUnit::Tb, "units.tb"),
                                        (SizeUnit::Gb, "units.gb"),
                                        (SizeUnit::Mb, "units.mb"),
                                        (SizeUnit::Kb, "units.kb"),
                                        (SizeUnit::B, "units.b"),
                                    ] {
                                        if ui
                                            .selectable_label(self.size_unit == u, self.i18n.t(key))
                                            .clicked()
                                        {
                                            self.size_unit = u;
                                            ui.close_menu();
                                        }
                                    }
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        ui.label(self.i18n.t("units.decimals"));
                                        for d in 0..=3 {
                                            if ui
                                                .selectable_label(self.decimals == d, d.to_string())
                                                .clicked()
                                            {
                                                self.decimals = d;
                                            }
                                        }
                                    });
                                });

                                // Expand Level
                                ui.menu_button(self.i18n.t("expand.label"), |ui| {
                                    if ui.button(self.i18n.t("expand.level1")).clicked() {
                                        self.expand_to_level(Some(1));
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("expand.level2")).clicked() {
                                        self.expand_to_level(Some(2));
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("expand.level3")).clicked() {
                                        self.expand_to_level(Some(3));
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("expand.level4")).clicked() {
                                        self.expand_to_level(Some(4));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button(self.i18n.t("expand.all")).clicked() {
                                        self.expand_to_level(None);
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("expand.collapse")).clicked() {
                                        self.expand_to_level(Some(0));
                                        ui.close_menu();
                                    }
                                });

                                // Recent Scans
                                ui.menu_button(self.i18n.t("drives.recent"), |ui| {
                                    if self.recent_paths.is_empty() {
                                        ui.label(
                                            RichText::new(self.i18n.t("drives.noRecent"))
                                                .color(TEXT_MUTED),
                                        );
                                    } else {
                                        let paths = self.recent_paths.clone();
                                        for p in paths {
                                            if ui.button(p.to_string_lossy().as_ref()).clicked() {
                                                self.begin_scan(p);
                                                ui.close_menu();
                                            }
                                        }
                                    }
                                });

                                ui.separator();

                                // Pattern Filter Toggle
                                let active_filters = self
                                    .filter_rules
                                    .iter()
                                    .filter(|r| r.enabled && !r.pattern.trim().is_empty())
                                    .count();
                                let filter_txt = if active_filters > 0 {
                                    self.i18n.tp("filter.activeCount", active_filters)
                                } else {
                                    self.i18n.t("nav.filter")
                                };
                                let f_on = self.filter_drawer_open || active_filters > 0;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(filter_txt).size(12.0).color(if f_on {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_SECONDARY
                                            }),
                                        )
                                        .fill(if f_on {
                                            BG_SELECTED
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(if f_on {
                                            Stroke::new(1.0_f32, BORDER_ACCENT)
                                        } else {
                                            Stroke::NONE
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.filter_drawer_open = !self.filter_drawer_open;
                                }

                                // Columns Configurator (all 18 columns)
                                ui.menu_button(self.i18n.t("nav.columns"), |ui| {
                                    ui.set_min_width(190.0);
                                    for &col in ColumnId::ALL {
                                        let mut on = self.visible_columns.contains(&col);
                                        if ui
                                            .checkbox(&mut on, self.i18n.t(col.i18n_key()))
                                            .changed()
                                        {
                                            if on {
                                                if !self.visible_columns.contains(&col) {
                                                    self.visible_columns.push(col);
                                                }
                                            } else {
                                                self.visible_columns.retain(|&c| c != col);
                                            }
                                        }
                                    }
                                    ui.separator();
                                    if ui.button(self.i18n.t("columns.reset")).clicked() {
                                        self.visible_columns = ColumnId::defaults();
                                        ui.close_menu();
                                    }
                                });

                                // Details toggle
                                ui.toggle_value(&mut self.show_details, self.i18n.t("treemap.details"));

                                // Export menu
                                ui.menu_button(self.i18n.t("nav.export"), |ui| {
                                    if ui.button(self.i18n.t("export.html")).clicked() {
                                        self.trigger_export("html");
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("export.csv")).clicked() {
                                        self.trigger_export("csv");
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("export.json")).clicked() {
                                        self.trigger_export("json");
                                        ui.close_menu();
                                    }
                                    if ui.button(self.i18n.t("export.markdown")).clicked() {
                                        self.trigger_export("md");
                                        ui.close_menu();
                                    }
                                });
                            });
                        });
                }
            });
    }

    fn render_filter_drawer(&mut self, ctx: &egui::Context) {
        if !self.filter_drawer_open || !self.advanced_mode {
            return;
        }
        egui::TopBottomPanel::top("filter_drawer")
            .frame(
                egui::Frame::none()
                    .fill(BG_ELEVATED)
                    .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_STRONG)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.i18n.t("filter.title"))
                            .font(font_bold(13.0))
                            .color(SCARLET_BRIGHT),
                    );
                    if ui.button(format!("+ {}", self.i18n.t("filter.add"))).clicked() {
                        self.filter_rules.push(FilterRule::default());
                        self.filter_dirty = true;
                    }
                    if ui.button(self.i18n.t("filter.clear")).clicked() {
                        self.filter_rules.clear();
                        self.filter_dirty = true;
                    }
                    if ui
                        .checkbox(&mut self.hide_empty_folders, self.i18n.t("filter.hideEmpty"))
                        .changed()
                    {
                        self.filter_dirty = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(self.i18n.t("dialogs.close")).clicked() {
                            self.filter_drawer_open = false;
                        }
                    });
                });

                let mut remove_idx: Option<usize> = None;
                let mut changed = false;
                for (idx, rule) in self.filter_rules.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut rule.enabled, "").changed() {
                            changed = true;
                        }
                        egui::ComboBox::from_id_salt(format!("flt_target_{idx}"))
                            .selected_text(self.i18n.t(rule.target.i18n_key()))
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for &t in FilterTarget::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut rule.target,
                                            t,
                                            self.i18n.t(t.i18n_key()),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                        egui::ComboBox::from_id_salt(format!("flt_op_{idx}"))
                            .selected_text(self.i18n.t(rule.op.i18n_key()))
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                for &op in FilterOp::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut rule.op,
                                            op,
                                            self.i18n.t(op.i18n_key()),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut rule.pattern)
                                .hint_text(self.i18n.t("filter.patternHint"))
                                .desired_width(220.0),
                        );
                        if resp.changed() {
                            changed = true;
                        }
                        if matches!(rule.op, FilterOp::RegexInclude | FilterOp::RegexExclude)
                            && !rule.pattern.is_empty()
                            && !validate_regex_pattern(&rule.pattern)
                        {
                            ui.label(
                                RichText::new(self.i18n.t("filter.invalidRegex"))
                                    .small()
                                    .color(AMBER_WARN),
                            );
                        }
                        if ui.small_button("×").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(rm) = remove_idx {
                    self.filter_rules.remove(rm);
                    changed = true;
                }
                if changed {
                    self.filter_dirty = true;
                }
            });
    }

    fn render_admin_banner(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let denied = self.tree.access_denied_count();
        if self.scan_handle.is_some() || denied == 0 || self.is_admin || self.admin_banner_dismissed
        {
            return;
        }

        let mut relaunch = false;
        egui::Frame::none()
            .fill(BLOOD_TINT)
            .stroke(Stroke::new(1.0_f32, BORDER_ACCENT))
            .rounding(Rounding::same(4.0))
            .inner_margin(egui::Margin::symmetric(14.0, 9.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (s_rect, _) =
                        ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                    paint_glyph(ui.painter(), s_rect, NavGlyph::Shield, AMBER_WARN);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(self.i18n.tp("admin.bannerText", denied))
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").size(14.0).color(TEXT_SECONDARY),
                                )
                                .fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            self.admin_banner_dismissed = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(self.i18n.t("admin.viewErrors"))
                                        .size(12.0)
                                        .color(TEXT_SECONDARY),
                                )
                                .fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            self.errors_modal_open = true;
                        }
                        let cta = egui::Button::new(
                            RichText::new(self.i18n.t("admin.restartNow"))
                                .font(font_bold(12.0))
                                .color(Color32::WHITE),
                        )
                        .fill(CRIMSON_PRIMARY)
                        .stroke(Stroke::new(1.0_f32, SCARLET_BRIGHT))
                        .rounding(Rounding::same(4.0));
                        if ui.add(cta).clicked() {
                            relaunch = true;
                        }
                    });
                });
            });
        ui.add_space(8.0);

        if relaunch {
            self.trigger_admin_relaunch(ctx);
        }
    }

    fn render_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(16.0, 6.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.scan_handle.is_some() {
                        ui.spinner();
                        ui.label(
                            RichText::new(self.i18n.tf(
                                "status.scanning",
                                &[("path", &truncate_ellipsis(&self.scan_progress_path, 58))],
                            ))
                            .size(11.5)
                            .color(SCARLET_BRIGHT),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {}",
                                format_size(
                                    self.scan_progress_bytes,
                                    self.size_unit,
                                    self.decimals
                                ),
                                self.i18n.tf(
                                    "status.filesFolders",
                                    &[
                                        ("files", &format_count(self.scan_progress_files)),
                                        ("folders", &format_count(self.scan_progress_folders)),
                                    ],
                                )
                            ))
                            .font(font_mono(11.5))
                            .color(TEXT_SECONDARY),
                        );
                    } else {
                        if self.tree.drive_total > 0 {
                            ui.label(
                                RichText::new(self.i18n.tf(
                                    "status.freeSpace",
                                    &[
                                        (
                                            "free",
                                            &format_size(
                                                self.tree.drive_free,
                                                self.size_unit,
                                                self.decimals,
                                            ),
                                        ),
                                        (
                                            "total",
                                            &format_size(
                                                self.tree.drive_total,
                                                self.size_unit,
                                                self.decimals,
                                            ),
                                        ),
                                    ],
                                ))
                                .font(font_mono(11.5))
                                .color(TEXT_PRIMARY),
                            );
                            ui.label(RichText::new("·").color(TEXT_MUTED));
                        }

                        let root_m = self
                            .tree
                            .root_id
                            .and_then(|r| self.metrics.get(r))
                            .cloned()
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(self.i18n.tf(
                                "status.filesFolders",
                                &[
                                    ("files", &format_count(root_m.file_count)),
                                    ("folders", &format_count(root_m.folder_count)),
                                ],
                            ))
                            .font(font_mono(11.5))
                            .color(TEXT_SECONDARY),
                        );

                        if self.advanced_mode {
                            ui.label(RichText::new("·").color(TEXT_MUTED));
                            ui.label(
                                RichText::new(self.i18n.tf(
                                    "status.excluded",
                                    &[("count", &format_count(self.excluded_count))],
                                ))
                                .font(font_mono(11.5))
                                .color(TEXT_MUTED),
                            );
                            ui.label(RichText::new("·").color(TEXT_MUTED));
                            ui.label(
                                RichText::new(self.i18n.tf(
                                    "status.cluster",
                                    &[("bytes", &format_count(self.tree.cluster_size))],
                                ))
                                .font(font_mono(11.5))
                                .color(TEXT_MUTED),
                            );
                        }

                        ui.label(RichText::new("·").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(self.i18n.tf(
                                "status.elapsed",
                                &[("ms", &format_count(self.tree.elapsed_ms as u64))],
                            ))
                            .font(font_mono(11.5))
                            .color(TEXT_MUTED),
                        );

                        if self.tree.stopped {
                            ui.label(RichText::new("·").color(TEXT_MUTED));
                            ui.label(
                                RichText::new(self.i18n.t("status.stopped"))
                                    .size(11.5)
                                    .color(AMBER_WARN),
                            );
                        }
                    }

                    // Right side: Toast & Error Counter Link
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let err_count = self.tree.errors.len();
                        if err_count > 0 {
                            let label = self.i18n.tp("status.errors", err_count);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label).size(11.5).color(AMBER_WARN),
                                    )
                                    .fill(BLOOD_TINT)
                                    .stroke(Stroke::new(1.0_f32, AMBER_WARN))
                                    .rounding(Rounding::same(4.0)),
                                )
                                .clicked()
                            {
                                self.errors_modal_open = true;
                            }
                        }

                        if let Some((msg, at)) = &self.toast {
                            if at.elapsed().as_secs() < 4 {
                                ui.label(
                                    RichText::new(msg)
                                        .font(font_bold(11.5))
                                        .color(SCARLET_BRIGHT),
                                );
                            }
                        }
                    });
                });
            });
    }

    fn build_visible_rows(&self) -> Vec<FlatTreeRow> {
        let mut rows = Vec::new();
        let Some(root_id) = self.tree.root_id else {
            return rows;
        };
        if self.metrics.len() != self.tree.nodes.len() {
            return rows;
        }
        let search = self.search_query.trim().to_lowercase();
        let matching_set: Option<HashSet<NodeId>> = if search.is_empty() {
            None
        } else {
            let mut set = HashSet::new();
            for node in &self.tree.nodes {
                if !self.metrics[node.id].visible {
                    continue;
                }
                if node.name.to_lowercase().contains(&search)
                    || node.path.to_string_lossy().to_lowercase().contains(&search)
                {
                    let mut cur = Some(node.id);
                    while let Some(c) = cur {
                        set.insert(c);
                        cur = self.tree.nodes[c].parent;
                    }
                }
            }
            Some(set)
        };

        let root_val = self.node_metric_value(root_id);
        self.collect_rows(root_id, 0, root_val.max(1), matching_set.as_ref(), &mut rows);
        rows
    }

    fn collect_rows(
        &self,
        dir_id: NodeId,
        depth: u32,
        parent_val: u64,
        search_filter: Option<&HashSet<NodeId>>,
        out: &mut Vec<FlatTreeRow>,
    ) {
        if !self.metrics[dir_id].visible {
            return;
        }
        if let Some(set) = search_filter {
            if !set.contains(&dir_id) {
                return;
            }
        }

        out.push(FlatTreeRow {
            kind: TreeRowKind::Dir(dir_id),
            depth,
            parent_value: parent_val,
        });

        let expanded = search_filter.is_some() || self.expanded_dirs.contains(&dir_id);
        if !expanded {
            return;
        }

        let dir_node = &self.tree.nodes[dir_id];
        let my_val = self.node_metric_value(dir_id).max(1);

        let mut subdirs: Vec<NodeId> = dir_node
            .subdirs
            .iter()
            .copied()
            .filter(|&cid| {
                self.metrics[cid].visible && search_filter.is_none_or(|s| s.contains(&cid))
            })
            .collect();
        self.sort_node_ids(&mut subdirs);

        let mut direct_files: Vec<NodeId> = if self.options.show_files_in_tree {
            dir_node
                .direct_files
                .iter()
                .copied()
                .filter(|&fid| {
                    self.metrics[fid].visible && search_filter.is_none_or(|s| s.contains(&fid))
                })
                .collect()
        } else {
            Vec::new()
        };
        self.sort_node_ids(&mut direct_files);

        let files_group = if !direct_files.is_empty() {
            let mut size = 0u64;
            let mut allocated = 0u64;
            let mut optical = 0u64;
            let mut modified = 0i64;
            for &fid in &direct_files {
                let m = &self.metrics[fid];
                size = size.saturating_add(m.size);
                allocated = allocated.saturating_add(m.allocated);
                optical = optical.saturating_add(m.optical_size);
                modified = modified.max(self.tree.nodes[fid].modified);
            }
            Some((size, allocated, optical, modified))
        } else {
            None
        };

        let mut inserted_files = false;
        let files_sort_val = files_group.map(|(s, a, _, _)| match self.display_mode {
            DisplayMode::Allocated => a,
            DisplayMode::FileCount => direct_files.len() as u64,
            _ => s,
        });

        for cid in subdirs {
            if !inserted_files {
                if let (Some((sz, al, opt, md)), Some(fval)) = (files_group, files_sort_val) {
                    let cval = self.node_metric_value(cid);
                    let place_before = if self.sort.descending {
                        fval >= cval
                    } else {
                        fval <= cval
                    };
                    if place_before {
                        self.push_files_group(
                            dir_id,
                            &direct_files,
                            sz,
                            al,
                            opt,
                            md,
                            depth + 1,
                            my_val,
                            search_filter.is_some(),
                            out,
                        );
                        inserted_files = true;
                    }
                }
            }
            self.collect_rows(cid, depth + 1, my_val, search_filter, out);
        }

        if !inserted_files {
            if let Some((sz, al, opt, md)) = files_group {
                self.push_files_group(
                    dir_id,
                    &direct_files,
                    sz,
                    al,
                    opt,
                    md,
                    depth + 1,
                    my_val,
                    search_filter.is_some(),
                    out,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_files_group(
        &self,
        parent_dir: NodeId,
        direct_files: &[NodeId],
        size: u64,
        allocated: u64,
        optical: u64,
        modified: i64,
        depth: u32,
        parent_val: u64,
        force_expand: bool,
        out: &mut Vec<FlatTreeRow>,
    ) {
        out.push(FlatTreeRow {
            kind: TreeRowKind::FilesGroup {
                parent_dir,
                file_ids: direct_files.to_vec(),
                size,
                allocated,
                optical,
                modified,
            },
            depth,
            parent_value: parent_val,
        });
        if force_expand || self.expanded_file_groups.contains(&parent_dir) {
            let group_val = match self.display_mode {
                DisplayMode::Allocated => allocated,
                DisplayMode::FileCount => direct_files.len() as u64,
                _ => size,
            }
            .max(1);
            for &fid in direct_files {
                out.push(FlatTreeRow {
                    kind: TreeRowKind::File(fid),
                    depth: depth + 1,
                    parent_value: group_val,
                });
            }
        }
    }

    fn node_metric_value(&self, id: NodeId) -> u64 {
        let m = &self.metrics[id];
        match self.display_mode {
            DisplayMode::Size | DisplayMode::Percent => m.size,
            DisplayMode::Allocated => m.allocated,
            DisplayMode::FileCount => m.file_count,
        }
    }

    fn sort_node_ids(&self, ids: &mut [NodeId]) {
        let desc = self.sort.descending;
        ids.sort_by(|&a, &b| {
            let na = &self.tree.nodes[a];
            let nb = &self.tree.nodes[b];
            let ma = &self.metrics[a];
            let mb = &self.metrics[b];
            let ord = match self.sort.column {
                SortColumn::Name => na.name.to_lowercase().cmp(&nb.name.to_lowercase()),
                SortColumn::Col(ColumnId::Size) => ma.size.cmp(&mb.size),
                SortColumn::Col(ColumnId::Allocated) => ma.allocated.cmp(&mb.allocated),
                SortColumn::Col(ColumnId::Percent) => {
                    if self.display_mode == DisplayMode::Allocated {
                        ma.allocated.cmp(&mb.allocated)
                    } else {
                        ma.size.cmp(&mb.size)
                    }
                }
                SortColumn::Col(ColumnId::Files) => ma.file_count.cmp(&mb.file_count),
                SortColumn::Col(ColumnId::Folders) => ma.folder_count.cmp(&mb.folder_count),
                SortColumn::Col(ColumnId::Modified) => na.modified.cmp(&nb.modified),
                SortColumn::Col(ColumnId::Accessed) => na.accessed.cmp(&nb.accessed),
                SortColumn::Col(ColumnId::Created) => na.created.cmp(&nb.created),
                SortColumn::Col(ColumnId::Compression) => {
                    comp_pct(ma.size, ma.allocated).total_cmp(&comp_pct(mb.size, mb.allocated))
                }
                SortColumn::Col(ColumnId::Attributes) => na.attr_string.cmp(&nb.attr_string),
                SortColumn::Col(ColumnId::FileType) => na.file_type.cmp(&nb.file_type),
                SortColumn::Col(ColumnId::AvgSize) => {
                    avg_size(ma.size, ma.file_count).cmp(&avg_size(mb.size, mb.file_count))
                }
                SortColumn::Col(ColumnId::DirLevel) => na.depth.cmp(&nb.depth),
                SortColumn::Col(ColumnId::PathLen) => {
                    na.path.as_os_str().len().cmp(&nb.path.as_os_str().len())
                }
                SortColumn::Col(ColumnId::Optical) => ma.optical_size.cmp(&mb.optical_size),
                SortColumn::Col(ColumnId::FullPath) => na.path.cmp(&nb.path),
                SortColumn::Col(ColumnId::ContainingPath) => na.path.parent().cmp(&nb.path.parent()),
                SortColumn::Col(ColumnId::Owner) => na.owner.cmp(&nb.owner),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
    }

    fn toggle_sort(&mut self, col: SortColumn) {
        if self.sort.column == col {
            self.sort.descending = !self.sort.descending;
        } else {
            self.sort.column = col;
            self.sort.descending = !matches!(col, SortColumn::Name);
        }
    }

    fn render_explorer_tab(&mut self, ui: &mut Ui) {
        let show_tm = self.treemap_opts.visible;
        let dock = self.treemap_opts.dock;

        if show_tm && dock == TreemapDock::Right {
            let total_w = ui.available_width();
            let tm_w = (total_w * 0.37).clamp(290.0, 480.0);
            let tree_w = (total_w - tm_w - 16.0).max(360.0);

            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(tree_w, ui.available_height()),
                    Layout::top_down(Align::LEFT),
                    |ui| self.render_tree_details_pane(ui),
                );
                ui.add_space(12.0);
                ui.allocate_ui_with_layout(
                    Vec2::new((total_w - tree_w - 12.0).max(240.0), ui.available_height()),
                    Layout::top_down(Align::LEFT),
                    |ui| self.render_treemap_pane(ui),
                );
            });
        } else if show_tm && dock == TreemapDock::Bottom {
            let total_h = ui.available_height();
            let tree_h = (total_h * 0.56).max(220.0);
            let tm_h = (total_h - tree_h - 14.0).max(180.0);

            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), tree_h),
                Layout::top_down(Align::LEFT),
                |ui| self.render_tree_details_pane(ui),
            );
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), tm_h),
                Layout::top_down(Align::LEFT),
                |ui| self.render_treemap_pane(ui),
            );
        } else {
            self.render_tree_details_pane(ui);
        }
    }

    fn render_treemap_pane(&mut self, ui: &mut Ui) {
        let Some(focus) = self.treemap_focus.or(self.tree.root_id) else {
            return;
        };
        let action = render_treemap(
            ui,
            &self.tree,
            &self.metrics,
            focus,
            self.selected_node,
            &mut self.treemap_opts,
            self.display_mode,
            self.size_unit,
            self.decimals,
            self.advanced_mode,
            &self.i18n,
        );
        if let Some(nid) = action.select_node {
            self.select_node(nid, true);
            let mut cur = self.tree.nodes[nid].parent;
            while let Some(p) = cur {
                self.expanded_dirs.insert(p);
                cur = self.tree.nodes[p].parent;
            }
        }
        if let Some(zid) = action.zoom_node {
            self.treemap_focus = Some(zid);
            self.select_node(zid, true);
            self.expanded_dirs.insert(zid);
        }
        if action.zoom_out {
            if let Some(parent) = self.tree.nodes.get(focus).and_then(|n| n.parent) {
                self.treemap_focus = Some(parent);
                self.select_node(parent, true);
            }
        }
    }

    fn render_tree_details_pane(&mut self, ui: &mut Ui) {
        let rows = self.build_visible_rows();
        let row_h = if self.options.spacious_density {
            35.0
        } else {
            30.0
        };
        let active_cols: Vec<ColumnId> = if !self.show_details {
            Vec::new()
        } else if self.advanced_mode {
            self.visible_columns.clone()
        } else {
            ColumnId::simple_defaults()
        };

        let cols_total_w: f32 = active_cols.iter().map(|c| c.width()).sum();
        let avail_w = ui.available_width();
        let name_col_w = if !active_cols.is_empty() {
            (avail_w - cols_total_w - 8.0).max(200.0)
        } else {
            (avail_w - 8.0).max(240.0)
        };
        let total_scan_size = self
            .tree
            .root_id
            .and_then(|r| self.metrics.get(r))
            .map(|m| {
                if self.display_mode == DisplayMode::Allocated {
                    m.allocated
                } else {
                    m.size
                }
            })
            .unwrap_or(0);

        let mut toggle_dir: Option<NodeId> = None;
        let mut toggle_fgroup: Option<NodeId> = None;
        let mut clicked_node: Option<NodeId> = None;
        let mut scan_subfolder: Option<PathBuf> = None;
        let mut open_explorer_path: Option<PathBuf> = None;
        let mut copy_path: Option<String> = None;
        let mut new_folder_at: Option<PathBuf> = None;
        let mut recycle_req: Option<(PathBuf, String, u64)> = None;
        let mut expand_branch: Option<(NodeId, bool)> = None;
        let mut sort_click: Option<SortColumn> = None;

        egui::Frame::none()
            .fill(BG_PANEL)
            .rounding(Rounding::same(4.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .show(ui, |ui| {
                if rows.is_empty() && !self.search_query.trim().is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(64.0);
                        ui.label(
                            RichText::new(self.i18n.tf(
                                "search.noMatches",
                                &[("query", self.search_query.trim())],
                            ))
                            .size(13.5)
                            .color(TEXT_SECONDARY),
                        );
                        ui.add_space(10.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(self.i18n.t("search.clear"))
                                        .font(font_bold(12.5))
                                        .color(INK_ON_RED),
                                )
                                .fill(CRIMSON_PRIMARY),
                            )
                            .clicked()
                        {
                            self.search_query.clear();
                        }
                    });
                    return;
                }
                egui::ScrollArea::horizontal()
                    .id_salt("tree_hscroll")
                    .show(ui, |ui| {
                        let table_w = (name_col_w + cols_total_w).max(avail_w - 2.0);
                        ui.set_min_width(table_w);

                        // Sharp Editorial Header Row
                        egui::Frame::none()
                            .fill(BG_ELEVATED)
                            .rounding(Rounding {
                                nw: 4.0,
                                ne: 4.0,
                                sw: 0.0,
                                se: 0.0,
                            })
                            .show(ui, |ui| {
                                ui.set_min_width(table_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    if header_cell(
                                        ui,
                                        name_col_w,
                                        &self.i18n.t("columns.name"),
                                        false,
                                        self.sort.column == SortColumn::Name,
                                        self.sort.descending,
                                    ) {
                                        sort_click = Some(SortColumn::Name);
                                    }
                                    for &col in &active_cols {
                                        if header_cell(
                                            ui,
                                            col.width(),
                                            &self.i18n.t(col.i18n_key()),
                                            col.right_aligned(),
                                            self.sort.column == SortColumn::Col(col),
                                            self.sort.descending,
                                        ) {
                                            sort_click = Some(SortColumn::Col(col));
                                        }
                                    }
                                });
                            });

                        // Subtle header bottom divider
                        let (div_r, _) =
                            ui.allocate_exact_size(Vec2::new(table_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(div_r, Rounding::ZERO, BORDER_SUBTLE);

                        // Virtualized Vertical Rows
                        egui::ScrollArea::vertical()
                            .id_salt("tree_vscroll")
                            .auto_shrink([false, false])
                            .show_rows(ui, row_h, rows.len(), |ui, row_range| {
                                for idx in row_range {
                                    let row = &rows[idx];
                                    let (row_rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(table_w, row_h),
                                        Sense::click(),
                                    );

                                    let (
                                        row_node_id,
                                        row_size,
                                        row_alloc,
                                        row_opt,
                                        row_files,
                                        row_folders,
                                        row_mod,
                                    ) = match &row.kind {
                                        TreeRowKind::Dir(id) | TreeRowKind::File(id) => {
                                            let m = &self.metrics[*id];
                                            (
                                                Some(*id),
                                                m.size,
                                                m.allocated,
                                                m.optical_size,
                                                m.file_count,
                                                m.folder_count,
                                                self.tree.nodes[*id].modified,
                                            )
                                        }
                                        TreeRowKind::FilesGroup {
                                            file_ids,
                                            size,
                                            allocated,
                                            optical,
                                            modified,
                                            ..
                                        } => (
                                            None,
                                            *size,
                                            *allocated,
                                            *optical,
                                            file_ids.len() as u64,
                                            0,
                                            *modified,
                                        ),
                                    };

                                    let my_val = match self.display_mode {
                                        DisplayMode::Size | DisplayMode::Percent => row_size,
                                        DisplayMode::Allocated => row_alloc,
                                        DisplayMode::FileCount => row_files,
                                    };
                                    let pct_parent = if row.parent_value > 0 {
                                        (my_val as f64 / row.parent_value as f64) * 100.0
                                    } else {
                                        100.0
                                    };
                                    let pct_total = if total_scan_size > 0 {
                                        let base = if self.display_mode == DisplayMode::Allocated {
                                            row_alloc
                                        } else {
                                            row_size
                                        };
                                        (base as f64 / total_scan_size as f64) * 100.0
                                    } else {
                                        0.0
                                    };
                                    let is_selected = row_node_id.is_some()
                                        && row_node_id == self.selected_node;

                                    let bg = if is_selected {
                                        BG_SELECTED
                                    } else if resp.hovered() {
                                        BG_HOVER
                                    } else if idx % 2 == 1 {
                                        BG_ROW_ALT
                                    } else {
                                        BG_PANEL
                                    };
                                    ui.painter().rect_filled(row_rect, Rounding::ZERO, bg);

                                    // Quiet horizontal hairline
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(row_rect.left() + 8.0, row_rect.bottom()),
                                            Pos2::new(row_rect.right() - 8.0, row_rect.bottom()),
                                        ],
                                        Stroke::new(
                                            0.5_f32,
                                            Color32::from_rgba_unmultiplied(46, 32, 38, 120),
                                        ),
                                    );

                                    let name_rect = Rect::from_min_size(
                                        row_rect.min,
                                        Vec2::new(name_col_w, row_h),
                                    );

                                    // Subtle whisper-soft proportional bar inside Name column
                                    if self.options.show_size_bars {
                                        let indent_x = 12.0 + (row.depth as f32) * 18.0;
                                        let bar_rect = Rect::from_min_max(
                                            Pos2::new(
                                                (name_rect.left() + indent_x + 16.0)
                                                    .min(name_rect.right()),
                                                name_rect.top() + 4.0,
                                            ),
                                            Pos2::new(
                                                name_rect.right() - 8.0,
                                                name_rect.bottom() - 4.0,
                                            ),
                                        );
                                        if bar_rect.width() > 14.0 {
                                            paint_subtle_row_bar(
                                                ui.painter(),
                                                bar_rect,
                                                (pct_parent / 100.0) as f32,
                                                is_selected,
                                            );
                                        }
                                    }

                                    let indent = 12.0 + (row.depth as f32) * 18.0;
                                    let chevron_rect = Rect::from_min_size(
                                        Pos2::new(name_rect.left() + indent, name_rect.top()),
                                        Vec2::new(16.0, row_h),
                                    );
                                    let icon_rect = Rect::from_min_size(
                                        Pos2::new(
                                            chevron_rect.right() + 3.0,
                                            name_rect.center().y - 7.0,
                                        ),
                                        Vec2::new(15.0, 14.0),
                                    );

                                    let mut has_children = false;
                                    let mut is_expanded = false;
                                    let mut text_color = TEXT_PRIMARY;
                                    let label_text: String;

                                    match &row.kind {
                                        TreeRowKind::Dir(id) => {
                                            let node = &self.tree.nodes[*id];
                                            has_children = !node.subdirs.is_empty()
                                                || (self.options.show_files_in_tree
                                                    && !node.direct_files.is_empty());
                                            is_expanded = self.expanded_dirs.contains(id);
                                            if self.options.highlight_compressed {
                                                if node.is_compressed {
                                                    text_color = ICE_COMPRESSED;
                                                } else if node.is_partially_compressed {
                                                    text_color = ICE_PARTIAL;
                                                }
                                            }
                                            let icon_tint = if node.is_compressed {
                                                ICE_COMPRESSED
                                            } else if pct_total >= LARGE_ELEMENT_PCT_THRESHOLD {
                                                CRIMSON_PRIMARY
                                            } else {
                                                TEXT_MUTED
                                            };
                                            paint_folder_icon(
                                                ui.painter(),
                                                icon_rect,
                                                is_expanded,
                                                icon_tint,
                                            );
                                            label_text = if self.options.preceding_value_in_name {
                                                format!(
                                                    "{}  {}",
                                                    self.format_primary_value(
                                                        row_size, row_alloc, row_files, pct_parent
                                                    ),
                                                    node.name
                                                )
                                            } else {
                                                node.name.clone()
                                            };
                                        }
                                        TreeRowKind::FilesGroup {
                                            parent_dir,
                                            file_ids,
                                            ..
                                        } => {
                                            has_children = true;
                                            is_expanded =
                                                self.expanded_file_groups.contains(parent_dir);
                                            paint_file_icon(
                                                ui.painter(),
                                                icon_rect,
                                                TEXT_SECONDARY,
                                            );
                                            let grp =
                                                self.i18n.tp("virtual.filesGroup", file_ids.len());
                                            label_text = if self.options.preceding_value_in_name {
                                                format!(
                                                    "{}  {}",
                                                    self.format_primary_value(
                                                        row_size, row_alloc, row_files, pct_parent
                                                    ),
                                                    grp
                                                )
                                            } else {
                                                grp
                                            };
                                            text_color = TEXT_SECONDARY;
                                        }
                                        TreeRowKind::File(id) => {
                                            let node = &self.tree.nodes[*id];
                                            let tint = if self.options.highlight_compressed
                                                && node.is_compressed
                                            {
                                                text_color = ICE_COMPRESSED;
                                                ICE_COMPRESSED
                                            } else {
                                                category_color(&node.extension, 0)
                                            };
                                            paint_file_icon(ui.painter(), icon_rect, tint);
                                            label_text = if self.options.preceding_value_in_name {
                                                format!(
                                                    "{}  {}",
                                                    self.format_primary_value(
                                                        row_size, row_alloc, row_files, pct_parent
                                                    ),
                                                    node.name
                                                )
                                            } else {
                                                node.name.clone()
                                            };
                                        }
                                    }

                                    if has_children {
                                        paint_chevron(
                                            ui.painter(),
                                            chevron_rect.center(),
                                            is_expanded,
                                            if is_selected { TEXT_PRIMARY } else { TEXT_MUTED },
                                        );
                                    }

                                    let is_large_bold = self.options.bold_large_elements
                                        && pct_total >= LARGE_ELEMENT_PCT_THRESHOLD;
                                    let font = if is_large_bold {
                                        font_bold(13.0)
                                    } else {
                                        font_body(13.0)
                                    };

                                    let label_clip = Rect::from_min_max(
                                        Pos2::new(icon_rect.right() + 7.0, name_rect.top()),
                                        Pos2::new(name_rect.right() - 10.0, name_rect.bottom()),
                                    );
                                    if label_clip.width() > 10.0 {
                                        let max_ch = (label_clip.width() / 7.2).floor() as usize;
                                        let fitted = truncate_ellipsis(&label_text, max_ch.max(3));
                                        ui.painter().with_clip_rect(label_clip).text(
                                            Pos2::new(label_clip.left(), label_clip.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            fitted,
                                            font,
                                            if is_large_bold && text_color == TEXT_PRIMARY {
                                                Color32::WHITE
                                            } else {
                                                text_color
                                            },
                                        );
                                    }

                                    // Details Columns (clean, no vertical cage borders)
                                    let mut col_x = name_rect.right();
                                    for &col in &active_cols {
                                        let cw = col.width();
                                        let crect = Rect::from_min_size(
                                            Pos2::new(col_x, row_rect.top()),
                                            Vec2::new(cw, row_h),
                                        );
                                        col_x += cw;

                                        if col == ColumnId::Percent {
                                            let pill_w = (cw - 74.0).max(28.0);
                                            let bar_r = Rect::from_min_size(
                                                Pos2::new(
                                                    crect.left() + 8.0,
                                                    crect.center().y - 3.0,
                                                ),
                                                Vec2::new(pill_w, 6.0),
                                            );
                                            let accent = if pct_parent > 50.0 {
                                                SCARLET_BRIGHT
                                            } else {
                                                CRIMSON_PRIMARY
                                            };
                                            paint_pill_bar(
                                                ui.painter(),
                                                bar_r,
                                                (pct_parent / 100.0) as f32,
                                                accent,
                                            );
                                            ui.painter().text(
                                                Pos2::new(crect.right() - 10.0, crect.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                format_percent(pct_parent),
                                                font_mono(11.5),
                                                if pct_parent >= 15.0 {
                                                    TEXT_PRIMARY
                                                } else {
                                                    TEXT_SECONDARY
                                                },
                                            );
                                            continue;
                                        }

                                        let cell_val = self.format_column_value(
                                            col,
                                            row_node_id,
                                            row_size,
                                            row_alloc,
                                            row_opt,
                                            row_files,
                                            row_folders,
                                            row_mod,
                                        );
                                        let clip = ui
                                            .painter()
                                            .with_clip_rect(crect.shrink2(Vec2::new(8.0, 0.0)));
                                        let (pos, align) = if col.right_aligned() {
                                            (
                                                Pos2::new(crect.right() - 10.0, crect.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                            )
                                        } else {
                                            (
                                                Pos2::new(crect.left() + 8.0, crect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                            )
                                        };
                                        let val_color = if matches!(
                                            col,
                                            ColumnId::Size | ColumnId::Allocated
                                        ) {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_SECONDARY
                                        };
                                        clip.text(
                                            pos,
                                            align,
                                            cell_val,
                                            if col.right_aligned() {
                                                font_mono(12.0)
                                            } else {
                                                font_body(12.0)
                                            },
                                            val_color,
                                        );
                                    }

                                    // Interactions
                                    if resp.clicked() {
                                        let pointer_x = resp
                                            .interact_pointer_pos()
                                            .map(|p| p.x)
                                            .unwrap_or(f32::MAX);
                                        let hit_chevron = has_children
                                            && pointer_x >= chevron_rect.left() - 6.0
                                            && pointer_x <= chevron_rect.right() + 6.0;
                                        match &row.kind {
                                            TreeRowKind::Dir(id) => {
                                                if hit_chevron {
                                                    toggle_dir = Some(*id);
                                                }
                                                clicked_node = Some(*id);
                                            }
                                            TreeRowKind::FilesGroup { parent_dir, .. } => {
                                                toggle_fgroup = Some(*parent_dir);
                                            }
                                            TreeRowKind::File(id) => {
                                                clicked_node = Some(*id);
                                            }
                                        }
                                    }
                                    if resp.double_clicked() {
                                        match &row.kind {
                                            TreeRowKind::Dir(id) => toggle_dir = Some(*id),
                                            TreeRowKind::FilesGroup { parent_dir, .. } => {
                                                toggle_fgroup = Some(*parent_dir);
                                            }
                                            TreeRowKind::File(id) => {
                                                open_explorer_path =
                                                    Some(self.tree.nodes[*id].path.clone());
                                            }
                                        }
                                    }

                                    if let Some(nid) = row_node_id {
                                        let node = &self.tree.nodes[nid];
                                        let node_path = node.path.clone();
                                        let node_name = node.name.clone();
                                        let is_dir = node.is_dir;
                                        resp.context_menu(|ui| {
                                            if ui
                                                .button(self.i18n.t("context.openExplorer"))
                                                .clicked()
                                            {
                                                open_explorer_path = Some(node_path.clone());
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button(self.i18n.t("context.copyPath"))
                                                .clicked()
                                            {
                                                copy_path = Some(
                                                    node_path.to_string_lossy().into_owned(),
                                                );
                                                ui.close_menu();
                                            }
                                            if is_dir {
                                                ui.separator();
                                                if ui
                                                    .button(self.i18n.t("context.scanHere"))
                                                    .clicked()
                                                {
                                                    scan_subfolder = Some(node_path.clone());
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .button(self.i18n.t("context.newFolder"))
                                                    .clicked()
                                                {
                                                    new_folder_at = Some(node_path.clone());
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .button(self.i18n.t("context.expandBranch"))
                                                    .clicked()
                                                {
                                                    expand_branch = Some((nid, true));
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .button(self.i18n.t("context.collapseBranch"))
                                                    .clicked()
                                                {
                                                    expand_branch = Some((nid, false));
                                                    ui.close_menu();
                                                }
                                            }
                                            if self.tree.root_id != Some(nid) {
                                                ui.separator();
                                                if ui
                                                    .button(
                                                        RichText::new(
                                                            self.i18n.t("context.recycle"),
                                                        )
                                                        .color(SCARLET_BRIGHT),
                                                    )
                                                    .clicked()
                                                {
                                                    recycle_req =
                                                        Some((node_path, node_name, row_size));
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                    }
                                }
                            });
                    });
            });

        if let Some(sc) = sort_click {
            self.toggle_sort(sc);
        }
        if let Some(id) = clicked_node {
            self.select_node(id, true);
        }
        if let Some(id) = toggle_dir {
            if !self.expanded_dirs.remove(&id) {
                self.expanded_dirs.insert(id);
            }
        }
        if let Some(pid) = toggle_fgroup {
            if !self.expanded_file_groups.remove(&pid) {
                self.expanded_file_groups.insert(pid);
            }
        }
        if let Some(p) = scan_subfolder {
            self.begin_scan(p);
        }
        if let Some(p) = open_explorer_path {
            open_in_explorer(&p);
        }
        if let Some(txt) = copy_path {
            ui.ctx().copy_text(txt);
            self.set_toast(self.i18n.t("status.copied"));
        }
        if let Some(parent) = new_folder_at {
            self.new_folder_parent = Some(parent);
            self.new_folder_input.clear();
            self.new_folder_error = None;
        }
        if let Some(req) = recycle_req {
            self.recycle_confirm = Some(req);
        }
        if let Some((nid, open)) = expand_branch {
            self.set_branch_expanded(nid, open);
        }
    }

    fn set_branch_expanded(&mut self, root: NodeId, open: bool) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if open {
                self.expanded_dirs.insert(id);
            } else {
                self.expanded_dirs.remove(&id);
            }
            if let Some(node) = self.tree.nodes.get(id) {
                for &c in &node.subdirs {
                    stack.push(c);
                }
            }
        }
    }

    fn format_primary_value(&self, size: u64, alloc: u64, files: u64, pct: f64) -> String {
        match self.display_mode {
            DisplayMode::Size => format_size(size, self.size_unit, self.decimals),
            DisplayMode::Allocated => format_size(alloc, self.size_unit, self.decimals),
            DisplayMode::FileCount => format_count(files),
            DisplayMode::Percent => format_percent(pct),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn format_column_value(
        &self,
        col: ColumnId,
        node_id: Option<NodeId>,
        size: u64,
        alloc: u64,
        optical: u64,
        files: u64,
        folders: u64,
        modified: i64,
    ) -> String {
        let node = node_id.and_then(|id| self.tree.nodes.get(id));
        match col {
            ColumnId::Size => format_size(size, self.size_unit, self.decimals),
            ColumnId::Allocated => format_size(alloc, self.size_unit, self.decimals),
            ColumnId::Files => format_count(files),
            ColumnId::Folders => format_count(folders),
            ColumnId::Percent => String::new(),
            ColumnId::Modified => format_timestamp(modified, self.options.show_time_in_dates),
            ColumnId::Accessed => node
                .map(|n| format_timestamp(n.accessed, self.options.show_time_in_dates))
                .unwrap_or_else(|| "-".to_owned()),
            ColumnId::Created => node
                .map(|n| format_timestamp(n.created, self.options.show_time_in_dates))
                .unwrap_or_else(|| "-".to_owned()),
            ColumnId::Compression => format!("{:.0}%", comp_pct(size, alloc)),
            ColumnId::Attributes => node
                .map(|n| n.attr_string.clone())
                .unwrap_or_else(|| "-".to_owned()),
            ColumnId::FileType => node
                .map(|n| n.file_type.clone())
                .unwrap_or_else(|| "Files".to_owned()),
            ColumnId::AvgSize => format_size(avg_size(size, files), self.size_unit, self.decimals),
            ColumnId::DirLevel => node
                .map(|n| n.depth.to_string())
                .unwrap_or_else(|| "-".to_owned()),
            ColumnId::PathLen => node
                .map(|n| n.path.as_os_str().len().to_string())
                .unwrap_or_else(|| "-".to_owned()),
            ColumnId::Optical => format_size(optical, self.size_unit, self.decimals),
            ColumnId::FullPath => node
                .map(|n| n.path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ColumnId::ContainingPath => node
                .and_then(|n| n.path.parent())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ColumnId::Owner => node
                .map(|n| {
                    if n.owner.is_empty() {
                        "-".to_owned()
                    } else {
                        n.owner.clone()
                    }
                })
                .unwrap_or_else(|| "-".to_owned()),
        }
    }

    fn render_top_files_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.t("analytics.topFilesTitle").to_uppercase())
                    .font(font_display(17.5))
                    .color(TEXT_PRIMARY),
            );
        });
        ui.add_space(12.0);

        if self.analytics.top_files.is_empty() {
            ui.vertical(|ui| {
                ui.label(RichText::new(self.i18n.t("analytics.topFilesEmpty")).color(TEXT_MUTED));
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(self.i18n.t("nav.scan"))
                                .font(font_bold(12.5))
                                .color(INK_ON_RED),
                        )
                        .fill(CRIMSON_PRIMARY),
                    )
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.begin_scan(dir);
                    }
                }
            });
            return;
        }

        let use_alloc = self.display_mode == DisplayMode::Allocated;
        let max_sz = self
            .analytics
            .top_files
            .first()
            .map(|f| if use_alloc { f.allocated } else { f.size })
            .unwrap_or(1)
            .max(1);
        let mut open_p: Option<PathBuf> = None;
        let mut recycle_req: Option<(PathBuf, String, u64)> = None;

        egui::Frame::none()
            .fill(BG_PANEL)
            .rounding(Rounding::same(4.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let total_w = ui.available_width();
                    let rank_w = 44.0;
                    let size_w = 96.0;
                    let bar_w = 120.0;
                    let rem = (total_w - rank_w - size_w - bar_w - 36.0).max(200.0);
                    let name_w = (rem * 0.40).clamp(160.0, 300.0);

                    for (rank, entry) in self.analytics.top_files.iter().enumerate() {
                        let shown_sz = if use_alloc {
                            entry.allocated
                        } else {
                            entry.size
                        };
                        let ratio = (shown_sz as f64 / max_sz as f64) as f32;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(total_w, 34.0),
                            Sense::click(),
                        );
                        let bg = if resp.hovered() {
                            BG_HOVER
                        } else if rank % 2 == 1 {
                            BG_ROW_ALT
                        } else {
                            BG_PANEL
                        };
                        ui.painter().rect_filled(rect, Rounding::ZERO, bg);
                        ui.painter().line_segment(
                            [
                                Pos2::new(rect.left() + 10.0, rect.bottom()),
                                Pos2::new(rect.right() - 10.0, rect.bottom()),
                            ],
                            Stroke::new(0.5_f32, Color32::from_rgba_unmultiplied(46, 32, 38, 110)),
                        );

                        let cy = rect.center().y;

                        // Rank (blood-lang.org Red Ink Stamp for Top 3!)
                        let rank_txt = format!("#{:02}", rank + 1);
                        if rank < 3 {
                            let sr = Rect::from_min_size(
                                Pos2::new(rect.left() + 10.0, cy - 8.5),
                                Vec2::new(30.0, 17.0),
                            );
                            paint_ink_stamp(ui.painter(), sr, &rank_txt, 10.5);
                        } else {
                            ui.painter().text(
                                Pos2::new(rect.left() + 14.0, cy),
                                egui::Align2::LEFT_CENTER,
                                rank_txt,
                                font_mono(11.5),
                                TEXT_MUTED,
                            );
                        }

                        // File Icon + Clipped Filename (zero overlap!)
                        let icon_r = Rect::from_min_size(
                            Pos2::new(rect.left() + rank_w + 4.0, cy - 7.0),
                            Vec2::new(15.0, 14.0),
                        );
                        paint_file_icon(
                            ui.painter(),
                            icon_r,
                            category_color(&entry.extension, 0),
                        );

                        let name_clip = Rect::from_min_max(
                            Pos2::new(icon_r.right() + 8.0, rect.top()),
                            Pos2::new(rect.left() + rank_w + name_w, rect.bottom()),
                        );
                        let max_name_ch = (name_clip.width() / 7.2).floor() as usize;
                        ui.painter().with_clip_rect(name_clip).text(
                            Pos2::new(name_clip.left(), cy),
                            egui::Align2::LEFT_CENTER,
                            truncate_ellipsis(&entry.name, max_name_ch.max(4)),
                            if rank < 5 { font_bold(13.0) } else { font_body(13.0) },
                            TEXT_PRIMARY,
                        );

                        // Clipped Parent Path
                        let path_left = rect.left() + rank_w + name_w + 12.0;
                        let path_right = rect.right() - size_w - bar_w - 20.0;
                        if path_right > path_left + 40.0 {
                            let path_clip = Rect::from_min_max(
                                Pos2::new(path_left, rect.top()),
                                Pos2::new(path_right, rect.bottom()),
                            );
                            let parent_str = entry
                                .path
                                .parent()
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            let max_p_ch = (path_clip.width() / 6.4).floor() as usize;
                            ui.painter().with_clip_rect(path_clip).text(
                                Pos2::new(path_clip.left(), cy),
                                egui::Align2::LEFT_CENTER,
                                truncate_ellipsis(&parent_str, max_p_ch.max(6)),
                                font_body(11.5),
                                TEXT_MUTED,
                            );
                        }

                        // Right-aligned Size
                        ui.painter().text(
                            Pos2::new(rect.right() - bar_w - 24.0, cy),
                            egui::Align2::RIGHT_CENTER,
                            format_size(shown_sz, self.size_unit, self.decimals),
                            font_mono(12.0),
                            if rank < 3 { SCARLET_BRIGHT } else { TEXT_PRIMARY },
                        );

                        // Clean Pill Bar
                        let bar_r = Rect::from_min_size(
                            Pos2::new(rect.right() - bar_w - 10.0, cy - 3.5),
                            Vec2::new(bar_w - 4.0, 7.0),
                        );
                        paint_pill_bar(
                            ui.painter(),
                            bar_r,
                            ratio,
                            if rank < 3 {
                                SCARLET_BRIGHT
                            } else {
                                CRIMSON_PRIMARY
                            },
                        );

                        if resp.double_clicked() {
                            open_p = Some(entry.path.clone());
                        }
                        resp.context_menu(|ui| {
                            if ui.button(self.i18n.t("context.openExplorer")).clicked() {
                                open_p = Some(entry.path.clone());
                                ui.close_menu();
                            }
                            if ui
                                .button(
                                    RichText::new(self.i18n.t("context.recycle"))
                                        .color(SCARLET_BRIGHT),
                                )
                                .clicked()
                            {
                                recycle_req =
                                    Some((entry.path.clone(), entry.name.clone(), entry.size));
                                ui.close_menu();
                            }
                        });
                    }
                });
            });

        if let Some(p) = open_p {
            open_in_explorer(&p);
        }
        if let Some(r) = recycle_req {
            self.recycle_confirm = Some(r);
        }
    }

    fn render_file_types_tab(&self, ui: &mut Ui) {
        ui.label(
            RichText::new(self.i18n.t("analytics.fileTypesTitle"))
                .font(font_bold(17.0))
                .color(TEXT_PRIMARY),
        );
        ui.add_space(10.0);

        let max_sz = self
            .analytics
            .file_types
            .first()
            .map(|t| t.total_size)
            .unwrap_or(1)
            .max(1);

        egui::Frame::none()
            .fill(BG_PANEL)
            .rounding(Rounding::same(4.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let w = ui.available_width();
                    for (idx, stat) in self.analytics.file_types.iter().take(120).enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::hover());
                        let bg = if resp.hovered() {
                            BG_HOVER
                        } else if idx % 2 == 1 {
                            BG_ROW_ALT
                        } else {
                            BG_PANEL
                        };
                        ui.painter().rect_filled(rect, Rounding::ZERO, bg);

                        let ext_label = if stat.extension.is_empty() {
                            self.i18n.t("analytics.fileTypesOther")
                        } else {
                            stat.extension.clone()
                        };
                        let cy = rect.center().y;
                        let bare_ext = stat.extension.trim_start_matches('.');
                        let color = category_color(bare_ext, 0);
                        ui.painter()
                            .circle_filled(Pos2::new(rect.left() + 18.0, cy), 4.5, color);

                        ui.painter().text(
                            Pos2::new(rect.left() + 34.0, cy),
                            egui::Align2::LEFT_CENTER,
                            truncate_ellipsis(&ext_label, 14),
                            font_mono(12.5),
                            TEXT_PRIMARY,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 225.0, cy),
                            egui::Align2::RIGHT_CENTER,
                            format_size(stat.total_size, self.size_unit, self.decimals),
                            font_mono(12.0),
                            if idx < 3 { SCARLET_BRIGHT } else { TEXT_PRIMARY },
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 295.0, cy),
                            egui::Align2::RIGHT_CENTER,
                            format_percent(stat.share_pct),
                            font_mono(11.5),
                            TEXT_SECONDARY,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 320.0, cy),
                            egui::Align2::LEFT_CENTER,
                            self.i18n.tf(
                                "analytics.filesUnit",
                                &[("count", &format_count(stat.file_count))],
                            ),
                            font_body(11.5),
                            TEXT_MUTED,
                        );

                        let bar_area = Rect::from_min_max(
                            Pos2::new(rect.left() + 430.0, cy - 3.5),
                            Pos2::new(rect.right() - 16.0, cy + 3.5),
                        );
                        if bar_area.width() > 36.0 {
                            paint_pill_bar(
                                ui.painter(),
                                bar_area,
                                (stat.total_size as f64 / max_sz as f64) as f32,
                                color,
                            );
                        }
                    }
                });
            });
    }

    fn render_duplicates_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.i18n.t("analytics.duplicatesTitle"))
                    .font(font_bold(17.0))
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(12.0);
            let run_btn = egui::Button::new(
                RichText::new(self.i18n.t("analytics.duplicatesRun"))
                    .font(font_bold(12.5))
                    .color(Color32::WHITE),
            )
            .fill(CRIMSON_PRIMARY)
            .stroke(Stroke::new(1.0_f32, SCARLET_BRIGHT))
            .rounding(Rounding::same(4.0));
            if ui.add_enabled(!self.dup_scanning, run_btn).clicked() {
                self.dup_scanning = true;
                self.dup_rx = Some(start_duplicate_scan(&self.tree, &self.metrics));
            }
            if self.dup_scanning {
                ui.spinner();
                ui.label(
                    RichText::new(self.i18n.t("analytics.duplicatesScanning"))
                        .color(SCARLET_BRIGHT),
                );
            }
        });
        ui.add_space(10.0);

        let Some(report) = self.dup_report.clone() else {
            ui.label(RichText::new(self.i18n.t("analytics.duplicatesEmpty")).color(TEXT_MUTED));
            return;
        };

        if report.groups.is_empty() {
            ui.label(
                RichText::new(self.i18n.t("analytics.duplicatesNone")).color(TEXT_SECONDARY),
            );
            return;
        }

        ui.label(
            RichText::new(self.i18n.tf(
                "analytics.duplicatesSummary",
                &[
                    ("groups", &format_count(report.groups.len() as u64)),
                    (
                        "wasted",
                        &format_size(report.total_wasted, self.size_unit, self.decimals),
                    ),
                ],
            ))
            .font(font_bold(13.0))
            .color(SCARLET_BRIGHT),
        );
        ui.add_space(8.0);

        let mut open_p: Option<PathBuf> = None;
        let mut recycle_req: Option<(PathBuf, String, u64)> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for grp in &report.groups {
                egui::Frame::none()
                    .fill(BG_PANEL)
                    .inner_margin(egui::Margin::same(12.0))
                    .rounding(Rounding::same(4.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("SHA-256: {}…", grp.sha256_short))
                                    .font(font_mono(12.0))
                                    .color(SCARLET_BRIGHT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} × {}  ({} reclaimable)",
                                    format_size(grp.file_size, self.size_unit, self.decimals),
                                    grp.paths.len(),
                                    format_size(grp.wasted_bytes(), self.size_unit, self.decimals),
                                ))
                                .font(font_mono(11.5))
                                .color(TEXT_SECONDARY),
                            );
                        });
                        ui.add_space(4.0);
                        for p in &grp.paths {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(p.to_string_lossy().as_ref())
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                );
                                if ui
                                    .small_button(self.i18n.t("context.openExplorer"))
                                    .clicked()
                                {
                                    open_p = Some(p.clone());
                                }
                                if ui
                                    .small_button(
                                        RichText::new(self.i18n.t("context.recycle"))
                                            .color(SCARLET_BRIGHT),
                                    )
                                    .clicked()
                                {
                                    let name = p
                                        .file_name()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    recycle_req = Some((p.clone(), name, grp.file_size));
                                }
                            });
                        }
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(p) = open_p {
            open_in_explorer(&p);
        }
        if let Some(r) = recycle_req {
            self.recycle_confirm = Some(r);
        }
    }

    fn render_age_tab(&self, ui: &mut Ui) {
        ui.label(
            RichText::new(self.i18n.t("analytics.ageTitle"))
                .font(font_bold(17.0))
                .color(TEXT_PRIMARY),
        );
        ui.add_space(12.0);

        let max_sz = self
            .analytics
            .age_buckets
            .iter()
            .map(|b| b.total_size)
            .max()
            .unwrap_or(1)
            .max(1);

        for bucket in &self.analytics.age_buckets {
            egui::Frame::none()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::same(14.0))
                .rounding(Rounding::same(4.0))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new(self.i18n.t(bucket.kind.i18n_key()))
                                .font(font_bold(13.5))
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_percent(bucket.share_pct))
                                    .font(font_mono(12.5))
                                    .color(SCARLET_BRIGHT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{}  ·  {}",
                                    format_size(bucket.total_size, self.size_unit, self.decimals),
                                    self.i18n.tf(
                                        "analytics.filesUnit",
                                        &[("count", &format_count(bucket.file_count))]
                                    )
                                ))
                                .font(font_mono(12.0))
                                .color(TEXT_SECONDARY),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    let (bar_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 8.0),
                        Sense::hover(),
                    );
                    paint_pill_bar(
                        ui.painter(),
                        bar_rect,
                        (bucket.total_size as f64 / max_sz as f64) as f32,
                        CRIMSON_PRIMARY,
                    );
                });
            ui.add_space(8.0);
        }
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        // Unified Clean Settings Modal
        if self.settings_modal_open {
            let mut open = self.settings_modal_open;
            let mut trigger_admin = false;
            let mut export_fmt: Option<&'static str> = None;

            egui::Window::new(self.i18n.t("settings.title"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(470.0, 500.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        // Section 1: Interface Mode & Language
                        ui.label(
                            RichText::new(self.i18n.t("settings.interfaceSection").to_uppercase())
                                .font(font_bold(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        egui::Frame::none()
                            .fill(BG_PANEL)
                            .rounding(Rounding::same(4.0))
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_max_width(365.0);
                                        ui.label(
                                            RichText::new(self.i18n.t("settings.advancedMode"))
                                                .font(font_bold(13.5))
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(self.i18n.t("settings.advancedHint"))
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        toggle_switch(ui, &mut self.advanced_mode);
                                    });
                                });

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);

                                // Language Selector: Auto (System) | English | Deutsch
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(self.i18n.t("settings.language"))
                                            .size(13.0)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let pref = self.i18n.preference();
                                        let auto_lbl = self.i18n.tf(
                                            "settings.languageAuto",
                                            &[("lang", self.i18n.detected_locale().full_label())],
                                        );
                                        for (p, lbl) in [
                                            (LanguagePreference::De, "Deutsch".to_owned()),
                                            (LanguagePreference::En, "English".to_owned()),
                                            (LanguagePreference::Auto, auto_lbl),
                                        ] {
                                            let active = pref == p;
                                            let btn = egui::Button::new(
                                                RichText::new(lbl).size(12.0).color(if active {
                                                    TEXT_PRIMARY
                                                } else {
                                                    TEXT_SECONDARY
                                                }),
                                            )
                                            .fill(if active { BG_SELECTED } else { BG_ELEVATED })
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if active {
                                                    BORDER_ACCENT
                                                } else {
                                                    BORDER_SUBTLE
                                                },
                                            ))
                                            .rounding(Rounding::same(4.0));
                                            if ui.add(btn).clicked() {
                                                self.i18n.set_preference(p);
                                            }
                                        }
                                    });
                                });
                            });

                        ui.add_space(14.0);

                        // Section 2: Display & Scanning
                        ui.label(
                            RichText::new(self.i18n.t("settings.displaySection").to_uppercase())
                                .font(font_bold(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        egui::Frame::none()
                            .fill(BG_PANEL)
                            .rounding(Rounding::same(4.0))
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.checkbox(
                                    &mut self.options.spacious_density,
                                    self.i18n.t("options.touchMode"),
                                );
                                ui.checkbox(
                                    &mut self.options.show_size_bars,
                                    self.i18n.t("options.sizeBars"),
                                );
                                ui.checkbox(
                                    &mut self.options.highlight_compressed,
                                    self.i18n.t("options.compressedBlue"),
                                );
                                ui.checkbox(
                                    &mut self.options.bold_large_elements,
                                    self.i18n.t("options.largeBold"),
                                );
                                ui.checkbox(
                                    &mut self.options.show_files_in_tree,
                                    self.i18n.t("options.showFiles"),
                                );
                                if self.advanced_mode {
                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                    ui.checkbox(
                                        &mut self.options.expand_files_groups,
                                        self.i18n.t("options.expandFiles"),
                                    );
                                    ui.checkbox(
                                        &mut self.options.preceding_value_in_name,
                                        self.i18n.t("options.precedingValue"),
                                    );
                                    ui.checkbox(
                                        &mut self.options.show_time_in_dates,
                                        self.i18n.t("options.showTime"),
                                    );
                                    ui.checkbox(
                                        &mut self.options.show_errors_after_scan,
                                        self.i18n.t("options.showErrorsAfter"),
                                    );
                                    ui.checkbox(
                                        &mut self.options.single_thread_scan,
                                        self.i18n.t("options.singleThread"),
                                    );
                                }
                            });

                        ui.add_space(14.0);

                        // Section 3: System, Export & About
                        ui.label(
                            RichText::new(self.i18n.t("settings.systemSection").to_uppercase())
                                .font(font_bold(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        egui::Frame::none()
                            .fill(BG_PANEL)
                            .rounding(Rounding::same(4.0))
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(self.i18n.t("export.html")).clicked() {
                                        export_fmt = Some("html");
                                    }
                                    if ui.button(self.i18n.t("export.csv")).clicked() {
                                        export_fmt = Some("csv");
                                    }
                                    if ui.button(self.i18n.t("export.json")).clicked() {
                                        export_fmt = Some("json");
                                    }
                                    if ui.button(self.i18n.t("export.markdown")).clicked() {
                                        export_fmt = Some("md");
                                    }
                                });

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    if ui.button(self.i18n.t("nav.newInstance")).clicked() {
                                        spawn_new_instance();
                                    }
                                    #[cfg(windows)]
                                    if self.is_admin {
                                        ui.label(
                                            RichText::new(self.i18n.t("admin.elevatedNote"))
                                                .size(12.0)
                                                .color(SCARLET_BRIGHT),
                                        );
                                    } else if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(self.i18n.t("nav.runAdmin"))
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .fill(BLOOD_DEEP)
                                            .stroke(Stroke::new(1.0_f32, BORDER_ACCENT)),
                                        )
                                        .clicked()
                                    {
                                        trigger_admin = true;
                                    }
                                });

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} {} · {}",
                                        self.i18n.t("app.name"),
                                        self.i18n.t("app.version"),
                                        self.i18n.t("dialogs.aboutBody")
                                    ))
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                                );
                            });
                    });
                });

            self.settings_modal_open = open;
            if let Some(fmt) = export_fmt {
                self.trigger_export(fmt);
            }
            if trigger_admin {
                self.trigger_admin_relaunch(ctx);
            }
        }

        // Proactive Administrator Elevation Prompt Modal
        if self.admin_prompt_open {
            let denied = self.tree.access_denied_count();
            let mut close = false;
            let mut relaunch = false;
            let mut open_errs = false;

            egui::Window::new(self.i18n.t("admin.promptTitle"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(430.0, 175.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let (s_rect, _) =
                            ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::hover());
                        paint_glyph(ui.painter(), s_rect, NavGlyph::Shield, SCARLET_BRIGHT);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(self.i18n.tp("admin.promptBody", denied))
                                .size(13.0)
                                .color(TEXT_PRIMARY),
                        );
                    });

                    ui.add_space(12.0);
                    ui.checkbox(
                        &mut self.admin_prompt_suppressed,
                        self.i18n.t("admin.dontAskSession"),
                    );
                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        let cta = egui::Button::new(
                            RichText::new(self.i18n.t("admin.restartNow"))
                                .font(font_bold(12.5))
                                .color(Color32::WHITE),
                        )
                        .fill(CRIMSON_PRIMARY)
                        .stroke(Stroke::new(1.0_f32, SCARLET_BRIGHT))
                        .rounding(Rounding::same(4.0));
                        if ui.add(cta).clicked() {
                            relaunch = true;
                            close = true;
                        }
                        if ui.button(self.i18n.t("admin.viewErrors")).clicked() {
                            open_errs = true;
                            close = true;
                        }
                        if ui.button(self.i18n.t("admin.continueLimited")).clicked() {
                            close = true;
                        }
                    });
                });

            if close {
                self.admin_prompt_open = false;
            }
            if open_errs {
                self.errors_modal_open = true;
            }
            if relaunch {
                self.trigger_admin_relaunch(ctx);
            }
        }

        // Safe Recycle Bin Confirmation
        if let Some((path, name, size)) = self.recycle_confirm.clone() {
            let mut close = false;
            egui::Window::new(self.i18n.t("dialogs.confirmRecycleTitle"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(self.i18n.tf(
                        "dialogs.confirmRecycleBody",
                        &[
                            ("name", &name),
                            ("size", &format_size(size, self.size_unit, self.decimals)),
                        ],
                    ));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(path.to_string_lossy().as_ref())
                            .small()
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let confirm = egui::Button::new(
                            RichText::new(self.i18n.t("dialogs.confirm")).color(Color32::WHITE),
                        )
                        .fill(CRIMSON_PRIMARY)
                        .stroke(Stroke::new(1.0_f32, SCARLET_BRIGHT));
                        if ui.add(confirm).clicked() {
                            match trash::delete(&path) {
                                Ok(_) => {
                                    self.set_toast(self.i18n.t("status.recycled"));
                                    self.begin_scan(self.tree.root_path.clone());
                                }
                                Err(e) => {
                                    self.set_toast(format!("Error: {e}"));
                                }
                            }
                            close = true;
                        }
                        if ui.button(self.i18n.t("dialogs.cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.recycle_confirm = None;
            }
        }

        // Create New Folder Modal
        if let Some(parent) = self.new_folder_parent.clone() {
            let mut close = false;
            egui::Window::new(self.i18n.t("dialogs.newFolderTitle"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(self.i18n.tf(
                        "dialogs.newFolderPrompt",
                        &[("parent", &parent.to_string_lossy())],
                    ));
                    ui.text_edit_singleline(&mut self.new_folder_input);
                    if let Some(err) = &self.new_folder_error {
                        ui.label(RichText::new(err).small().color(AMBER_WARN));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(self.i18n.t("dialogs.create")).clicked() {
                            match validate_folder_name(&self.new_folder_input) {
                                Ok(_) => {
                                    let target = parent.join(self.new_folder_input.trim());
                                    match std::fs::create_dir(&target) {
                                        Ok(_) => {
                                            self.set_toast(self.i18n.t("status.folderCreated"));
                                            self.begin_scan(self.tree.root_path.clone());
                                            close = true;
                                        }
                                        Err(e) => {
                                            self.new_folder_error = Some(e.to_string());
                                        }
                                    }
                                }
                                Err(_) => {
                                    self.new_folder_error =
                                        Some(self.i18n.t("dialogs.newFolderInvalid"));
                                }
                            }
                        }
                        if ui.button(self.i18n.t("dialogs.cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.new_folder_parent = None;
            }
        }

        // Scan Errors Viewer (with direct Restart as Admin action!)
        if self.errors_modal_open {
            let mut open = self.errors_modal_open;
            let mut relaunch = false;
            egui::Window::new(self.i18n.t("dialogs.errorsTitle"))
                .open(&mut open)
                .default_size([580.0, 360.0])
                .show(ctx, |ui| {
                    if self.tree.access_denied_count() > 0 && !self.is_admin {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(
                                    self.i18n
                                        .tp("admin.bannerText", self.tree.access_denied_count()),
                                )
                                .small()
                                .color(AMBER_WARN),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(self.i18n.t("admin.restartNow"))
                                            .color(Color32::WHITE),
                                    )
                                    .fill(CRIMSON_PRIMARY),
                                )
                                .clicked()
                            {
                                relaunch = true;
                            }
                        });
                        ui.separator();
                    }

                    if self.tree.errors.is_empty() {
                        ui.label(self.i18n.t("dialogs.noErrors"));
                    } else {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for err in &self.tree.errors {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(err.path.to_string_lossy().as_ref())
                                            .font(font_mono(11.5))
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.label(
                                        RichText::new(&err.message)
                                            .small()
                                            .color(if err.is_access_denied {
                                                SCARLET_BRIGHT
                                            } else {
                                                AMBER_WARN
                                            }),
                                    );
                                });
                            }
                        });
                    }
                });
            self.errors_modal_open = open;
            if relaunch {
                self.trigger_admin_relaunch(ctx);
            }
        }
    }

    fn trigger_export(&mut self, fmt: &str) {
        let (ext, default_name) = match fmt {
            "csv" => ("csv", "crimsontree-report.csv"),
            "json" => ("json", "crimsontree-report.json"),
            "md" => ("md", "crimsontree-report.md"),
            _ => ("html", "crimsontree-report.html"),
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };

        let res = match fmt {
            "csv" => export_csv(&path, &self.tree, &self.metrics),
            "json" => export_json(&path, &self.tree, &self.metrics),
            "md" => export_markdown(
                &path,
                &self.tree,
                &self.metrics,
                self.size_unit,
                self.decimals,
            ),
            _ => export_html(
                &path,
                &self.tree,
                &self.metrics,
                self.size_unit,
                self.decimals,
            ),
        };
        match res {
            Ok(_) => self.set_toast(
                self.i18n
                    .tf("export.saved", &[("path", &path.to_string_lossy())]),
            ),
            Err(e) => self.set_toast(self.i18n.tf("export.failed", &[("error", &e)])),
        }
    }
}

impl eframe::App for CrimsonTreeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.theme_applied_spacious != Some(self.options.spacious_density) {
            apply_blood_theme(ctx, self.options.spacious_density);
            self.theme_applied_spacious = Some(self.options.spacious_density);
        }

        self.handle_shortcuts(ctx);
        self.poll_background(ctx);
        self.handle_screenshot_lifecycle(ctx);

        self.render_sidebar(ctx);
        self.render_status_bar(ctx);
        self.render_workspace_header(ctx);
        self.render_filter_drawer(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_VOID)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                self.render_admin_banner(ui, ctx);
                match self.active_tab {
                    ActiveTab::Explorer => self.render_explorer_tab(ui),
                    ActiveTab::TopFiles => self.render_top_files_tab(ui),
                    ActiveTab::FileTypes => self.render_file_types_tab(ui),
                    ActiveTab::Duplicates => self.render_duplicates_tab(ui),
                    ActiveTab::Age => self.render_age_tab(ui),
                }
            });

        self.render_modals(ctx);
    }
}

fn sidebar_nav_item(ui: &mut Ui, label: &str, glyph: NavGlyph, active: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let bg = if active {
        BG_ELEVATED
    } else if resp.hovered() {
        BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            Rounding::same(4.0),
            Stroke::new(1.0_f32, BORDER_STRONG),
        );
        // Signature crimson accent dot on active nav item
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            3.0,
            CRIMSON_PRIMARY,
        );
    }

    let icon_r = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.center().y - 8.0),
        Vec2::new(15.0, 15.0),
    );
    paint_glyph(
        ui.painter(),
        icon_r,
        glyph,
        if active { CRIMSON_PRIMARY } else { TEXT_MUTED },
    );
    ui.painter().text(
        Pos2::new(icon_r.right() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        if active { font_bold(13.0) } else { font_body(13.0) },
        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );
    ui.add_space(2.0);
    resp.clicked()
}

fn icon_button(ui: &mut Ui, glyph: NavGlyph, enabled: bool, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(30.0, 30.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, Rounding::same(4.0), BG_HOVER);
    }
    let icon_r = Rect::from_center_size(rect.center(), Vec2::new(15.0, 15.0));
    paint_glyph(
        ui.painter(),
        icon_r,
        glyph,
        if !enabled {
            TEXT_MUTED
        } else if resp.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        },
    );
    resp.on_hover_text(tooltip).clicked() && enabled
}

fn build_breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut acc = PathBuf::new();
    for comp in path.components() {
        acc.push(comp);
        let raw = comp.as_os_str().to_string_lossy();
        let label = raw.trim_end_matches('\\').to_owned();
        if !label.is_empty() {
            out.push((label, acc.clone()));
        }
    }
    if out.is_empty() {
        out.push((path.to_string_lossy().into_owned(), path.to_path_buf()));
    }
    out
}

fn header_cell(
    ui: &mut Ui,
    width: f32,
    label: &str,
    right_aligned: bool,
    active: bool,
    descending: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
    }
    let arrow = if active {
        if descending {
            " ↓"
        } else {
            " ↑"
        }
    } else {
        ""
    };
    let text = format!("{label}{arrow}");
    let (pos, align) = if right_aligned {
        (
            Pos2::new(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
        )
    } else {
        (
            Pos2::new(rect.left() + 14.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
        )
    };
    ui.painter().with_clip_rect(rect).text(
        pos,
        align,
        text,
        font_mono(11.0),
        if active { SCARLET_BRIGHT } else { TEXT_MUTED },
    );
    resp.clicked()
}

fn comp_pct(size: u64, alloc: u64) -> f64 {
    if size > 0 && alloc < size {
        ((size - alloc) as f64 / size as f64) * 100.0
    } else {
        0.0
    }
}

fn avg_size(size: u64, files: u64) -> u64 {
    if files == 0 {
        0
    } else {
        size / files
    }
}

/// Normalizes a Windows path for Shell/Explorer APIs (strips `\\?\` verbatim prefix, uses `\`).
#[cfg(windows)]
fn normalize_windows_path(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::fs::canonicalize(path)
            .or_else(|_| std::env::current_dir().map(|cwd| cwd.join(path)))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let s = abs.to_string_lossy().replace('/', "\\");
    let stripped = if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        s
    };
    // Keep trailing backslash only for drive roots (e.g. "C:\")
    let trimmed = if stripped.len() > 3 {
        stripped.trim_end_matches('\\').to_owned()
    } else {
        stripped
    };
    PathBuf::from(trimmed)
}

/// Safely reveals a path in the native file manager without shell interpolation or quoting bugs.
fn open_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows_sys::Win32::UI::Shell::{
            ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
        };

        let target = normalize_windows_path(path);
        let wide: Vec<u16> = target
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();

        if target.is_dir() {
            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let res = unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    wide.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                )
            };
            if (res as isize) > 32 {
                return;
            }
            let raw_arg = quote_win_arg(&target);
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(raw_arg)
                .spawn();
            return;
        }

        // For files: use Shell PIDL API so spaces, commas, &, and Unicode always select the exact item.
        let opened_native = unsafe {
            let hr_com = CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            let pidl = ILCreateFromPathW(wide.as_ptr());
            let ok = if !pidl.is_null() {
                let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
                ILFree(pidl);
                hr >= 0
            } else {
                false
            };
            if hr_com >= 0 {
                CoUninitialize();
            }
            ok
        };

        if !opened_native {
            // Fallback using raw_arg so Rust does not wrap `/select,...` inside outer quotes.
            let safe_path = target.to_string_lossy().replace('"', "");
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{safe_path}\""))
                .spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

#[cfg(all(test, windows))]
mod windows_path_tests {
    use super::*;

    #[test]
    fn normalizes_verbatim_and_mixed_slash_paths() {
        assert_eq!(
            normalize_windows_path(Path::new(r"\\?\C:\Program Files\My App\file.bin")),
            PathBuf::from(r"C:\Program Files\My App\file.bin")
        );
        assert_eq!(
            normalize_windows_path(Path::new(r"\\?\UNC\server\share\data.csv")),
            PathBuf::from(r"\\server\share\data.csv")
        );
        assert_eq!(
            normalize_windows_path(Path::new("C:/Users/Test/Video, 1.mp4")),
            PathBuf::from(r"C:\Users\Test\Video, 1.mp4")
        );
        assert_eq!(
            normalize_windows_path(Path::new(r"C:\")),
            PathBuf::from(r"C:\")
        );
    }
}

fn spawn_new_instance() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

#[cfg(windows)]
fn quote_win_arg(p: &Path) -> String {
    let raw = p.to_string_lossy().replace('"', "");
    format!("\"{raw}\"")
}

#[cfg(windows)]
fn relaunch_as_admin(target_path: Option<&Path>) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    if let Ok(exe) = std::env::current_exe() {
        let op: Vec<u16> = "runas\0".encode_utf16().collect();
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let params: Option<Vec<u16>> = target_path.map(|p| {
            let quoted = quote_win_arg(p);
            quoted.encode_utf16().chain(Some(0)).collect()
        });
        let params_ptr = params
            .as_ref()
            .map(|v| v.as_ptr())
            .unwrap_or(std::ptr::null());
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params_ptr,
                std::ptr::null(),
                1,
            )
        };
        return (res as isize) > 32;
    }
    false
}
