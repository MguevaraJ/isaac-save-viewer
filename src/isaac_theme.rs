#![allow(dead_code)]
//! Authentic Binding of Isaac: Repentance+ Sketchbook & Tainted Closet Design System.
//! Pure-Rust procedural parchment textures, hand-sketched borders, masking tape,
//! menu arrows, strikethroughs, save file drawings, and character doodles.

use crate::parser::Edition;
#[cfg(not(target_arch = "wasm32"))]
use eframe::egui::FontData;
use eframe::egui::{
    self, Color32, CornerRadius, FontDefinitions, FontFamily, FontId, Pos2, Rect, Shape,
    Stroke, StrokeKind, Vec2,
};
use std::f32::consts::TAU;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Palette: Official Repentance+ Sketchbook Paper (matches emptyscreen.png & statsmenu.png)
// ---------------------------------------------------------------------------
pub const PAPER_BG: Color32 = Color32::from_rgb(204, 190, 187); // #CCBEBB exact emptyscreen.png
pub const PAPER_CARD: Color32 = Color32::from_rgb(233, 218, 223); // #E9DADF exact statsmenu.png paper
pub const PAPER_WARM: Color32 = Color32::from_rgb(218, 203, 204); // #DACBCC soft paper shade
pub const PAPER_AGED: Color32 = Color32::from_rgb(191, 176, 174); // #BFB0AE recessed paper
pub const PAPER_SHADOW: Color32 = Color32::from_rgba_premultiplied(74, 54, 38, 46);
pub const PAPER_VIGNETTE: Color32 = Color32::from_rgba_premultiplied(92, 68, 46, 34);
pub const PAPER_RULE: Color32 = Color32::from_rgba_premultiplied(128, 106, 84, 52);

pub const POSTIT_CREAM: Color32 = Color32::from_rgb(245, 233, 198); // #F5E9C6 classic post-it
pub const POSTIT_WRINKLE: Color32 = Color32::from_rgb(235, 220, 182); // Delirium normal
pub const POSTIT_BLOODY: Color32 = Color32::from_rgb(236, 214, 180); // Delirium hard base
pub const STICKY_YELLOW: Color32 = Color32::from_rgb(246, 234, 186); // Run Log sticky note
pub const TAPE_FILL: Color32 = Color32::from_rgba_premultiplied(238, 224, 188, 190);
pub const TAPE_STROKE: Color32 = Color32::from_rgba_premultiplied(150, 130, 98, 120);

pub const INK: Color32 = Color32::from_rgb(43, 35, 30); // #2B231E charcoal ink
pub const INK_SOFT: Color32 = Color32::from_rgb(94, 79, 68); // #5E4F44 sepia ink
pub const INK_MUTED: Color32 = Color32::from_rgb(138, 121, 106); // #8A796A faded pencil
pub const INK_GHOST: Color32 = Color32::from_rgb(190, 174, 150); // #BEAE96 ghost outline

pub const BLOOD_RED: Color32 = Color32::from_rgb(179, 34, 34); // #B32222 Repentance crimson
pub const BLOOD_BRIGHT: Color32 = Color32::from_rgb(212, 46, 46); // #D42E2E Hard mark outline
pub const BLOOD_WASH: Color32 = Color32::from_rgb(235, 199, 191); // Soft crimson tint
pub const GOLD_WAX: Color32 = Color32::from_rgb(168, 114, 18); // #A87212 golden seal
pub const GOLD_WASH: Color32 = Color32::from_rgb(240, 223, 173); // Soft gold tint
pub const TEAR_BLUE: Color32 = Color32::from_rgb(46, 112, 162); // #2E70A2 Isaac tears
pub const TEAR_WASH: Color32 = Color32::from_rgb(206, 223, 232); // Soft tear tint
pub const MOLD_GREEN: Color32 = Color32::from_rgb(47, 117, 63); // #2F753F live / unlocked
pub const MOLD_WASH: Color32 = Color32::from_rgb(205, 226, 206); // Soft green tint
pub const PURPLE_INK: Color32 = Color32::from_rgb(112, 62, 140); // Challenges / AB accent
pub const PURPLE_WASH: Color32 = Color32::from_rgb(225, 211, 234);

