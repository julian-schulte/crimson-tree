use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Rounding, Sense,
    Stroke, Style, Ui, Vec2, Visuals,
};
use std::sync::Arc;

// blood-lang.org Inspired Editorial Ink & Arterial Crimson System
// 3-Color Discipline: Pure Ink-Black Ground + Paper-Ink Neutrals + Precision Blood Red (#DC1F3A)
pub const BG_VOID: Color32 = Color32::from_rgb(10, 10, 10);           // #0A0A0A (--bs-ground)
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(13, 13, 13);        // #0D0D0D
pub const BG_PANEL: Color32 = Color32::from_rgb(15, 15, 15);          // #0F0F0F
pub const BG_ELEVATED: Color32 = Color32::from_rgb(20, 20, 20);       // #141414
pub const BG_INPUT: Color32 = Color32::from_rgb(14, 14, 14);          // #0E0E0E
pub const BG_HOVER: Color32 = Color32::from_rgb(28, 26, 25);          // #1C1A19
pub const BG_SELECTED: Color32 = Color32::from_rgb(34, 18, 21);       // #221215
pub const BG_ROW_ALT: Color32 = Color32::from_rgb(18, 18, 18);        // #121212

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(35, 33, 30);     // #23211E (warm ink hairline)
pub const BORDER_STRONG: Color32 = Color32::from_rgb(56, 53, 49);     // #383531
pub const BORDER_ACCENT: Color32 = Color32::from_rgb(220, 31, 58);    // #DC1F3A (--bs-red)

pub const CRIMSON_PRIMARY: Color32 = Color32::from_rgb(220, 31, 58);  // #DC1F3A (--bs-red)
pub const SCARLET_BRIGHT: Color32 = Color32::from_rgb(244, 71, 95);   // #F4475F (--bs-kick-ink)
pub const BLOOD_DEEP: Color32 = Color32::from_rgb(104, 17, 31);       // #68111F
pub const BLOOD_TINT: Color32 = Color32::from_rgb(30, 14, 17);        // #1E0E11
pub const INK_ON_RED: Color32 = Color32::from_rgb(9, 9, 9);           // #090909 (blood-lang stamp ink)

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 242);   // #F2F2F2 (--bs-head-ink)
pub const TEXT_BODY: Color32 = Color32::from_rgb(227, 225, 221);      // #E3E1DD (warm paper ink)
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(162, 162, 162); // #A2A2A2 (--bs-ink-2)
pub const TEXT_MUTED: Color32 = Color32::from_rgb(120, 118, 115);     // #787673 (WCAG AA on #0A0A0A)

pub const AMBER_WARN: Color32 = Color32::from_rgb(240, 168, 66);      // #F0A842
pub const ICE_COMPRESSED: Color32 = Color32::from_rgb(120, 188, 255); // #78BCFF
pub const ICE_PARTIAL: Color32 = Color32::from_rgb(92, 148, 212);     // #5C94D4

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("bold")))
}

pub fn font_display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("display")))
}

pub fn font_body(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn font_mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// Loads crisp native OS typography (Segoe UI, Bahnschrift display, Cascadia Mono) with safe fallback.
pub fn install_modern_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(windows)]
    let regular_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\bahnschrift.ttf",
    ];
    #[cfg(not(windows))]
    let regular_candidates: [&str; 0] = [];

    #[cfg(windows)]
    let bold_candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ];
    #[cfg(not(windows))]
    let bold_candidates: [&str; 0] = [];

    #[cfg(windows)]
    let display_candidates = [
        r"C:\Windows\Fonts\bahnschrift.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
    ];
    #[cfg(not(windows))]
    let display_candidates: [&str; 0] = [];

    #[cfg(windows)]
    let mono_candidates = [
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ];
    #[cfg(not(windows))]
    let mono_candidates: [&str; 0] = [];

    let mut loaded_regular = false;
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_regular".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "ui_regular".to_owned());
            loaded_regular = true;
            break;
        }
    }

    let mut loaded_bold = false;
    for path in bold_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_bold".to_owned(), FontData::from_owned(bytes));
            let mut fam = vec!["ui_bold".to_owned()];
            if loaded_regular {
                fam.push("ui_regular".to_owned());
            }
            if let Some(default_prop) = fonts.families.get(&FontFamily::Proportional).cloned() {
                for f in default_prop {
                    if !fam.contains(&f) {
                        fam.push(f);
                    }
                }
            }
            fonts
                .families
                .insert(FontFamily::Name(Arc::from("bold")), fam);
            loaded_bold = true;
            break;
        }
    }

    if !loaded_bold {
        let fallback = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(FontFamily::Name(Arc::from("bold")), fallback);
    }

    let mut loaded_display = false;
    for path in display_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_display".to_owned(), FontData::from_owned(bytes));
            let mut fam = vec!["ui_display".to_owned()];
            if let Some(bold_fam) = fonts.families.get(&FontFamily::Name(Arc::from("bold"))).cloned()
            {
                for f in bold_fam {
                    if !fam.contains(&f) {
                        fam.push(f);
                    }
                }
            }
            fonts
                .families
                .insert(FontFamily::Name(Arc::from("display")), fam);
            loaded_display = true;
            break;
        }
    }
    if !loaded_display {
        let fallback = fonts
            .families
            .get(&FontFamily::Name(Arc::from("bold")))
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(FontFamily::Name(Arc::from("display")), fallback);
    }

    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_mono".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "ui_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

