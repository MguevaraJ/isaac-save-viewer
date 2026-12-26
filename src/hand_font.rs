//! Game-Extracted Handwritten Isaac Menu Font (`HandMenu` + `HandSmall`).
//!
//! Builds two crisp, white-ink RGBA bitmap font atlases (`HandMenu` at native ~18px cap height
//! and `HandSmall` at clean area-filtered ~11px cap height) at runtime directly from the user's
//! locally cached official Repentance+ transparent-background menu sheets.
//!
//! Preserves The Binding of Isaac's exact 2-tier pixel-art ink finish:
//!   - Core ink (`alpha = 255`, renders as exact `#372B2D` charcoal ink)
//!   - Official hand-placed 1px soft corner anti-aliasing (`alpha = 100`, blends over `#E9DADF`
//!     paper to exact `#9F9698`, matching `gamemenu.png` / `statsmenu.png` / `endingsmenu.png`!)
//! Zero official game pixels are stored in the repository.

use crate::bmfont::{BmFontData, BmGlyph};
use image::{Rgba, RgbaImage};
use std::collections::{HashMap, VecDeque};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

pub struct BuiltHandFont {
    pub data: BmFontData,
    pub atlas: RgbaImage,
}

pub struct BuiltHandFonts {
    pub menu: BuiltHandFont,
    pub small: BuiltHandFont,
}

#[derive(Clone, Copy)]
struct GlyphSpec {
    ch: char,
    sheet: &'static str,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    keep_components: usize,
}

