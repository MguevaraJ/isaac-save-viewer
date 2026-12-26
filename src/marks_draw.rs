#![allow(dead_code)]
//! Authentic Binding of Isaac: Repentance+ Post-It Note Completion Marks renderer
//! and procedural Isaac window icon.
//!
//! Official Repentance / Repentance+ Post-It Note visual rules:
//! - Layout (3x4):
//!     Row 1: Mom's Heart (Heart) | Isaac (Cross)       | Boss Rush (Star)
//!     Row 2: Satan (Inv. Cross)  | ??? (Polaroid)      | The Lamb (Negative)
//!     Row 3: Mega Satan (Brim)   | Greed/ier (Cent)    | Hush (Hush Face)
//!     Row 4: Mother (Knife)      | The Beast (Note)    | [Delirium indicator]
//! - Delirium transforms the Post-It paper itself:
//!     0 = Clean crisp cream Post-It
//!     1 (Normal) = Crumpled/wrinkled jagged edges & fold creases
//!     2 (Hard)   = Crumpled + blood-stained crimson edges & splatters!
//! - Mark Ink Rules:
//!     0 = Faint ghost pencil outline
//!     1 (Normal) = Solid black charcoal ink
//!     2 (Hard)   = Black charcoal ink with bold BLOOD-RED outline/halo!

use crate::isaac_theme::{
    hash_jitter, BLOOD_BRIGHT, BLOOD_RED, INK, INK_GHOST, PAPER_SHADOW, POSTIT_BLOODY,
    POSTIT_CREAM, POSTIT_WRINKLE,
};
use crate::parser::{CharacterMarks, Edition, MarkDef, MarkKind};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::TAU;

/// Official in-game Post-It grid order (matches Repentance / Repentance+ completion_widget.png).
/// Note: Delirium (kind == MarkKind::Delirium) also transforms the Post-It paper itself.
const POSTIT_ORDER_REP: &[MarkKind] = &[
    MarkKind::MomsHeart,
    MarkKind::Isaac,
    MarkKind::BossRush,
    MarkKind::Satan,
    MarkKind::BlueBaby,
    MarkKind::Lamb,
    MarkKind::MegaSatan,
    MarkKind::Greed,
    MarkKind::Hush,
    MarkKind::Mother,
    MarkKind::Beast,
    MarkKind::Delirium,
];

const POSTIT_ORDER_REBIRTH: &[MarkKind] = &[
    MarkKind::MomsHeart,
    MarkKind::Isaac,
    MarkKind::BossRush,
    MarkKind::Satan,
    MarkKind::BlueBaby,
    MarkKind::Lamb,
];

const POSTIT_ORDER_AB: &[MarkKind] = &[
    MarkKind::MomsHeart,
    MarkKind::Isaac,
    MarkKind::BossRush,
    MarkKind::Satan,
    MarkKind::BlueBaby,
    MarkKind::Lamb,
    MarkKind::MegaSatan,
    MarkKind::Greed,
    MarkKind::Hush,
];

const POSTIT_ORDER_ABP: &[MarkKind] = &[
    MarkKind::MomsHeart,
    MarkKind::Isaac,
    MarkKind::BossRush,
    MarkKind::Satan,
    MarkKind::BlueBaby,
    MarkKind::Lamb,
    MarkKind::MegaSatan,
    MarkKind::Greed,
    MarkKind::Hush,
    MarkKind::Delirium,
];

fn postit_order_for_edition(edition: Edition) -> &'static [MarkKind] {
    match edition {
        Edition::Rebirth => POSTIT_ORDER_REBIRTH,
        Edition::Afterbirth => POSTIT_ORDER_AB,
        Edition::AfterbirthPlus => POSTIT_ORDER_ABP,
        Edition::Repentance | Edition::RepentancePlus | Edition::Unknown => POSTIT_ORDER_REP,
    }
}

/// Draw a single completion mark glyph with authentic Isaac ink styling:
/// - `level == 0`: faint ghost pencil outline
/// - `level == 1`: solid dark charcoal ink (Normal)
/// - `level == 2`: dark charcoal ink wrapped in a bold crimson Hard-Mode halo!
pub fn draw_postit_mark(painter: &egui::Painter, rect: Rect, kind: MarkKind, level: u8) {
    match level {
        0 => {
            draw_mark_glyph_styled(painter, rect, kind, INK_GHOST, 1.25, false);
        }
        1 => {
            draw_mark_glyph_styled(painter, rect, kind, INK, 2.0, true);
        }
        _ => {
            // Hard Mode: bold crimson outer halo first, then crisp black ink core!
            draw_mark_glyph_styled(painter, rect, kind, BLOOD_BRIGHT, 4.4, true);
            draw_mark_glyph_styled(painter, rect, kind, INK, 1.85, true);
        }
    }
}