pub fn apply_blood_theme(ctx: &egui::Context, spacious: bool) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_BODY);
    visuals.panel_fill = BG_VOID;
    visuals.window_fill = BG_ELEVATED;
    visuals.faint_bg_color = BG_ROW_ALT;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.code_bg_color = BG_ELEVATED;
    visuals.hyperlink_color = SCARLET_BRIGHT;
    visuals.warn_fg_color = AMBER_WARN;
    visuals.error_fg_color = SCARLET_BRIGHT;

    visuals.selection.bg_fill = BG_SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, BORDER_ACCENT);

    // Sharp editorial corners (blood-lang.org precision: 4px–6px, not bubbly 10px)
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.window_rounding = Rounding::same(6.0);
    visuals.menu_rounding = Rounding::same(4.0);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 12.0),
        blur: 28.0,
        spread: 0.0,
        color: Color32::from_black_alpha(200),
    };
    visuals.window_shadow = visuals.popup_shadow;

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(4.0);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.inactive.rounding = Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = Rounding::same(4.0);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = BG_SELECTED;
    visuals.widgets.active.weak_bg_fill = BG_SELECTED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BORDER_ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.rounding = Rounding::same(4.0);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = BG_HOVER;
    visuals.widgets.open.weak_bg_fill = BG_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.rounding = Rounding::same(4.0);

    // Consistent 8px rhythm + 2:1 horizontal-to-vertical button padding
    let mut style: Style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = if spacious {
        Vec2::new(8.0, 8.0)
    } else {
        Vec2::new(8.0, 6.0)
    };
    style.spacing.button_padding = if spacious {
        Vec2::new(16.0, 8.0)
    } else {
        Vec2::new(12.0, 6.0)
    };
    style.spacing.interact_size = if spacious {
        Vec2::new(44.0, 32.0)
    } else {
        Vec2::new(36.0, 28.0)
    };
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.floating = true;

    style.text_styles.insert(
        egui::TextStyle::Heading,
        font_display(if spacious { 19.0 } else { 17.5 }),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        font_body(if spacious { 14.0 } else { 13.0 }),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        font_body(if spacious { 13.5 } else { 12.5 }),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        font_body(if spacious { 12.0 } else { 11.5 }),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        font_mono(if spacious { 13.0 } else { 12.0 }),
    );

    ctx.set_style(style);
}