// ---------------------------------------------------------------------------
// Palette: Tainted Closet ("The Other Side" E-Flip in Repentance+)
// ---------------------------------------------------------------------------
pub const TAINTED_BG: Color32 = Color32::from_rgb(42, 31, 30); // #2A1F1E charred closet
pub const TAINTED_CARD: Color32 = Color32::from_rgb(57, 42, 40); // #392A28 dark parchment
pub const TAINTED_WARM: Color32 = Color32::from_rgb(49, 36, 35); // #312423 recessed dark
pub const TAINTED_INK: Color32 = Color32::from_rgb(235, 220, 201); // #EBDC9 bone cream
pub const TAINTED_MUTED: Color32 = Color32::from_rgb(174, 150, 136); // faded bone
pub const TAINTED_BORDER: Color32 = Color32::from_rgb(118, 72, 68); // dried blood edge
pub const TAINTED_RED: Color32 = Color32::from_rgb(226, 66, 66); // vivid blood accent

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("isaac_display".into()))
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Load quirky hand-inked system fonts (Fantasque Sans) if available, with graceful fallback.
pub fn configure_fonts_and_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[allow(unused_mut)]
    let mut loaded_bold = false;
    #[allow(unused_mut)]
    let mut loaded_reg = false;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let bold_candidates = [
            "/usr/share/fonts/TTF/FantasqueSansMNerdFontPropo-Bold.ttf",
            "/usr/share/fonts/TTF/FantasqueSansMNerdFont-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf",
        ];
        let reg_candidates = [
            "/usr/share/fonts/TTF/FantasqueSansMNerdFontPropo-Regular.ttf",
            "/usr/share/fonts/TTF/FantasqueSansMNerdFont-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSerif.ttf",
        ];

        for path in bold_candidates {
            if let Ok(bytes) = fs::read(path) {
                fonts
                    .font_data
                    .insert("isaac_bold".into(), Arc::new(FontData::from_owned(bytes)));
                loaded_bold = true;
                break;
            }
        }

        for path in reg_candidates {
            if let Ok(bytes) = fs::read(path) {
                fonts
                    .font_data
                    .insert("isaac_reg".into(), Arc::new(FontData::from_owned(bytes)));
                loaded_reg = true;
                break;
            }
        }
    }

    let mut display_family = Vec::new();
    if loaded_bold {
        display_family.push("isaac_bold".into());
    }
    if loaded_reg {
        display_family.push("isaac_reg".into());
    }
    if let Some(default_prop) = fonts.families.get(&FontFamily::Proportional).cloned() {
        display_family.extend(default_prop);
    }
    fonts
        .families
        .insert(FontFamily::Name("isaac_display".into()), display_family);

    if loaded_reg {
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.insert(0, "isaac_reg".into());
        }
    }

    ctx.set_fonts(fonts);
    apply_sketchbook_visuals(ctx, false);
}

pub fn apply_sketchbook_visuals(ctx: &egui::Context, tainted: bool) {
    let mut visuals = if tainted {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    if tainted {
        visuals.panel_fill = TAINTED_BG;
        visuals.window_fill = TAINTED_CARD;
        visuals.window_stroke = Stroke::new(2.0_f32, TAINTED_BORDER);
        visuals.extreme_bg_color = Color32::from_rgb(33, 24, 24);
        visuals.override_text_color = Some(TAINTED_INK);
        visuals.widgets.noninteractive.bg_fill = TAINTED_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.2_f32, TAINTED_BORDER);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TAINTED_INK);
        visuals.widgets.inactive.bg_fill = TAINTED_WARM;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.3_f32, TAINTED_BORDER);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TAINTED_INK);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(76, 48, 46);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.6_f32, TAINTED_RED);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TAINTED_INK);
        visuals.widgets.active.bg_fill = Color32::from_rgb(104, 38, 38);
        visuals.widgets.active.bg_stroke = Stroke::new(1.8_f32, TAINTED_RED);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.selection.bg_fill = Color32::from_rgb(122, 42, 42);
        visuals.selection.stroke = Stroke::new(1.2_f32, TAINTED_RED);
    } else {
        visuals.panel_fill = PAPER_BG;
        visuals.window_fill = PAPER_CARD;
        visuals.window_stroke = Stroke::new(2.0_f32, INK);
        visuals.extreme_bg_color = PAPER_CARD;
        visuals.override_text_color = Some(INK);
        visuals.widgets.noninteractive.bg_fill = PAPER_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.2_f32, INK_SOFT);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.widgets.inactive.bg_fill = PAPER_CARD;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.4_f32, INK_SOFT);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(249, 241, 224);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.8_f32, INK);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.widgets.active.bg_fill = BLOOD_WASH;
        visuals.widgets.active.bg_stroke = Stroke::new(1.8_f32, BLOOD_RED);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.selection.bg_fill = BLOOD_WASH;
        visuals.selection.stroke = Stroke::new(1.2_f32, BLOOD_RED);
    }

    visuals.window_corner_radius = CornerRadius::same(4);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

/// Deterministic tiny hash in [-1.0, 1.0] for wobble-free hand-drawn strokes.
#[inline]
pub fn hash_jitter(seed: u64, idx: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ idx.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let norm = (x & 0xFFFF) as f32 / 65535.0;
    norm * 2.0 - 1.0
}