fn draw_mark_glyph_styled(
    painter: &egui::Painter,
    rect: Rect,
    kind: MarkKind,
    color: Color32,
    thickness: f32,
    filled_shapes: bool,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let scale = (r / 11.0).clamp(0.75, 2.2);
    let sw = thickness * scale;
    let stroke = Stroke::new(sw, color);

    match kind {
        MarkKind::MomsHeart => {
            let tl = Pos2::new(c.x - r * 0.38, c.y - r * 0.24);
            let tr = Pos2::new(c.x + r * 0.38, c.y - r * 0.24);
            if filled_shapes {
                let extra = (sw - 1.8 * scale).max(0.0) * 0.55;
                painter.circle_filled(tl, r * 0.42 + extra, color);
                painter.circle_filled(tr, r * 0.42 + extra, color);
                let tri = vec![
                    Pos2::new(c.x - r * 0.80 - extra, c.y - r * 0.12),
                    Pos2::new(c.x + r * 0.80 + extra, c.y - r * 0.12),
                    Pos2::new(c.x, c.y + r * 0.90 + extra),
                ];
                painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            } else {
                let pts = vec![
                    Pos2::new(c.x, c.y - r * 0.34),
                    Pos2::new(c.x - r * 0.44, c.y - r * 0.66),
                    Pos2::new(c.x - r * 0.82, c.y - r * 0.18),
                    Pos2::new(c.x, c.y + r * 0.84),
                    Pos2::new(c.x + r * 0.82, c.y - r * 0.18),
                    Pos2::new(c.x + r * 0.44, c.y - r * 0.66),
                ];
                painter.add(Shape::closed_line(pts, stroke));
            }
        }
        MarkKind::Isaac => {
            // Upright Cross
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.95), Pos2::new(c.x, c.y + r * 0.95)], stroke);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.64, c.y - r * 0.28), Pos2::new(c.x + r * 0.64, c.y - r * 0.28)],
                stroke,
            );
        }
        MarkKind::Satan => {
            // Inverted Cross
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.95), Pos2::new(c.x, c.y + r * 0.95)], stroke);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.64, c.y + r * 0.32), Pos2::new(c.x + r * 0.64, c.y + r * 0.32)],
                stroke,
            );
        }
        MarkKind::BossRush => {
            // 5-Pointed Star
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = (i as f32) * TAU / 10.0 - TAU / 4.0;
                let rad = if i % 2 == 0 { r * 0.96 } else { r * 0.42 };
                pts.push(Pos2::new(c.x + ang.cos() * rad, c.y + ang.sin() * rad));
            }
            painter.add(Shape::closed_line(pts, stroke));
        }
        MarkKind::BlueBaby => {
            // The Polaroid (white square frame with bottom border + dark photo window)
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.56, r * 1.72));
            painter.rect_stroke(box_r, CornerRadius::same(1), stroke, StrokeKind::Middle);
            let inner = Rect::from_min_max(
                Pos2::new(box_r.left() + r * 0.24, box_r.top() + r * 0.22),
                Pos2::new(box_r.right() - r * 0.24, box_r.bottom() - r * 0.50),
            );
            painter.rect_stroke(inner, CornerRadius::ZERO, Stroke::new(sw * 0.65, color), StrokeKind::Middle);
        }
        MarkKind::Lamb => {
            // The Negative (dark filled photo square with crisp border)
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.56, r * 1.72));
            if filled_shapes {
                let extra = (sw - 1.8 * scale).max(0.0) * 0.4;
                painter.rect_filled(box_r.expand(extra), CornerRadius::same(1), color);
            } else {
                painter.rect_stroke(box_r, CornerRadius::same(1), stroke, StrokeKind::Middle);
                painter.line_segment([box_r.left_top(), box_r.right_bottom()], stroke);
            }
        }
        MarkKind::MegaSatan => {
            // Iconic Brimstone / Horned Leviathan Skull
            let head_c = Pos2::new(c.x, c.y + r * 0.22);
            painter.circle_stroke(head_c, r * 0.52, stroke);
            // Curved devil horns
            painter.line_segment(
                [Pos2::new(c.x - r * 0.36, c.y - r * 0.20), Pos2::new(c.x - r * 0.74, c.y - r * 0.88)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.36, c.y - r * 0.20), Pos2::new(c.x + r * 0.74, c.y - r * 0.88)],
                stroke,
            );
            // Eye dots
            painter.circle_filled(Pos2::new(head_c.x - r * 0.19, head_c.y - r * 0.04), r * 0.13, color);
            painter.circle_filled(Pos2::new(head_c.x + r * 0.19, head_c.y - r * 0.04), r * 0.13, color);
        }
        MarkKind::Greed => {
            // Cent Sign (¢)
            painter.circle_stroke(c, r * 0.64, stroke);
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.94), Pos2::new(c.x, c.y + r * 0.94)],
                stroke,
            );
        }
        MarkKind::Hush => {
            // Hush Face (squashed head + hollow eyes + wide O mouth)
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.circle_filled(Pos2::new(c.x - r * 0.30, c.y - r * 0.16), r * 0.15, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.30, c.y - r * 0.16), r * 0.15, color);
            let mouth = Rect::from_center_size(
                Pos2::new(c.x, c.y + r * 0.30),
                Vec2::new(r * 0.58, r * 0.34),
            );
            painter.rect_stroke(mouth, CornerRadius::same(4), Stroke::new(sw * 0.8, color), StrokeKind::Middle);
        }
        MarkKind::Delirium => {
            // Crumpled / Dripping Delirium Blob
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = (i as f32) * TAU / 10.0;
                let rad = if i % 2 == 0 { r * 0.88 } else { r * 0.62 };
                pts.push(Pos2::new(c.x + ang.cos() * rad, c.y + ang.sin() * rad));
            }
            painter.add(Shape::closed_line(pts, stroke));
            painter.circle_filled(Pos2::new(c.x - r * 0.24, c.y - r * 0.08), r * 0.13, color);
            painter.circle_filled(Pos2::new(c.x + r * 0.24, c.y - r * 0.08), r * 0.13, color);
        }
        MarkKind::Mother => {
            // Mom's Knife (iconic Repentance Mother mark)
            painter.line_segment(
                [Pos2::new(c.x - r * 0.72, c.y + r * 0.72), Pos2::new(c.x + r * 0.74, c.y - r * 0.74)],
                Stroke::new(sw * 1.15, color),
            );
            // Crossguard
            painter.line_segment(
                [Pos2::new(c.x - r * 0.54, c.y + r * 0.12), Pos2::new(c.x - r * 0.12, c.y + r * 0.54)],
                stroke,
            );
            // Blade tip edge
            painter.line_segment(
                [Pos2::new(c.x + r * 0.74, c.y - r * 0.74), Pos2::new(c.x + r * 0.15, c.y - r * 0.52)],
                Stroke::new(sw * 0.8, color),
            );
        }
        MarkKind::Beast => {
            // Dad's Note (iconic Repentance Beast mark)
            let page = Rect::from_center_size(c, Vec2::new(r * 1.38, r * 1.68));
            painter.rect_stroke(page, CornerRadius::same(1), stroke, StrokeKind::Middle);
            for dy in [-0.36_f32, 0.0, 0.36] {
                painter.line_segment(
                    [Pos2::new(c.x - r * 0.38, c.y + r * dy), Pos2::new(c.x + r * 0.38, c.y + r * dy)],
                    Stroke::new(sw * 0.7, color),
                );
            }
        }
    }
}