/// Editorial Blood & Carbon spectrum for file categories & treemap tiles.
pub fn category_color(ext: &str, depth: u32) -> Color32 {
    let base = match ext {
        // Executables & System -> blood-lang arterial red
        "exe" | "dll" | "sys" | "msi" | "ocx" => Color32::from_rgb(198, 29, 54),
        // Video / Audio -> deep ruby rose
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "mp3" | "wav" | "flac" => {
            Color32::from_rgb(142, 34, 72)
        }
        // Archives / Disk Images -> burnt ochre-ember
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "iso" | "zst" | "img" | "pak" => {
            Color32::from_rgb(148, 86, 36)
        }
        // Images / Design -> terracotta vermilion
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "psd" | "bmp" => {
            Color32::from_rgb(164, 58, 46)
        }
        // Source Code -> cool slate-indigo
        "rs" | "py" | "js" | "ts" | "tsx" | "c" | "cpp" | "h" | "cs" | "go" | "java" => {
            Color32::from_rgb(74, 86, 118)
        }
        // Build Artifacts -> oxblood garnet
        "pdb" | "rlib" | "rmeta" | "o" | "obj" | "lib" | "d" | "nvph" => {
            Color32::from_rgb(122, 26, 44)
        }
        // Docs & Config -> warm stone-slate
        "pdf" | "doc" | "docx" | "md" | "txt" | "json" | "toml" | "yaml" | "xml" | "html"
        | "csv" => Color32::from_rgb(84, 82, 78),
        // Default / Other -> neutral graphite
        _ => Color32::from_rgb(56, 54, 52),
    };
    shade_by_depth(base, depth)
}

/// Restraint-first folder palette: top hogs carry arterial blood red, smaller items step into carbon ink.
pub fn folder_tile_color(depth: u32, index: usize) -> Color32 {
    const PALETTE: &[Color32] = &[
        Color32::from_rgb(156, 22, 42), // #1 dominant hog: blood red
        Color32::from_rgb(98, 22, 34),  // #2 secondary: deep oxblood
        Color32::from_rgb(58, 30, 36),  // #3 smoked crimson-slate
        Color32::from_rgb(46, 44, 42),  // #4 warm carbon
        Color32::from_rgb(72, 26, 36),  // #5 dark garnet
        Color32::from_rgb(38, 37, 36),  // #6 matte ink
    ];
    let base = PALETTE[index % PALETTE.len()];
    shade_by_depth(base, depth)
}

fn shade_by_depth(c: Color32, depth: u32) -> Color32 {
    let shift = ((depth.min(4)) as i16) * 6;
    Color32::from_rgb(
        (c.r() as i16 - shift).clamp(24, 220) as u8,
        (c.g() as i16 - shift / 2).clamp(16, 150) as u8,
        (c.b() as i16 - shift / 2).clamp(18, 156) as u8,
    )
}

/// Truncates a string cleanly with an ellipsis to fit `max_chars`.
pub fn truncate_ellipsis(s: &str, max_chars: usize) -> String {
    if max_chars <= 1 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// blood-lang.org signature Red Ink Stamp badge (vivid #DC1F3A block with crisp #090909 bold mono ink).
pub fn paint_ink_stamp(painter: &Painter, rect: Rect, text: &str, font_size: f32) {
    painter.rect_filled(rect, Rounding::same(2.0), CRIMSON_PRIMARY);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font_mono(font_size),
        INK_ON_RED,
    );
}

/// Sleek editorial toggle switch (sharp precision track + crisp white thumb).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let desired_size = Vec2::new(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let bg = Color32::from_rgb(
        (30.0 + t * (CRIMSON_PRIMARY.r() as f32 - 30.0)) as u8,
        (29.0 + t * (CRIMSON_PRIMARY.g() as f32 - 29.0)) as u8,
        (28.0 + t * (CRIMSON_PRIMARY.b() as f32 - 28.0)) as u8,
    );
    let r = rect.height() * 0.5;
    ui.painter().rect_filled(rect, Rounding::same(r), bg);
    if !*on {
        ui.painter()
            .rect_stroke(rect, Rounding::same(r), Stroke::new(1.0_f32, BORDER_STRONG));
    }
    let knob_x = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        r - 3.0,
        if *on { INK_ON_RED } else { TEXT_SECONDARY },
    );
    resp
}

/// Crisp editorial progress bar (2px–3px corners, carbon track, razor-sharp Blood Red fill).
pub fn paint_pill_bar(painter: &Painter, rect: Rect, ratio: f32, accent: Color32) {
    let r = (rect.height() * 0.35).min(2.0);
    painter.rect_filled(rect, Rounding::same(r), Color32::from_rgb(28, 27, 26));
    let clamped = ratio.clamp(0.0, 1.0);
    if clamped <= 0.002 {
        return;
    }
    let w = (rect.width() * clamped).max(3.0);
    let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
    painter.rect_filled(fill, Rounding::same(r), accent);
}