/// 100% transparent-background official game glyphs (with +1px margin to keep all native `#9F9698` AA pixels!).
const GLYPH_SPECS: &[GlyphSpec] = &[
    GlyphSpec { ch: 'A', sheet: "endingsmenu.png", x: 195, y: 232, w: 16, h: 20, keep_components: 1 },
    GlyphSpec { ch: 'B', sheet: "onlinemenu.png", x: 240, y: 34, w: 15, h: 22, keep_components: 1 },
    GlyphSpec { ch: 'C', sheet: "endingsmenu.png", x: 259, y: 230, w: 13, h: 20, keep_components: 1 },
    GlyphSpec { ch: 'D', sheet: "statsmenu.png", x: 172, y: 257, w: 15, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'E', sheet: "statsmenu.png", x: 160, y: 294, w: 13, h: 20, keep_components: 1 },
    GlyphSpec { ch: 'F', sheet: "endingsmenu.png", x: 161, y: 232, w: 13, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'G', sheet: "statsmenu.png", x: 211, y: 257, w: 19, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'H', sheet: "onlinemenu.png", x: 334, y: 15, w: 16, h: 18, keep_components: 1 },
    GlyphSpec { ch: 'I', sheet: "statsmenu.png", x: 186, y: 256, w: 8, h: 22, keep_components: 1 },
    GlyphSpec { ch: 'J', sheet: "charactermenu.png", x: 440, y: 808, w: 16, h: 18, keep_components: 1 },
    GlyphSpec { ch: 'K', sheet: "onlinemenu.png", x: 258, y: 6, w: 14, h: 18, keep_components: 1 },
    GlyphSpec { ch: 'L', sheet: "endingsmenu.png", x: 209, y: 232, w: 13, h: 19, keep_components: 1 },
    GlyphSpec { ch: 'M', sheet: "statsmenu.png", x: 189, y: 228, w: 23, h: 23, keep_components: 1 },
    GlyphSpec { ch: 'N', sheet: "endingsmenu.png", x: 180, y: 233, w: 16, h: 20, keep_components: 1 },
    GlyphSpec { ch: 'O', sheet: "gamemenu.png", x: 222, y: 487, w: 16, h: 18, keep_components: 1 },
    GlyphSpec { ch: 'P', sheet: "onlinemenu.png", x: 5, y: 400, w: 13, h: 20, keep_components: 1 },
    GlyphSpec { ch: 'Q', sheet: "onlinemenu.png", x: 211, y: 0, w: 19, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'R', sheet: "gamemenu.png", x: 167, y: 308, w: 16, h: 22, keep_components: 1 },
    GlyphSpec { ch: 'S', sheet: "statsmenu.png", x: 211, y: 227, w: 18, h: 24, keep_components: 1 },
    GlyphSpec { ch: 'T', sheet: "statsmenu.png", x: 212, y: 291, w: 19, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'U', sheet: "onlinemenu.png", x: 229, y: 3, w: 14, h: 16, keep_components: 1 },
    GlyphSpec { ch: 'V', sheet: "charactermenu.png", x: 20, y: 425, w: 14, h: 15, keep_components: 1 },
    GlyphSpec { ch: 'W', sheet: "gamemenu.png", x: 62, y: 303, w: 20, h: 21, keep_components: 1 },
    GlyphSpec { ch: 'X', sheet: "optionsmenu.png", x: 23, y: 241, w: 15, h: 19, keep_components: 1 },
    GlyphSpec { ch: 'Y', sheet: "onlinemenu.png", x: 40, y: 399, w: 16, h: 19, keep_components: 1 },
    GlyphSpec { ch: 'Z', sheet: "charactermenu.png", x: 114, y: 329, w: 9, h: 14, keep_components: 1 },

    GlyphSpec { ch: '0', sheet: "endingsmenu.png", x: 399, y: 102, w: 12, h: 18, keep_components: 1 },
    GlyphSpec { ch: '1', sheet: "endingsmenu.png", x: 462, y: 40, w: 6, h: 19, keep_components: 1 },
    GlyphSpec { ch: '2', sheet: "endingsmenu.png", x: 461, y: 69, w: 15, h: 20, keep_components: 1 },
    GlyphSpec { ch: '3', sheet: "endingsmenu.png", x: 460, y: 101, w: 14, h: 21, keep_components: 1 },
    GlyphSpec { ch: '4', sheet: "endingsmenu.png", x: 459, y: 132, w: 16, h: 22, keep_components: 1 },
    GlyphSpec { ch: '5', sheet: "endingsmenu.png", x: 461, y: 164, w: 15, h: 22, keep_components: 1 },
    GlyphSpec { ch: '6', sheet: "endingsmenu.png", x: 460, y: 197, w: 14, h: 22, keep_components: 1 },
    GlyphSpec { ch: '7', sheet: "endingsmenu.png", x: 460, y: 229, w: 18, h: 21, keep_components: 1 },
    GlyphSpec { ch: '8', sheet: "endingsmenu.png", x: 395, y: 35, w: 17, h: 25, keep_components: 1 },
    GlyphSpec { ch: '9', sheet: "endingsmenu.png", x: 397, y: 67, w: 15, h: 23, keep_components: 1 },

    GlyphSpec { ch: '!', sheet: "menu_dailyrun.png", x: 113, y: 245, w: 12, h: 22, keep_components: 2 },
    GlyphSpec { ch: '?', sheet: "charactermenu.png", x: 8, y: 451, w: 15, h: 24, keep_components: 2 },
    GlyphSpec { ch: '.', sheet: "charactermenu.png", x: 11, y: 468, w: 8, h: 8, keep_components: 1 },
];