/// Paint authentic Isaac sketchbook paper background with warm vignette, paper grain,
/// and subtle corner creases (or dark blood-stained torn closet wall in Tainted mode).
pub fn paint_parchment_backdrop(painter: &egui::Painter, rect: Rect, tainted: bool) {
    let base = if tainted { TAINTED_BG } else { PAPER_BG };
    painter.rect_filled(rect, CornerRadius::ZERO, base);

    // Subtle paper fiber / notebook grain lines
    let step = if tainted { 36.0 } else { 28.0 };
    let line_col = if tainted {
        Color32::from_rgba_premultiplied(150, 70, 62, 16)
    } else {
        Color32::from_rgba_premultiplied(150, 124, 96, 18)
    };
    let mut y = rect.top() + 18.0;
    let mut idx = 0u64;
    while y < rect.bottom() {
        let j = hash_jitter(42, idx) * 1.4;
        painter.line_segment(
            [Pos2::new(rect.left(), y + j), Pos2::new(rect.right(), y - j)],
            Stroke::new(1.0_f32, line_col),
        );
        y += step;
        idx += 1;
    }

    // Subtle warm paper speckles / ink dust
    let dot_col = if tainted {
        Color32::from_rgba_premultiplied(165, 42, 42, 26)
    } else {
        Color32::from_rgba_premultiplied(128, 102, 74, 24)
    };
    for i in 0..42u64 {
        let px = rect.left() + (hash_jitter(101, i * 2) * 0.5 + 0.5) * rect.width();
        let py = rect.top() + (hash_jitter(202, i * 2 + 1) * 0.5 + 0.5) * rect.height();
        let r = 1.0 + (hash_jitter(303, i) * 0.5 + 0.5) * 1.8;
        painter.circle_filled(Pos2::new(px, py), r, dot_col);
    }

    // Soft perimeter vignette (reminiscent of menuoverlay.png)
    let edge = 18.0;
    let vig = if tainted {
        Color32::from_rgba_premultiplied(18, 8, 8, 90)
    } else {
        PAPER_VIGNETTE
    };
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + edge)),
        CornerRadius::ZERO,
        vig,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - edge), rect.max),
        CornerRadius::ZERO,
        vig,
    );
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.left() + edge, rect.bottom())),
        CornerRadius::ZERO,
        vig,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(rect.right() - edge, rect.top()), rect.max),
        CornerRadius::ZERO,
        vig,
    );

    // Tainted mode: subtle scratch lines in corners
    if tainted {
        let scratch = Stroke::new(1.4_f32, Color32::from_rgba_premultiplied(180, 44, 44, 52));
        for k in 0..4 {
            let off = k as f32 * 9.0;
            painter.line_segment(
                [
                    Pos2::new(rect.right() - 74.0 + off, rect.top() + 14.0),
                    Pos2::new(rect.right() - 28.0 + off, rect.top() + 72.0),
                ],
                scratch,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left() + 16.0 + off, rect.bottom() - 70.0),
                    Pos2::new(rect.left() + 62.0 + off, rect.bottom() - 16.0),
                ],
                scratch,
            );
        }
    }
}

/// Draw a hand-inked paper card with slight deterministic wobble, warm shadow, and optional double frame.
pub fn paint_sketch_card(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    ink: Color32,
    seed: u64,
    double_border: bool,
) {
    // Paper drop shadow
    let shadow = rect.translate(Vec2::new(3.0, 3.5));
    painter.rect_filled(shadow, CornerRadius::same(3), PAPER_SHADOW);

    // Card fill
    painter.rect_filled(rect, CornerRadius::same(2), fill);

    // Hand-sketched perimeter
    paint_wobbly_rect_stroke(painter, rect, Stroke::new(1.8_f32, ink), seed, 1.3);

    if double_border {
        let inner = rect.shrink(3.5);
        if inner.width() > 10.0 && inner.height() > 10.0 {
            paint_wobbly_rect_stroke(
                painter,
                inner,
                Stroke::new(1.0_f32, ink.gamma_multiply(0.55)),
                seed.wrapping_add(77),
                0.8,
            );
        }
    }
}

/// Hand-sketched wobbly rectangle border (deterministic, zero flicker).
pub fn paint_wobbly_rect_stroke(
    painter: &egui::Painter,
    rect: Rect,
    stroke: Stroke,
    seed: u64,
    amp: f32,
) {
    let mut pts = Vec::with_capacity(20);
    let segs = 4usize;

    // Top edge
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.left() + rect.width() * t;
        let y = rect.top() + hash_jitter(seed, i as u64) * amp;
        pts.push(Pos2::new(x, y));
    }
    // Right edge
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.right() + hash_jitter(seed, 10 + i as u64) * amp;
        let y = rect.top() + rect.height() * t;
        pts.push(Pos2::new(x, y));
    }
    // Bottom edge
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.right() - rect.width() * t;
        let y = rect.bottom() + hash_jitter(seed, 20 + i as u64) * amp;
        pts.push(Pos2::new(x, y));
    }
    // Left edge
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.left() + hash_jitter(seed, 30 + i as u64) * amp;
        let y = rect.bottom() - rect.height() * t;
        pts.push(Pos2::new(x, y));
    }

    painter.add(Shape::closed_line(pts, stroke));
}