/// Ultra-clean editorial row metric bar: whisper-subtle wash + crisp 2px bottom crimson rule.
pub fn paint_subtle_row_bar(painter: &Painter, rect: Rect, ratio: f32, selected: bool) {
    let r = ratio.clamp(0.0, 1.0);
    if r <= 0.006 {
        return;
    }
    let fill_w = (rect.width() * r).max(3.0);
    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
    let alpha = if selected { 38 } else { 18 };
    painter.rect_filled(
        fill_rect,
        Rounding::same(2.0),
        Color32::from_rgba_unmultiplied(220, 31, 58, alpha),
    );
    // Crisp 1.5px editorial ink underline along the proportional bar
    painter.line_segment(
        [
            Pos2::new(fill_rect.left(), fill_rect.bottom()),
            Pos2::new(fill_rect.right(), fill_rect.bottom()),
        ],
        Stroke::new(
            1.5_f32,
            Color32::from_rgba_unmultiplied(220, 31, 58, if selected { 190 } else { 95 }),
        ),
    );
}

/// Signature CrimsonTree brand emblem: Arterial Blood Drop with carved obsidian branching tree.
pub fn paint_brand_mark(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, Rounding::same(5.0), BG_ELEVATED);
    painter.rect_stroke(
        rect,
        Rounding::same(5.0),
        Stroke::new(1.0_f32, BORDER_STRONG),
    );

    let cx = rect.center().x;
    let top_y = rect.top() + rect.height() * 0.14;
    let bulb_cy = rect.top() + rect.height() * 0.62;
    let rad = rect.width() * 0.27;

    let mut pts = Vec::with_capacity(20);
    pts.push(Pos2::new(cx, top_y));
    for i in 0..=16 {
        let ang = -0.34 + (i as f32 / 16.0) * (std::f32::consts::PI + 0.68);
        pts.push(Pos2::new(cx + ang.cos() * rad, bulb_cy + ang.sin() * rad));
    }
    painter.add(egui::Shape::convex_polygon(
        pts,
        CRIMSON_PRIMARY,
        Stroke::NONE,
    ));

    // Carved negative-space branching tree matching assets/logo.svg & icon.ico
    let trunk_s = Stroke::new(1.7_f32, INK_ON_RED);
    let branch_s = Stroke::new(1.3_f32, INK_ON_RED);
    let base_y = bulb_cy + rad * 0.96;
    let crown_y = rect.top() + rect.height() * 0.40;
    let low_y = rect.top() + rect.height() * 0.69;
    let high_y = rect.top() + rect.height() * 0.54;
    let low_dx = rad * 0.56;
    let high_dx = rad * 0.38;

    painter.line_segment([Pos2::new(cx, base_y), Pos2::new(cx, crown_y)], trunk_s);
    painter.line_segment(
        [Pos2::new(cx, low_y), Pos2::new(cx - low_dx, low_y - low_dx * 0.9)],
        branch_s,
    );
    painter.line_segment(
        [Pos2::new(cx, low_y), Pos2::new(cx + low_dx, low_y - low_dx * 0.9)],
        branch_s,
    );
    painter.line_segment(
        [
            Pos2::new(cx, high_y),
            Pos2::new(cx - high_dx, high_y - high_dx * 0.9),
        ],
        branch_s,
    );
    painter.line_segment(
        [
            Pos2::new(cx, high_y),
            Pos2::new(cx + high_dx, high_y - high_dx * 0.9),
        ],
        branch_s,
    );
    painter.circle_filled(Pos2::new(cx, crown_y), 1.3, INK_ON_RED);
}

#[derive(Debug, Clone, Copy)]
pub enum NavGlyph {
    Explorer,
    TopFiles,
    FileTypes,
    Duplicates,
    Age,
    Drive,
    Settings,
    Shield,
    Treemap,
    Refresh,
    Up,
    Search,
}