/// Extract a native Isaac glyph preserving BOTH solid core ink (`alpha = 255`) AND the game's
/// hand-placed 1px soft anti-aliasing halo (`alpha = 100`), while isolating the glyph from any
/// neighboring letters via Core-only connected-component filtering.
fn extract_aa_glyph(img: &RgbaImage, spec: GlyphSpec) -> Option<RgbaImage> {
    let iw = img.width();
    let ih = img.height();
    let w = spec.w.min(iw.saturating_sub(spec.x)) as usize;
    let h = spec.h.min(ih.saturating_sub(spec.y)) as usize;
    if w == 0 || h == 0 {
        return None;
    }

    // 0 = empty, 1 = official AA pixel (alpha=100), 2 = solid core ink (alpha=255)
    let mut cls = vec![0u8; w * h];
    let mut aa_alpha = vec![0u8; w * h];
    for dy in 0..h {
        for dx in 0..w {
            let p = img.get_pixel(spec.x + dx as u32, spec.y + dy as u32);
            let luma = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
            let idx = dy * w + dx;
            if p[3] >= 180 {
                if luma <= 112.0 {
                    cls[idx] = 2;
                    aa_alpha[idx] = 255;
                } else if luma <= 198.0 {
                    // Official `#9F9698` pixel-art AA pixel -> blends to exact `#9F9698` over `#E9DADF` paper!
                    cls[idx] = 1;
                    aa_alpha[idx] = 100;
                }
            } else if p[3] >= 40 && luma <= 130.0 {
                // Official semi-transparent AA pixel (e.g., `charactermenu.png` `(0,3,1,81)`)
                cls[idx] = 1;
                aa_alpha[idx] = p[3].clamp(75, 110);
            }
        }
    }

    // Connected components on CORE pixels ONLY (prevents AA halos from bridging adjacent letters!)
    let mut comp_id = vec![0usize; w * h];
    let mut comp_sizes: Vec<(usize, usize)> = Vec::new();
    let mut next_id = 1usize;
    let mut q = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if cls[idx] == 2 && comp_id[idx] == 0 {
                let id = next_id;
                next_id += 1;
                comp_id[idx] = id;
                q.push_back((x, y));
                let mut sz = 0usize;
                while let Some((cx, cy)) = q.pop_front() {
                    sz += 1;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let nx = cx as i32 + dx;
                            let ny = cy as i32 + dy;
                            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                                let ni = ny as usize * w + nx as usize;
                                if cls[ni] == 2 && comp_id[ni] == 0 {
                                    comp_id[ni] = id;
                                    q.push_back((nx as usize, ny as usize));
                                }
                            }
                        }
                    }
                }
                comp_sizes.push((id, sz));
            }
        }
    }
    if comp_sizes.is_empty() {
        return None;
    }
    comp_sizes.sort_by(|a, b| b.1.cmp(&a.1));
    let keep: Vec<usize> = comp_sizes
        .iter()
        .take(spec.keep_components.max(1))
        .map(|&(id, _)| id)
        .collect();

    // Keep all pixels belonging to kept Core components + official AA pixels 4-adjacent to kept cores
    // (and NOT 4-adjacent to discarded neighbor cores).
    let mut out_alpha = vec![0u8; w * h];
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let keep_px = if cls[idx] == 2 {
                keep.contains(&comp_id[idx])
            } else if cls[idx] == 1 {
                let mut adj_kept = false;
                let mut adj_other = false;
                for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let ni = ny as usize * w + nx as usize;
                        if cls[ni] == 2 {
                            if keep.contains(&comp_id[ni]) {
                                adj_kept = true;
                            } else {
                                adj_other = true;
                            }
                        }
                    }
                }
                adj_kept && !adj_other
            } else {
                false
            };

            if keep_px {
                out_alpha[idx] = aa_alpha[idx];
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    if min_x > max_x || min_y > max_y {
        return None;
    }

    let cw = (max_x - min_x + 1) as u32;
    let ch = (max_y - min_y + 1) as u32;
    let mut cropped = RgbaImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let a = out_alpha[(min_y + y as usize) * w + (min_x + x as usize)];
            if a > 0 {
                cropped.put_pixel(x, y, Rgba([255, 255, 255, a]));
            }
        }
    }

    // Keep native pixels 100% untouched whenever height is already in `[17, 21]` (zero resampling artifacts!)
    // Gently smooth-scale slightly shorter/taller glyphs (`U`/`H`/`J`/`K`/`O`/`V`/`Z` or tall `8`/`S`)
    // to uniform ~18px cap height while preserving Isaac's exact 2-tier `#9F9698` AA finish.
    if spec.ch == '.' {
        Some(cropped)
    } else if ch < 17 || ch > 21 {
        let target = if ch < 17 { 18 } else { 20 };
        let nw = ((cw as f32 * (target as f32 / ch as f32)).round() as u32).max(4);
        Some(resample_isaac_aa(&cropped, nw, target))
    } else {
        Some(cropped)
    }
}