/// Build the polygon outline of a Post-It note:
/// - `delirium_lvl == 0`: Clean slightly hand-drawn rectangle
/// - `delirium_lvl >= 1`: Crumpled jagged polygon!
fn build_postit_polygon(rect: Rect, delirium_lvl: u8, seed: u64) -> Vec<Pos2> {
    let amp = if delirium_lvl >= 1 { 4.2 } else { 1.1 };
    let segs = if delirium_lvl >= 1 { 6usize } else { 3usize };
    let mut pts = Vec::with_capacity(segs * 4);

    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.left() + rect.width() * t;
        let y = rect.top() + hash_jitter(seed, i as u64) * amp;
        pts.push(Pos2::new(x, y));
    }
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.right() + hash_jitter(seed, 20 + i as u64) * amp;
        let y = rect.top() + rect.height() * t;
        pts.push(Pos2::new(x, y));
    }
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.right() - rect.width() * t;
        let y = rect.bottom() + hash_jitter(seed, 40 + i as u64) * amp;
        pts.push(Pos2::new(x, y));
    }
    for i in 0..segs {
        let t = i as f32 / segs as f32;
        let x = rect.left() + hash_jitter(seed, 60 + i as u64) * amp;
        let y = rect.bottom() - rect.height() * t;
        pts.push(Pos2::new(x, y));
    }
    pts
}