/// Crisp uniform-stroke vector glyphs for navigation & toolbar actions (no emoji).
pub fn paint_glyph(painter: &Painter, rect: Rect, glyph: NavGlyph, color: Color32) {
    let s = Stroke::new(1.4_f32, color);
    let c = rect.center();
    let r = rect.shrink(2.0);
    match glyph {
        NavGlyph::Explorer => {
            let tab = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + 1.5),
                Pos2::new(r.left() + r.width() * 0.48, r.top() + 4.5),
            );
            let body = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + 3.8),
                Pos2::new(r.right(), r.bottom() - 1.0),
            );
            painter.rect_stroke(tab, Rounding::same(1.0), s);
            painter.rect_stroke(body, Rounding::same(1.5), s);
        }
        NavGlyph::TopFiles => {
            let x1 = r.left() + r.width() * 0.18;
            let x2 = c.x;
            let x3 = r.right() - r.width() * 0.18;
            painter.line_segment(
                [Pos2::new(x1, r.bottom()), Pos2::new(x1, r.top() + r.height() * 0.48)],
                s,
            );
            painter.line_segment([Pos2::new(x2, r.bottom()), Pos2::new(x2, r.top() + 1.0)], s);
            painter.line_segment(
                [Pos2::new(x3, r.bottom()), Pos2::new(x3, r.top() + r.height() * 0.28)],
                s,
            );
        }
        NavGlyph::FileTypes => {
            let rad = (r.width().min(r.height()) * 0.46).max(3.0);
            painter.circle_stroke(c, rad, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - rad)], s);
            painter.line_segment([c, Pos2::new(c.x + rad * 0.85, c.y + rad * 0.5)], s);
        }
        NavGlyph::Duplicates => {
            let back = Rect::from_min_max(
                Pos2::new(r.left() + 3.5, r.top()),
                Pos2::new(r.right(), r.bottom() - 3.5),
            );
            let front = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + 3.5),
                Pos2::new(r.right() - 3.5, r.bottom()),
            );
            painter.rect_stroke(back, Rounding::same(1.5), s);
            painter.rect_filled(front, Rounding::same(1.5), BG_SIDEBAR);
            painter.rect_stroke(front, Rounding::same(1.5), s);
        }
        NavGlyph::Age => {
            let rad = (r.width().min(r.height()) * 0.46).max(3.0);
            painter.circle_stroke(c, rad, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - rad * 0.58)], s);
            painter.line_segment([c, Pos2::new(c.x + rad * 0.48, c.y + rad * 0.2)], s);
        }
        NavGlyph::Drive => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + 2.5),
                Pos2::new(r.right(), r.bottom() - 2.5),
            );
            painter.rect_stroke(box_r, Rounding::same(1.5), s);
            painter.line_segment(
                [
                    Pos2::new(box_r.left() + 2.5, box_r.bottom() - 3.0),
                    Pos2::new(box_r.left() + 6.0, box_r.bottom() - 3.0),
                ],
                s,
            );
            painter.circle_filled(
                Pos2::new(box_r.right() - 3.2, box_r.bottom() - 3.0),
                1.2,
                color,
            );
        }
        NavGlyph::Settings => {
            let rad = (r.width().min(r.height()) * 0.28).max(2.2);
            painter.circle_stroke(c, rad, s);
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::TAU / 6.0;
                let p1 = Pos2::new(c.x + ang.cos() * (rad + 1.2), c.y + ang.sin() * (rad + 1.2));
                let p2 = Pos2::new(c.x + ang.cos() * (rad + 3.2), c.y + ang.sin() * (rad + 3.2));
                painter.line_segment([p1, p2], s);
            }
        }
        NavGlyph::Shield => {
            let pts = vec![
                Pos2::new(c.x, r.top()),
                Pos2::new(r.right() - 1.0, r.top() + r.height() * 0.22),
                Pos2::new(r.right() - 1.5, c.y + r.height() * 0.14),
                Pos2::new(c.x, r.bottom()),
                Pos2::new(r.left() + 1.5, c.y + r.height() * 0.14),
                Pos2::new(r.left() + 1.0, r.top() + r.height() * 0.22),
            ];
            painter.add(egui::Shape::closed_line(pts, s));
            painter.line_segment(
                [Pos2::new(c.x, r.top() + 3.5), Pos2::new(c.x, c.y + 1.5)],
                s,
            );
            painter.circle_filled(Pos2::new(c.x, r.bottom() - 3.5), 1.0, color);
        }
        NavGlyph::Treemap => {
            painter.rect_stroke(r, Rounding::same(1.5), s);
            let vx = r.left() + r.width() * 0.48;
            let hy = r.top() + r.height() * 0.52;
            painter.line_segment([Pos2::new(vx, r.top()), Pos2::new(vx, r.bottom())], s);
            painter.line_segment([Pos2::new(vx, hy), Pos2::new(r.right(), hy)], s);
        }
        NavGlyph::Refresh => {
            let rad = (r.width().min(r.height()) * 0.42).max(3.0);
            let steps = 14;
            let mut pts = Vec::with_capacity(steps);
            for i in 0..steps {
                let a = -0.3 + (i as f32 / (steps - 1) as f32) * 5.0;
                pts.push(Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, s));
            let tip = Pos2::new(c.x + rad * (-0.3_f32).cos(), c.y + rad * (-0.3_f32).sin());
            painter.line_segment([tip, tip + Vec2::new(-3.2, -0.5)], s);
            painter.line_segment([tip, tip + Vec2::new(-0.5, -3.2)], s);
        }
        NavGlyph::Up => {
            painter.line_segment(
                [Pos2::new(c.x, r.bottom() - 1.0), Pos2::new(c.x, r.top() + 1.5)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x, r.top() + 1.5), Pos2::new(c.x - 3.8, r.top() + 5.3)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x, r.top() + 1.5), Pos2::new(c.x + 3.8, r.top() + 5.3)],
                s,
            );
        }
        NavGlyph::Search => {
            let sc = Pos2::new(c.x - 1.5, c.y - 1.5);
            let rad = (r.width().min(r.height()) * 0.34).max(2.5);
            painter.circle_stroke(sc, rad, s);
            painter.line_segment(
                [
                    Pos2::new(sc.x + rad * 0.72, sc.y + rad * 0.72),
                    Pos2::new(r.right() - 0.5, r.bottom() - 0.5),
                ],
                s,
            );
        }
    }
}