/// Smooth area/bilinear alpha resample followed by Isaac's authentic 2-tier pixel-art ink finish
/// (`alpha = 255` solid core + `alpha = 100` soft `#9F9698` AA edge pixels).
fn resample_isaac_aa(src: &RgbaImage, nw: u32, nh: u32) -> RgbaImage {
    let sw = src.width().max(1) as f32;
    let sh = src.height().max(1) as f32;
    let mut out = RgbaImage::new(nw, nh);

    for y in 0..nh {
        let sy0 = (y as f32 * sh / nh as f32).max(0.0);
        let sy1 = ((y + 1) as f32 * sh / nh as f32).min(sh);
        for x in 0..nw {
            let sx0 = (x as f32 * sw / nw as f32).max(0.0);
            let sx1 = ((x + 1) as f32 * sw / nw as f32).min(sw);

            // Area average over source footprint (handles both upscaling and downscaling crisply!)
            let ix0 = sy0.floor() as u32;
            let ix1 = sy1.ceil().min(sh) as u32;
            let jx0 = sx0.floor() as u32;
            let jx1 = sx1.ceil().min(sw) as u32;

            let mut acc = 0.0_f32;
            let mut wsum = 0.0_f32;
            for sy in ix0..ix1.max(ix0 + 1).min(src.height()) {
                let wy = (sy1.min((sy + 1) as f32) - sy0.max(sy as f32)).max(0.0);
                for sx in jx0..jx1.max(jx0 + 1).min(src.width()) {
                    let wx = (sx1.min((sx + 1) as f32) - sx0.max(sx as f32)).max(0.0);
                    let area = wx * wy;
                    if area > 0.0 {
                        acc += src.get_pixel(sx, sy)[3] as f32 * area;
                        wsum += area;
                    }
                }
            }
            let cov = if wsum > 0.0 { acc / wsum } else { 0.0 };
            let a = if cov >= 148.0 {
                255
            } else if cov >= 58.0 {
                100
            } else {
                0
            };
            if a > 0 {
                out.put_pixel(x, y, Rgba([255, 255, 255, a]));
            }
        }
    }
    out
}