/// Translucent masking tape strip holding a paper note / polaroid to the sketchbook.
pub fn paint_masking_tape(painter: &egui::Painter, top_center: Pos2, width: f32) {
    let h = 11.0;
    let hw = width * 0.5;
    let pts = vec![
        Pos2::new(top_center.x - hw, top_center.y - h * 0.55),
        Pos2::new(top_center.x + hw, top_center.y - h * 0.35),
        Pos2::new(top_center.x + hw - 2.0, top_center.y + h * 0.55),
        Pos2::new(top_center.x - hw + 2.0, top_center.y + h * 0.4),
    ];
    painter.add(Shape::convex_polygon(pts, TAPE_FILL, Stroke::new(1.0_f32, TAPE_STROKE)));
}

/// Iconic chunky black-ink menu selection arrow (▶) from Isaac's main menus.
pub fn paint_isaac_arrow(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let pts = vec![
        Pos2::new(center.x - size * 0.45, center.y - size * 0.52),
        Pos2::new(center.x + size * 0.55, center.y),
        Pos2::new(center.x - size * 0.45, center.y + size * 0.52),
        Pos2::new(center.x - size * 0.22, center.y),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::new(1.0_f32, color)));
}

/// Iconic hand-drawn ink strikethrough across completed Challenges (matches Isaac's Challenges menu).
pub fn paint_challenge_strikethrough(painter: &egui::Painter, rect: Rect, color: Color32, seed: u64) {
    let y1 = rect.center().y + hash_jitter(seed, 1) * 1.8 - 1.0;
    let y2 = rect.center().y + hash_jitter(seed, 2) * 1.8 + 1.2;
    let mid_y = (y1 + y2) * 0.5 + hash_jitter(seed, 3) * 1.6;
    let pts = vec![
        Pos2::new(rect.left() - 2.0, y1),
        Pos2::new(rect.center().x, mid_y),
        Pos2::new(rect.right() + 2.0, y2),
    ];
    painter.add(Shape::line(pts, Stroke::new(2.4_f32, color)));
}

/// Hand-sketched ink progress bar.
pub fn paint_ink_progress_bar(
    ui: &mut egui::Ui,
    frac: f32,
    height: f32,
    fill_col: Color32,
    ink_col: Color32,
    track_col: Color32,
    seed: u64,
) {
    let frac = frac.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width().max(48.0), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(2), track_col);
    if frac > 0.0 {
        let mut fill_r = rect.shrink(1.5);
        fill_r.set_width((fill_r.width() * frac).max(4.0));
        p.rect_filled(fill_r, CornerRadius::same(1), fill_col);
        // Subtle hand-drawn diagonal hatch lines inside bar
        let hatch_col = Color32::from_rgba_premultiplied(255, 255, 255, 36);
        let mut hx = fill_r.left() + 6.0;
        while hx < fill_r.right() - 2.0 {
            p.line_segment(
                [Pos2::new(hx, fill_r.bottom()), Pos2::new(hx + 5.0, fill_r.top())],
                Stroke::new(1.0_f32, hatch_col),
            );
            hx += 10.0;
        }
    }
    paint_wobbly_rect_stroke(p, rect, Stroke::new(1.5_f32, ink_col), seed, 0.7);
}

/// Rubber-stamp edition badge (inked border, parchment wash).
pub fn edition_stamp_colors(ed: Edition, tainted: bool) -> (Color32, Color32) {
    if tainted {
        return match ed {
            Edition::RepentancePlus => (Color32::from_rgb(92, 28, 28), Color32::from_rgb(255, 168, 168)),
            Edition::Repentance => (Color32::from_rgb(86, 62, 24), Color32::from_rgb(248, 214, 128)),
            _ => (TAINTED_WARM, TAINTED_INK),
        };
    }
    match ed {
        Edition::RepentancePlus => (BLOOD_WASH, BLOOD_RED),
        Edition::Repentance => (GOLD_WASH, GOLD_WAX),
        Edition::AfterbirthPlus => (TEAR_WASH, TEAR_BLUE),
        Edition::Afterbirth => (PURPLE_WASH, PURPLE_INK),
        Edition::Rebirth => (MOLD_WASH, MOLD_GREEN),
        Edition::Unknown => (PAPER_WARM, INK_SOFT),
    }
}