/// Draw the complete authentic Repentance+ Post-It Note for a character!
/// Includes Delirium crumpled / bloody paper transformation, interactive per-mark hover tooltips,
/// and exact Repentance+ 3×4 symbol placement.
pub fn draw_authentic_postit(
    ui: &mut egui::Ui,
    ch: &CharacterMarks,
    edition: Edition,
    size: Vec2,
    interactive_tooltips: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();

    let delirium_lvl = ch
        .marks
        .iter()
        .find(|(m, _)| m.kind == MarkKind::Delirium)
        .map(|(_, l)| *l)
        .unwrap_or(0);

    let seed = (ch.id as u64).wrapping_mul(31) + 901;
    let note_rect = rect.shrink(4.0);
    let poly = build_postit_polygon(note_rect, delirium_lvl, seed);

    // Shadow behind post-it
    let shadow_poly: Vec<Pos2> = poly.iter().map(|p| *p + Vec2::new(3.0, 3.8)).collect();
    painter.add(Shape::convex_polygon(shadow_poly, PAPER_SHADOW, Stroke::NONE));

    // Paper body color (depends on Delirium state!)
    let paper_fill = match delirium_lvl {
        2 => POSTIT_BLOODY,
        1 => POSTIT_WRINKLE,
        _ => POSTIT_CREAM,
    };

    // Draw paper fill (approximate polygon via filled rect + stroke for non-convex safety)
    painter.rect_filled(note_rect, CornerRadius::same(1), paper_fill);

    // Top adhesive strip shadow
    let sticky_band = Rect::from_min_max(
        note_rect.min,
        Pos2::new(note_rect.right(), note_rect.top() + (note_rect.height() * 0.11).clamp(7.0, 16.0)),
    );
    painter.rect_filled(
        sticky_band,
        CornerRadius::ZERO,
        Color32::from_rgba_premultiplied(186, 168, 126, 56),
    );

    // If Delirium >= 1: draw authentic paper crumple/wrinkle creases!
    if delirium_lvl >= 1 {
        let crease = Stroke::new(1.1_f32, Color32::from_rgba_premultiplied(134, 114, 86, 95));
        painter.line_segment(
            [
                Pos2::new(note_rect.left() + note_rect.width() * 0.12, note_rect.top() + note_rect.height() * 0.08),
                Pos2::new(note_rect.left() + note_rect.width() * 0.62, note_rect.top() + note_rect.height() * 0.44),
            ],
            crease,
        );
        painter.line_segment(
            [
                Pos2::new(note_rect.right() - note_rect.width() * 0.14, note_rect.top() + note_rect.height() * 0.25),
                Pos2::new(note_rect.left() + note_rect.width() * 0.28, note_rect.bottom() - note_rect.height() * 0.22),
            ],
            crease,
        );
        painter.line_segment(
            [
                Pos2::new(note_rect.left() + note_rect.width() * 0.45, note_rect.bottom() - note_rect.height() * 0.34),
                Pos2::new(note_rect.right() - note_rect.width() * 0.10, note_rect.bottom() - note_rect.height() * 0.08),
            ],
            crease,
        );
    }

    // If Delirium == 2 (Hard): blood-stained crimson edge halo & corner splatters!
    if delirium_lvl == 2 {
        painter.add(Shape::closed_line(
            poly.clone(),
            Stroke::new(4.2_f32, Color32::from_rgba_premultiplied(190, 32, 32, 165)),
        ));
        // Subtle blood splatters near edges
        let splat_col = Color32::from_rgba_premultiplied(178, 28, 28, 130);
        painter.circle_filled(
            Pos2::new(note_rect.right() - 9.0, note_rect.bottom() - 10.0),
            (note_rect.width() * 0.045).clamp(2.5, 6.0),
            splat_col,
        );
        painter.circle_filled(
            Pos2::new(note_rect.left() + 8.0, note_rect.bottom() - 16.0),
            (note_rect.width() * 0.032).clamp(2.0, 4.5),
            splat_col,
        );
        painter.circle_filled(
            Pos2::new(note_rect.right() - 12.0, note_rect.top() + 14.0),
            (note_rect.width() * 0.028).clamp(1.8, 4.0),
            splat_col,
        );
    }

    // Post-It outer ink border
    let border_col = if delirium_lvl == 2 { BLOOD_RED } else { INK };
    painter.add(Shape::closed_line(poly, Stroke::new(1.7_f32, border_col)));

    // Render marks in exact Repentance+ grid order
    let order = postit_order_for_edition(edition);
    let cols = 3usize;
    let rows = (order.len() + cols - 1) / cols;

    let pad_x = note_rect.width() * 0.10;
    let pad_top = note_rect.height() * 0.14;
    let pad_bot = note_rect.height() * 0.08;
    let grid_rect = Rect::from_min_max(
        Pos2::new(note_rect.left() + pad_x, note_rect.top() + pad_top),
        Pos2::new(note_rect.right() - pad_x, note_rect.bottom() - pad_bot),
    );
    let cell_w = grid_rect.width() / cols as f32;
    let cell_h = grid_rect.height() / rows as f32;

    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    let mut hovered_mark: Option<(MarkDef, u8)> = None;

    for (idx, kind) in order.iter().enumerate() {
        let Some(&(mdef, lvl)) = ch.marks.iter().find(|(m, _)| m.kind == *kind) else {
            continue;
        };
        let col = idx % cols;
        let row = idx / cols;
        let cell_r = Rect::from_min_size(
            Pos2::new(grid_rect.left() + col as f32 * cell_w, grid_rect.top() + row as f32 * cell_h),
            Vec2::new(cell_w, cell_h),
        );
        let glyph_size = cell_w.min(cell_h) * 0.74;
        let glyph_r = Rect::from_center_size(cell_r.center(), Vec2::splat(glyph_size));

        draw_postit_mark(painter, glyph_r, mdef.kind, lvl);

        if interactive_tooltips {
            if let Some(hp) = hover_pos {
                if cell_r.contains(hp) && response.hovered() {
                    hovered_mark = Some((mdef, lvl));
                }
            }
        }
    }

    if let Some((mdef, lvl)) = hovered_mark {
        let lvl_str = match lvl {
            2 => "Hard (Borde Rojo)",
            1 => "Normal (Tinta Negra)",
            _ => "Pendiente",
        };
        let extra = if mdef.kind == MarkKind::Delirium {
            "\n(En el juego arruga y ensangrienta el papel del Post-It)"
        } else {
            ""
        };
        response.clone().on_hover_text(format!("{} — {}: {}{}", ch.name, mdef.name, lvl_str, extra));
    }

    response
}