/// Draw a marker punctuation glyph with smooth distance-field coverage quantized to Isaac's exact
/// 2-tier pixel-art ink finish (`alpha = 255` solid core + `alpha = 100` soft `#9F9698` edge AA).
fn draw_marker_glyph(w: u32, h: u32, strokes: &[&[(f32, f32)]], radius: f32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for yy in 0..h {
        let py = yy as f32 + 0.5;
        for xx in 0..w {
            let px = xx as f32 + 0.5;
            let mut min_d = f32::INFINITY;
            for seg_list in strokes {
                for win in seg_list.windows(2) {
                    let (x0, y0) = win[0];
                    let (x1, y1) = win[1];
                    let dx = x1 - x0;
                    let dy = y1 - y0;
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 1e-6 {
                        (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let cx = x0 + dx * t;
                    let cy = y0 + dy * t;
                    min_d = min_d.min((px - cx).hypot(py - cy));
                }
            }
            let a = if min_d <= radius {
                255
            } else if min_d <= radius + 0.65 {
                100
            } else {
                0
            };
            if a > 0 {
                img.put_pixel(xx, yy, Rgba([255, 255, 255, a]));
            }
        }
    }
    img
}

fn pack_glyph_atlas(
    extracted: &[(char, RgbaImage)],
    baseline: i16,
    line_height: f32,
    space_adv: i16,
    letter_pad: i16,
) -> BuiltHandFont {
    let atlas_w = 256u32;
    let atlas_h = 256u32;
    let mut atlas = RgbaImage::new(atlas_w, atlas_h);
    let mut glyphs: HashMap<u32, BmGlyph> = HashMap::new();

    let mut cur_x = 2u32;
    let mut cur_y = 2u32;
    let mut row_h = 0u32;

    for (ch, gimg) in extracted {
        let gw = gimg.width();
        let gh = gimg.height();
        if cur_x + gw + 2 >= atlas_w {
            cur_x = 2;
            cur_y += row_h + 2;
            row_h = 0;
        }
        if cur_y + gh + 2 >= atlas_h {
            break;
        }
        for y in 0..gh {
            for x in 0..gw {
                atlas.put_pixel(cur_x + x, cur_y + y, *gimg.get_pixel(x, y));
            }
        }

        let mid_y = (baseline as f32 * 0.50).round() as i16;
        let yoffset: i16 = match *ch {
            '-' | '+' | '=' => baseline - mid_y - (gh as i16 / 2),
            ':' => baseline - (baseline as f32 * 0.44).round() as i16 - (gh as i16 / 2),
            '\'' | '*' => 1,
            ',' => baseline - (gh as i16 * 3 / 5).max(3),
            _ => baseline - gh as i16,
        };
        let extra = if *ch == '1' || *ch == 'I' {
            letter_pad + 1
        } else {
            letter_pad
        };
        let xadvance: i16 = gw as i16 + extra;

        glyphs.insert(
            *ch as u32,
            BmGlyph {
                x: cur_x as u16,
                y: cur_y as u16,
                w: gw as u16,
                h: gh as u16,
                xoffset: 0,
                yoffset,
                xadvance,
                page: 0,
            },
        );

        cur_x += gw + 2;
        row_h = row_h.max(gh);
    }

    glyphs.insert(
        b' ' as u32,
        BmGlyph {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            xoffset: 0,
            yoffset: 0,
            xadvance: space_adv,
            page: 0,
        },
    );

    BuiltHandFont {
        data: BmFontData {
            line_height,
            page_paths: Vec::new(),
            glyphs,
            kerning: HashMap::new(),
        },
        atlas,
    }
}

/// Build both native `HandMenu` (~18px) and crisp `HandSmall` (~11px) Isaac handwritten fonts.
#[cfg(not(target_arch = "wasm32"))]
pub fn build_hand_fonts(assets_root: &Path) -> Option<BuiltHandFonts> {
    let menu_dir = assets_root.join("ui").join("main menu");
    if !menu_dir.is_dir() {
        return None;
    }

    let mut sheets: HashMap<&'static str, RgbaImage> = HashMap::new();
    for spec in GLYPH_SPECS {
        if !sheets.contains_key(spec.sheet) {
            let p = menu_dir.join(spec.sheet);
            if let Ok(bytes) = std::fs::read(&p) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    sheets.insert(spec.sheet, img.to_rgba8());
                }
            }
        }
    }
    build_hand_fonts_from_sheets(&sheets)
}