/// Vector folder glyph (crisp geometry, no emoji).
pub fn paint_folder_icon(painter: &Painter, rect: Rect, expanded: bool, tint: Color32) {
    let tab = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.top() + 2.0),
        Pos2::new(rect.left() + rect.width() * 0.48, rect.top() + 5.0),
    );
    let body = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.top() + 4.0),
        Pos2::new(rect.right() - 1.0, rect.bottom() - 1.5),
    );
    painter.rect_filled(tab, Rounding::same(1.0), tint);
    if expanded {
        painter.rect_filled(body, Rounding::same(1.5), tint.linear_multiply(0.75));
        let flap = Rect::from_min_max(
            Pos2::new(rect.left() + 2.5, rect.top() + 7.0),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 1.5),
        );
        painter.rect_filled(flap, Rounding::same(1.5), tint);
    } else {
        painter.rect_filled(body, Rounding::same(1.5), tint);
    }
}

/// Vector file document glyph.
pub fn paint_file_icon(painter: &Painter, rect: Rect, tint: Color32) {
    let body = Rect::from_min_max(
        Pos2::new(rect.left() + 2.5, rect.top() + 1.5),
        Pos2::new(rect.right() - 2.5, rect.bottom() - 1.5),
    );
    painter.rect_filled(body, Rounding::same(1.5), BG_ELEVATED);
    painter.rect_stroke(body, Rounding::same(1.5), Stroke::new(1.1_f32, tint));
    let y1 = body.top() + body.height() * 0.42;
    let y2 = body.top() + body.height() * 0.68;
    painter.line_segment(
        [Pos2::new(body.left() + 2.5, y1), Pos2::new(body.right() - 2.5, y1)],
        Stroke::new(1.0_f32, tint),
    );
    painter.line_segment(
        [Pos2::new(body.left() + 2.5, y2), Pos2::new(body.right() - 4.0, y2)],
        Stroke::new(1.0_f32, tint),
    );
}

/// Vector chevron glyph for expand/collapse.
pub fn paint_chevron(painter: &Painter, center: Pos2, expanded: bool, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    if expanded {
        painter.line_segment(
            [Pos2::new(center.x - 3.5, center.y - 1.8), Pos2::new(center.x, center.y + 2.2)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(center.x, center.y + 2.2), Pos2::new(center.x + 3.5, center.y - 1.8)],
            stroke,
        );
    } else {
        painter.line_segment(
            [Pos2::new(center.x - 1.8, center.y - 3.5), Pos2::new(center.x + 2.2, center.y)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(center.x + 2.2, center.y), Pos2::new(center.x - 1.8, center.y + 3.5)],
            stroke,
        );
    }
}