/// Generate a crisp 64x64 RGBA window icon (Parchment Isaac sketch + tears + live green dot).
pub fn make_window_icon() -> egui::IconData {
    let w = 64usize;
    let h = 64usize;
    let mut rgba = vec![0u8; w * h * 4];

    let set_px = |buf: &mut [u8], x: usize, y: usize, col: [u8; 4]| {
        if x < w && y < h {
            let i = (y * w + x) * 4;
            buf[i..i + 4].copy_from_slice(&col);
        }
    };

    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 32.0).abs().max(0.0);
            let dy = (fy - 32.0).abs().max(0.0);
            let in_bg = (dx <= 26.0 || dy <= 26.0)
                || ((dx - 26.0).hypot(dy - 26.0) <= 6.0);
            if !in_bg {
                continue;
            }
            let border = (dx > 28.5 || dy > 28.5)
                || (dx > 26.0 && dy > 26.0 && (dx - 26.0).hypot(dy - 26.0) > 3.2);
            let mut col = if border {
                [43, 35, 30, 255] // Charcoal ink border
            } else {
                [238, 224, 198, 255] // Warm sketchbook paper
            };

            // Isaac head outline & skin
            let hx = (fx - 32.0) / 20.5;
            let hy = (fy - 32.0) / 18.0;
            let hd = hx * hx + hy * hy;
            if hd <= 1.08 && hd > 0.86 {
                col = [43, 35, 30, 255];
            } else if hd <= 0.86 {
                col = [244, 220, 206, 255];
            }

            // Tears
            if ((fx - 24.0).abs() <= 3.0 && fy >= 33.0 && fy <= 47.0)
                || ((fx - 40.0).abs() <= 3.0 && fy >= 33.0 && fy <= 47.0)
            {
                col = [74, 152, 214, 255];
            }
            // Eyes
            if (fx - 24.0).hypot(fy - 31.0) <= 4.3 || (fx - 40.0).hypot(fy - 31.0) <= 4.3 {
                col = [36, 28, 26, 255];
            }
            // Eye highlights
            if (fx - 22.8).hypot(fy - 29.6) <= 1.5 || (fx - 38.8).hypot(fy - 29.6) <= 1.5 {
                col = [255, 255, 255, 255];
            }
            // Live green ink seal top-right
            let gd = (fx - 52.0).hypot(fy - 12.0);
            if gd <= 7.5 {
                col = [43, 35, 30, 255];
            }
            if gd <= 5.5 {
                col = [47, 155, 76, 255];
            }

            set_px(&mut rgba, x, y, col);
        }
    }

    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}