#[allow(dead_code)]
pub fn build_hand_fonts_from_sheets(sheets: &HashMap<&str, RgbaImage>) -> Option<BuiltHandFonts> {
    let mut menu_glyphs: Vec<(char, RgbaImage)> = Vec::new();
    for &spec in GLYPH_SPECS {
        if let Some(sheet) = sheets.get(spec.sheet) {
            if let Some(g) = extract_aa_glyph(sheet, spec) {
                menu_glyphs.push((spec.ch, g));
            }
        }
    }
    if menu_glyphs.len() < 26 {
        return None;
    }

    // Punctuation drawn with exact Isaac 2-tier pixel-art AA finish
    let extra_punct: [(char, RgbaImage); 15] = [
        ('-', draw_marker_glyph(9, 5, &[&[(1.5, 2.5), (7.5, 2.2)]], 1.25)),
        (',', draw_marker_glyph(7, 9, &[&[(3.8, 1.8), (4.2, 4.2), (1.8, 7.6)]], 1.2)),
        (':', draw_marker_glyph(6, 13, &[&[(3.0, 2.2), (3.0, 3.0)], &[(3.0, 9.8), (3.0, 10.6)]], 1.3)),
        ('/', draw_marker_glyph(11, 18, &[&[(8.5, 1.5), (2.2, 16.5)]], 1.25)),
        ('+', draw_marker_glyph(12, 13, &[&[(6.0, 1.8), (6.0, 11.2)], &[(1.8, 6.5), (10.2, 6.5)]], 1.25)),
        ('#', draw_marker_glyph(14, 16, &[
            &[(5.0, 1.6), (3.0, 14.4)],
            &[(10.4, 1.6), (8.4, 14.4)],
            &[(1.6, 5.4), (12.4, 5.0)],
            &[(1.6, 11.0), (12.0, 10.5)],
        ], 1.05)),
        ('(', draw_marker_glyph(8, 18, &[&[(6.0, 1.5), (3.0, 5.5), (2.2, 9.0), (3.0, 12.5), (6.0, 16.5)]], 1.2)),
        (')', draw_marker_glyph(8, 18, &[&[(2.0, 1.5), (5.0, 5.5), (5.8, 9.0), (5.0, 12.5), (2.0, 16.5)]], 1.2)),
        ('[', draw_marker_glyph(8, 18, &[&[(6.2, 1.8), (2.2, 1.8), (2.2, 16.2), (6.2, 16.2)]], 1.15)),
        (']', draw_marker_glyph(8, 18, &[&[(1.8, 1.8), (5.8, 1.8), (5.8, 16.2), (1.8, 16.2)]], 1.15)),
        ('\'', draw_marker_glyph(5, 8, &[&[(3.2, 1.6), (2.0, 6.4)]], 1.1)),
        ('&', draw_marker_glyph(14, 18, &[&[
            (12.0, 15.5), (4.5, 6.5), (5.2, 2.2), (9.0, 2.2), (8.8, 6.0),
            (2.5, 11.8), (4.5, 15.8), (9.2, 15.0), (12.0, 10.5),
        ]], 1.2)),
        ('*', draw_marker_glyph(11, 11, &[
            &[(5.5, 1.6), (5.5, 9.4)],
            &[(2.2, 3.3), (8.8, 7.7)],
            &[(8.8, 3.3), (2.2, 7.7)],
        ], 1.05)),
        ('%', draw_marker_glyph(14, 17, &[
            &[(11.5, 2.0), (2.5, 15.0)],
            &[(3.5, 3.5), (4.2, 4.2)],
            &[(10.0, 12.5), (10.7, 13.2)],
        ], 1.2)),
        ('=', draw_marker_glyph(11, 9, &[&[(1.6, 2.5), (9.4, 2.2)], &[(1.6, 6.8), (9.4, 6.5)]], 1.15)),
    ];
    for (ch, im) in extra_punct {
        menu_glyphs.push((ch, im));
    }

    // Build cleanly area-filtered `HandSmall` (~11px cap height) preserving exact Isaac 2-tier AA!
    let small_scale = 11.0_f32 / 19.0_f32;
    let small_glyphs: Vec<(char, RgbaImage)> = menu_glyphs
        .iter()
        .map(|(ch, img)| {
            let nw = ((img.width() as f32 * small_scale).round() as u32).max(3);
            let nh = ((img.height() as f32 * small_scale).round() as u32).max(3);
            (*ch, resample_isaac_aa(img, nw, nh))
        })
        .collect();

    let menu = pack_glyph_atlas(&menu_glyphs, 21, 23.0, 8, 1);
    let small = pack_glyph_atlas(&small_glyphs, 13, 14.0, 5, 1);

    Some(BuiltHandFonts { menu, small })
}