pub fn draw_ink_stamp(ui: &mut egui::Ui, text: &str, fill: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.4_f32, fg))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(display_font(10.5)).color(fg));
        });
}

#[derive(Debug, Clone, Copy)]
pub enum StatIcon {
    Skull,
    Heart,
    Streak,
    Trophy,
    Coin,
    GreedCoin,
    Token,
    Eye,
    Sword,
    BloodDrop,
    Star,
    Question,
}

/// Draw compact hand-inked icon for Stats, Bestiary columns, or Collection `?`.
pub fn draw_stat_icon(painter: &egui::Painter, rect: Rect, icon: StatIcon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let st = Stroke::new(1.6_f32, color);

    match icon {
        StatIcon::Skull => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.14), r * 0.68, st);
            let jaw = Rect::from_center_size(
                Pos2::new(c.x, c.y + r * 0.55),
                Vec2::new(r * 0.72, r * 0.42),
            );
            painter.rect_stroke(jaw, CornerRadius::same(1), st, StrokeKind::Middle);
            painter.circle_filled(Pos2::new(c.x - r * 0.24, c.y - r * 0.18), r * 0.15, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.24, c.y - r * 0.18), r * 0.15, color);
        }
        StatIcon::Heart => {
            let tl = Pos2::new(c.x - r * 0.36, c.y - r * 0.22);
            let tr = Pos2::new(c.x + r * 0.36, c.y - r * 0.22);
            painter.circle_filled(tl, r * 0.4, color);
            painter.circle_filled(tr, r * 0.4, color);
            let tri = vec![
                Pos2::new(c.x - r * 0.76, c.y - r * 0.12),
                Pos2::new(c.x + r * 0.76, c.y - r * 0.12),
                Pos2::new(c.x, c.y + r * 0.85),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        StatIcon::Streak => {
            let pts = vec![
                Pos2::new(c.x - r * 0.75, c.y + r * 0.45),
                Pos2::new(c.x - r * 0.12, c.y - r * 0.08),
                Pos2::new(c.x + r * 0.2, c.y + r * 0.2),
                Pos2::new(c.x + r * 0.75, c.y - r * 0.55),
            ];
            painter.add(Shape::line(pts, Stroke::new(2.0_f32, color)));
            painter.circle_filled(Pos2::new(c.x + r * 0.75, c.y - r * 0.55), r * 0.18, color);
        }
        StatIcon::Trophy => {
            let cup = Rect::from_center_size(
                Pos2::new(c.x, c.y - r * 0.2),
                Vec2::new(r * 1.1, r * 0.85),
            );
            painter.rect_stroke(cup, CornerRadius::same(2), st, StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x, c.y + r * 0.24), Pos2::new(c.x, c.y + r * 0.75)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.48, c.y + r * 0.78), Pos2::new(c.x + r * 0.48, c.y + r * 0.78)],
                st,
            );
        }
        StatIcon::Coin | StatIcon::GreedCoin => {
            painter.circle_stroke(c, r * 0.78, st);
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.46), Pos2::new(c.x, c.y + r * 0.46)],
                st,
            );
            if matches!(icon, StatIcon::GreedCoin) {
                painter.circle_stroke(c, r * 0.34, Stroke::new(1.2_f32, color));
            }
        }
        StatIcon::Token => {
            let mut pts = Vec::with_capacity(6);
            for i in 0..6 {
                let a = (i as f32) * TAU / 6.0;
                pts.push(Pos2::new(c.x + a.cos() * r * 0.82, c.y + a.sin() * r * 0.82));
            }
            painter.add(Shape::closed_line(pts, st));
            painter.circle_filled(c, r * 0.24, color);
        }
        StatIcon::Eye => {
            let pts = vec![
                Pos2::new(c.x - r * 0.88, c.y),
                Pos2::new(c.x, c.y - r * 0.56),
                Pos2::new(c.x + r * 0.88, c.y),
                Pos2::new(c.x, c.y + r * 0.56),
            ];
            painter.add(Shape::closed_line(pts, st));
            painter.circle_filled(c, r * 0.26, color);
        }
        StatIcon::Sword => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.7, c.y + r * 0.7), Pos2::new(c.x + r * 0.75, c.y - r * 0.75)],
                Stroke::new(2.0_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.52, c.y + r * 0.14), Pos2::new(c.x - r * 0.12, c.y + r * 0.54)],
                st,
            );
        }
        StatIcon::BloodDrop => {
            let tip = Pos2::new(c.x, c.y - r * 0.84);
            let bl = Pos2::new(c.x - r * 0.56, c.y + r * 0.2);
            let br = Pos2::new(c.x + r * 0.56, c.y + r * 0.2);
            painter.add(Shape::convex_polygon(vec![tip, br, bl], color, Stroke::NONE));
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.26), r * 0.56, color);
        }
        StatIcon::Star => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let a = (i as f32) * TAU / 10.0 - TAU / 4.0;
                let rad = if i % 2 == 0 { r * 0.88 } else { r * 0.4 };
                pts.push(Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(Shape::closed_line(pts, st));
        }
        StatIcon::Question => {
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "?",
                display_font((rect.height() * 0.82).clamp(11.0, 26.0)),
                color,
            );
        }
    }
}

/// Hand-drawn miniature Save File Polaroid Illustration (like Isaac's Select File drawings!).
/// Evolves visually depending on save completion (Isaac -> Mom's Heart -> Golden Crown / Dead God).
pub fn paint_save_file_drawing(
    painter: &egui::Painter,
    rect: Rect,
    _edition: Edition,
    ach_frac: f32,
    hard_marks: usize,
    tainted: bool,
) {
    let paper = if tainted { TAINTED_CARD } else { PAPER_CARD };
    let ink = if tainted { TAINTED_INK } else { INK };
    paint_sketch_card(painter, rect, paper, ink, 707, false);

    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.36;
    let st = Stroke::new(1.8_f32, ink);

    if ach_frac >= 0.995 {
        // Dead God / 100% — Golden Halo + Crowned Isaac Sketch
        let halo_r = s * 1.05;
        painter.circle_stroke(
            Pos2::new(c.x, c.y - s * 0.1),
            halo_r,
            Stroke::new(2.2_f32, GOLD_WAX),
        );
        paint_isaac_head(painter, c, s * 0.72, ink, TEAR_BLUE, false);
        // Crown
        let cy = c.y - s * 0.88;
        let crown = vec![
            Pos2::new(c.x - s * 0.45, cy + s * 0.25),
            Pos2::new(c.x - s * 0.35, cy - s * 0.15),
            Pos2::new(c.x - s * 0.1, cy + s * 0.1),
            Pos2::new(c.x, cy - s * 0.25),
            Pos2::new(c.x + s * 0.1, cy + s * 0.1),
            Pos2::new(c.x + s * 0.35, cy - s * 0.15),
            Pos2::new(c.x + s * 0.45, cy + s * 0.25),
        ];
        painter.add(Shape::line(crown, Stroke::new(2.0_f32, GOLD_WAX)));
    } else if hard_marks >= 15 || ach_frac >= 0.45 {
        // Polaroid / Mom's Heart progress drawing
        let heart_rect = Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.05), Vec2::splat(s * 1.45));
        draw_stat_icon(painter, heart_rect, StatIcon::Heart, BLOOD_RED);
        // Sketched rays behind heart
        for i in 0..8 {
            let a = (i as f32) * TAU / 8.0;
            painter.line_segment(
                [
                    Pos2::new(c.x + a.cos() * s * 0.82, c.y + a.sin() * s * 0.82),
                    Pos2::new(c.x + a.cos() * s * 1.12, c.y + a.sin() * s * 1.12),
                ],
                Stroke::new(1.3_f32, ink.gamma_multiply(0.65)),
            );
        }
        // Small Polaroid corner lines
        painter.rect_stroke(rect.shrink(5.0), CornerRadius::ZERO, Stroke::new(1.0_f32, ink.gamma_multiply(0.35)), StrokeKind::Middle);
    } else {
        // Classic weeping Isaac drawing (early/mid save)
        paint_isaac_head(painter, Pos2::new(c.x, c.y - s * 0.04), s * 0.82, ink, TEAR_BLUE, false);
        // Little sketched body
        let body = Rect::from_center_size(
            Pos2::new(c.x, c.y + s * 0.88),
            Vec2::new(s * 0.66, s * 0.45),
        );
        painter.rect_stroke(body, CornerRadius::same(3), st, StrokeKind::Middle);
    }
}

/// Hand-sketched Isaac face (used for header emblem, save drawings, and character doodles).
pub fn paint_isaac_head(
    painter: &egui::Painter,
    center: Pos2,
    r: f32,
    ink: Color32,
    tear_col: Color32,
    tainted_scars: bool,
) {
    let st = Stroke::new((r * 0.12).clamp(1.3, 2.4), ink);
    // Slightly wide ovoid head (polygonal ellipse for true sketched feel)
    let mut head = Vec::with_capacity(20);
    for i in 0..20 {
        let a = (i as f32) * TAU / 20.0;
        let rx = r * 1.04;
        let ry = r * 0.88;
        head.push(Pos2::new(center.x + a.cos() * rx, center.y + a.sin() * ry));
    }
    let skin = if tainted_scars {
        Color32::from_rgb(206, 178, 165)
    } else {
        Color32::from_rgb(242, 218, 204)
    };
    painter.add(Shape::convex_polygon(head.clone(), skin, Stroke::NONE));
    painter.add(Shape::closed_line(head, st));

    // Tears running down cheeks
    let tear_w = (r * 0.22).max(2.0);
    for side in [-1.0_f32, 1.0] {
        let tx = center.x + side * r * 0.4;
        let tr = Rect::from_min_max(
            Pos2::new(tx - tear_w * 0.5, center.y + r * 0.04),
            Pos2::new(tx + tear_w * 0.5, center.y + r * 0.78),
        );
        painter.rect_filled(tr, CornerRadius::same(2), tear_col);
    }

    // Big dark eyes + white catchlight
    for side in [-1.0_f32, 1.0] {
        let ex = center.x + side * r * 0.4;
        let ey = center.y - r * 0.02;
        painter.circle_filled(Pos2::new(ex, ey), r * 0.22, ink);
        painter.circle_filled(
            Pos2::new(ex - r * 0.06, ey - r * 0.07),
            r * 0.07,
            Color32::WHITE,
        );
    }

    // Little sad wobble mouth
    let mouth = vec![
        Pos2::new(center.x - r * 0.22, center.y + r * 0.42),
        Pos2::new(center.x, center.y + r * 0.30),
        Pos2::new(center.x + r * 0.22, center.y + r * 0.42),
    ];
    painter.add(Shape::line(mouth, Stroke::new((r * 0.09).max(1.2), ink)));

    if tainted_scars {
        // Forehead bruise / blood crack
        let scar = Stroke::new((r * 0.1).max(1.3), BLOOD_BRIGHT);
        painter.line_segment(
            [
                Pos2::new(center.x - r * 0.48, center.y - r * 0.52),
                Pos2::new(center.x - r * 0.16, center.y - r * 0.22),
            ],
            scar,
        );
        painter.line_segment(
            [
                Pos2::new(center.x - r * 0.38, center.y - r * 0.28),
                Pos2::new(center.x - r * 0.12, center.y - r * 0.48),
            ],
            scar,
        );
    }
}

/// Distinct hand-inked character portrait doodle for WHO AM I spotlight!
pub fn paint_character_portrait(
    painter: &egui::Painter,
    rect: Rect,
    char_id: usize,
    tainted: bool,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.35;
    let base_id = if char_id >= 17 { char_id - 17 } else { char_id };
    let ink = if tainted { Color32::from_rgb(30, 22, 22) } else { INK };
    let outline = if tainted { TAINTED_INK } else { INK };

    // Sketchbook circle pedestal shadow under character
    painter.circle_filled(
        Pos2::new(c.x, c.y + r * 1.08),
        r * 0.65,
        if tainted {
            Color32::from_rgba_premultiplied(15, 8, 8, 90)
        } else {
            Color32::from_rgba_premultiplied(110, 90, 70, 38)
        },
    );

    let tear = match base_id {
        7 => BLOOD_RED,               // Azazel
        4 => Color32::from_rgb(102, 146, 178), // ???
        10 => Color32::from_rgb(190, 220, 240), // The Lost
        _ => TEAR_BLUE,
    };

    // Base head (special skin for Azazel / ??? / Forgotten / Lost / Keeper)
    let skin = match base_id {
        4 => Color32::from_rgb(144, 178, 206), // ??? blue baby
        7 => Color32::from_rgb(54, 48, 54),    // Azazel charcoal
        10 => Color32::from_rgb(235, 240, 246), // The Lost ghostly white
        12 => Color32::from_rgb(184, 178, 162), // Keeper grey
        14 => Color32::from_rgb(236, 232, 222), // The Forgotten bone
        _ => {
            if tainted {
                Color32::from_rgb(206, 178, 165)
            } else {
                Color32::from_rgb(242, 218, 204)
            }
        }
    };

    let mut head = Vec::with_capacity(20);
    for i in 0..20 {
        let a = (i as f32) * TAU / 20.0;
        head.push(Pos2::new(c.x + a.cos() * r * 1.04, c.y + a.sin() * r * 0.88));
    }
    painter.add(Shape::convex_polygon(head.clone(), skin, Stroke::NONE));
    painter.add(Shape::closed_line(head, Stroke::new(2.0_f32, outline)));

    // Tears (unless Forgotten/Keeper/Azazel)
    if !matches!(base_id, 7 | 12 | 14) {
        for side in [-1.0_f32, 1.0] {
            let tx = c.x + side * r * 0.4;
            let tr = Rect::from_min_max(
                Pos2::new(tx - r * 0.11, c.y + r * 0.06),
                Pos2::new(tx + r * 0.11, c.y + r * 0.78),
            );
            painter.rect_filled(tr, CornerRadius::same(2), tear);
        }
    }

    // Eyes by character archetype
    for side in [-1.0_f32, 1.0] {
        let ex = c.x + side * r * 0.38;
        let ey = c.y - r * 0.02;
        if matches!(base_id, 4 | 12) {
            // X eyes (??? and Keeper)
            let xs = r * 0.18;
            let xst = Stroke::new(2.0_f32, ink);
            painter.line_segment([Pos2::new(ex - xs, ey - xs), Pos2::new(ex + xs, ey + xs)], xst);
            painter.line_segment([Pos2::new(ex + xs, ey - xs), Pos2::new(ex - xs, ey + xs)], xst);
        } else if base_id == 7 {
            // Azazel glowing crimson eyes
            painter.circle_filled(Pos2::new(ex, ey), r * 0.21, BLOOD_BRIGHT);
        } else if base_id == 2 && side > 0.0 {
            // Cain eyepatch on right eye
            painter.circle_filled(Pos2::new(ex, ey), r * 0.28, ink);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.9, c.y - r * 0.45), Pos2::new(c.x + r * 0.95, c.y + r * 0.08)],
                Stroke::new(2.0_f32, ink),
            );
        } else {
            painter.circle_filled(Pos2::new(ex, ey), r * 0.21, ink);
            painter.circle_filled(Pos2::new(ex - r * 0.06, ey - r * 0.07), r * 0.07, Color32::WHITE);
        }
    }

    // Character-specific iconic headgear / accessory
    match base_id {
        1 => {
            // Magdalene golden curls
            for dx in [-0.72_f32, -0.35, 0.0, 0.35, 0.72] {
                painter.circle_filled(
                    Pos2::new(c.x + dx * r, c.y - r * 0.78),
                    r * 0.26,
                    Color32::from_rgb(225, 186, 78),
                );
            }
        }
        3 => {
            // Judas red Fez
            let fez = vec![
                Pos2::new(c.x - r * 0.42, c.y - r * 0.76),
                Pos2::new(c.x - r * 0.32, c.y - r * 1.24),
                Pos2::new(c.x + r * 0.32, c.y - r * 1.24),
                Pos2::new(c.x + r * 0.42, c.y - r * 0.76),
            ];
            painter.add(Shape::convex_polygon(fez, BLOOD_RED, Stroke::new(1.6_f32, outline)));
        }
        5 => {
            // Eve black hair bangs
            painter.line_segment(
                [Pos2::new(c.x - r * 0.92, c.y - r * 0.4), Pos2::new(c.x + r * 0.92, c.y - r * 0.4)],
                Stroke::new(5.0_f32, Color32::from_rgb(35, 28, 32)),
            );
        }
        6 => {
            // Samson red headband
            painter.line_segment(
                [Pos2::new(c.x - r * 0.98, c.y - r * 0.44), Pos2::new(c.x + r * 0.98, c.y - r * 0.44)],
                Stroke::new(4.2_f32, BLOOD_RED),
            );
        }
        7 | 11 => {
            // Azazel / Lilith horns
            let horn_st = Stroke::new(2.8_f32, if base_id == 7 { outline } else { BLOOD_RED });
            painter.line_segment(
                [Pos2::new(c.x - r * 0.55, c.y - r * 0.7), Pos2::new(c.x - r * 0.85, c.y - r * 1.22)],
                horn_st,
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.55, c.y - r * 0.7), Pos2::new(c.x + r * 0.85, c.y - r * 1.22)],
                horn_st,
            );
        }
        13 => {
            // Apollyon grey stone wings/horns
            painter.line_segment(
                [Pos2::new(c.x - r * 0.4, c.y - r * 0.82), Pos2::new(c.x - r * 0.65, c.y - r * 1.2)],
                Stroke::new(2.4_f32, Color32::from_rgb(138, 134, 140)),
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.4, c.y - r * 0.82), Pos2::new(c.x + r * 0.65, c.y - r * 1.2)],
                Stroke::new(2.4_f32, Color32::from_rgb(138, 134, 140)),
            );
        }
        15 => {
            // Bethany blue braided hair accent
            for side in [-1.0_f32, 1.0] {
                painter.circle_filled(
                    Pos2::new(c.x + side * r * 0.92, c.y - r * 0.35),
                    r * 0.24,
                    Color32::from_rgb(92, 62, 50),
                );
            }
        }
        _ => {}
    }

    // Tainted cracks & crimson scar
    if tainted {
        let sc = Stroke::new(2.0_f32, TAINTED_RED);
        painter.line_segment(
            [Pos2::new(c.x - r * 0.52, c.y - r * 0.55), Pos2::new(c.x - r * 0.14, c.y - r * 0.22)],
            sc,
        );
        painter.line_segment(
            [Pos2::new(c.x + r * 0.22, c.y + r * 0.32), Pos2::new(c.x + r * 0.58, c.y + r * 0.55)],
            sc,
        );
    }
}
