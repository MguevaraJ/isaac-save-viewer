//! Pure-Rust AngelCode Binary BMFont v3 (`.fnt` + `_0.png`) pixel-art text parser & layout engine
//! for The Binding of Isaac: Repentance+ official bitmap fonts (`TeamMeatFont16Bold`,
//! `TeamMeatFont20Bold`, `TeamMeatEx10`, `Upheaval`).
//! Shared identically by the live GPU renderer (`egui`) and the exact CPU verification renderer.

use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, TextureHandle, TextureOptions, Vec2,
};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
pub struct BmGlyph {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub xoffset: i16,
    pub yoffset: i16,
    pub xadvance: i16,
    pub page: u8,
}

/// Positioned glyph quad relative to local text origin (top-left of text box = (0, 0)).
#[derive(Debug, Clone, Copy)]
pub struct PositionedGlyph {
    pub glyph: BmGlyph,
    pub local_x: f32,
    pub local_y: f32,
    pub w: f32,
    pub h: f32,
}

/// Backend-agnostic BMFont metrics & layout data (100% shared between GPU and CPU renderers).
#[derive(Debug, Clone)]
pub struct BmFontData {
    pub line_height: f32,
    #[allow(dead_code)]
    pub page_paths: Vec<PathBuf>,
    pub glyphs: HashMap<u32, BmGlyph>,
    pub kerning: HashMap<(u32, u32), i16>,
}

impl BmFontData {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn parse(fnt_path: &Path) -> Option<Self> {
        let data = fs::read(fnt_path).ok()?;
        let dir = fnt_path.parent()?;
        Self::parse_bytes_with_dir(&data, Some(dir))
    }

    #[allow(dead_code)]
    pub fn parse_bytes(data: &[u8]) -> Option<Self> {
        Self::parse_bytes_with_dir(data, None)
    }

    fn parse_bytes_with_dir(data: &[u8], dir: Option<&std::path::Path>) -> Option<Self> {
        if data.len() < 8 || &data[..3] != b"BMF" || data[3] != 3 {
            return None;
        }

        let mut line_height = 16.0_f32;
        let mut page_names: Vec<String> = Vec::new();
        let mut glyphs: HashMap<u32, BmGlyph> = HashMap::new();
        let mut kerning: HashMap<(u32, u32), i16> = HashMap::new();

        let mut pos = 4usize;
        while pos + 5 <= data.len() {
            let block_type = data[pos];
            let block_size = u32::from_le_bytes(data[pos + 1..pos + 5].try_into().ok()?) as usize;
            let start = pos + 5;
            let end = start.saturating_add(block_size).min(data.len());
            let blk = &data[start..end];

            match block_type {
                2 if blk.len() >= 10 => {
                    line_height = u16::from_le_bytes([blk[0], blk[1]]) as f32;
                }
                3 => {
                    for slice in blk.split(|&b| b == 0) {
                        if !slice.is_empty() {
                            if let Ok(s) = std::str::from_utf8(slice) {
                                page_names.push(s.to_string());
                            }
                        }
                    }
                }
                4 => {
                    let mut i = 0usize;
                    while i + 20 <= blk.len() {
                        let id = u32::from_le_bytes(blk[i..i + 4].try_into().ok()?);
                        let x = u16::from_le_bytes([blk[i + 4], blk[i + 5]]);
                        let y = u16::from_le_bytes([blk[i + 6], blk[i + 7]]);
                        let w = u16::from_le_bytes([blk[i + 8], blk[i + 9]]);
                        let h = u16::from_le_bytes([blk[i + 10], blk[i + 11]]);
                        let xoffset = i16::from_le_bytes([blk[i + 12], blk[i + 13]]);
                        let yoffset = i16::from_le_bytes([blk[i + 14], blk[i + 15]]);
                        let xadvance = i16::from_le_bytes([blk[i + 16], blk[i + 17]]);
                        let page = blk[i + 18];
                        glyphs.insert(
                            id,
                            BmGlyph {
                                x,
                                y,
                                w,
                                h,
                                xoffset,
                                yoffset,
                                xadvance,
                                page,
                            },
                        );
                        i += 20;
                    }
                }
                5 => {
                    let mut i = 0usize;
                    while i + 10 <= blk.len() {
                        let first = u32::from_le_bytes(blk[i..i + 4].try_into().ok()?);
                        let second = u32::from_le_bytes(blk[i + 4..i + 8].try_into().ok()?);
                        let amount = i16::from_le_bytes([blk[i + 8], blk[i + 9]]);
                        kerning.insert((first, second), amount);
                        i += 10;
                    }
                }
                _ => {}
            }
            pos = end;
        }

        if page_names.is_empty() || glyphs.is_empty() {
            return None;
        }

        // Case-insensitive lookup for atlas PNGs (desktop only)
        #[cfg(not(target_arch = "wasm32"))]
        let page_paths: Vec<PathBuf> = if let Some(dir) = dir {
            let mut dir_files: HashMap<String, PathBuf> = HashMap::new();
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    if let Some(nm) = e.file_name().to_str() {
                        dir_files.insert(nm.to_lowercase(), e.path());
                    }
                }
            }
            page_names
                .iter()
                .map(|name| {
                    dir_files
                        .get(&name.to_lowercase())
                        .cloned()
                        .unwrap_or_else(|| dir.join(name))
                })
                .collect()
        } else {
            page_names.iter().map(PathBuf::from).collect()
        };

        #[cfg(target_arch = "wasm32")]
        let page_paths: Vec<PathBuf> = {
            let _ = dir;
            page_names.iter().map(PathBuf::from).collect()
        };

        Some(Self {
            line_height,
            page_paths,
            glyphs,
            kerning,
        })
    }

    pub fn resolve_glyph(&self, ch: char) -> Option<(u32, BmGlyph)> {
        let code = ch as u32;
        if let Some(&g) = self.glyphs.get(&code) {
            return Some((code, g));
        }
        if let Some(up) = ch.to_uppercase().next() {
            let ucode = up as u32;
            if let Some(&g) = self.glyphs.get(&ucode) {
                return Some((ucode, g));
            }
        }
        // Spanish accent fallbacks if a font lacks a specific accented glyph
        let ascii_fallback = match ch {
            'á' | 'Á' => Some('A'),
            'é' | 'É' => Some('E'),
            'í' | 'Í' => Some('I'),
            'ó' | 'Ó' => Some('O'),
            'ú' | 'Ú' | 'ü' | 'Ü' => Some('U'),
            'ñ' | 'Ñ' => Some('N'),
            '·' => Some('.'),
            '—' | '–' => Some('-'),
            '←' => Some('<'),
            '→' => Some('>'),
            _ => None,
        };
        if let Some(fb) = ascii_fallback {
            if let Some(&g) = self.glyphs.get(&(fb as u32)) {
                return Some((fb as u32, g));
            }
        }
        self.glyphs.get(&(b'?' as u32)).map(|&g| (b'?' as u32, g))
    }

    pub fn measure(&self, text: &str, scale: f32) -> Vec2 {
        let mut x = 0.0_f32;
        let mut prev: Option<u32> = None;
        for ch in text.chars() {
            if let Some((cid, g)) = self.resolve_glyph(ch) {
                if let Some(p) = prev {
                    if let Some(&k) = self.kerning.get(&(p, cid)) {
                        x += k as f32 * scale;
                    }
                }
                x += g.xadvance as f32 * scale;
                prev = Some(cid);
            }
        }
        Vec2::new(x, self.line_height * scale)
    }

    pub fn truncate_to_width(&self, text: &str, scale: f32, max_width: f32) -> String {
        if self.measure(text, scale).x <= max_width {
            return text.to_string();
        }
        let ell_w = self.measure("...", scale).x;
        let budget = (max_width - ell_w).max(0.0);
        let mut out = String::new();
        let mut x = 0.0_f32;
        let mut prev: Option<u32> = None;
        for ch in text.chars() {
            let Some((cid, g)) = self.resolve_glyph(ch) else {
                continue;
            };
            let kern = prev
                .and_then(|p| self.kerning.get(&(p, cid)).copied())
                .unwrap_or(0) as f32
                * scale;
            let adv = g.xadvance as f32 * scale;
            if x + kern + adv > budget {
                break;
            }
            x += kern + adv;
            out.push(ch);
            prev = Some(cid);
        }
        out.push_str("...");
        out
    }

    /// Lay out single-line glyphs relative to anchor `(0, 0)` according to `align`.
    /// Returns `(total_size, anchor_offset_top_left, glyphs)`.
    pub fn layout_line(
        &self,
        text: &str,
        scale: f32,
        align: Align2,
    ) -> (Vec2, Vec2, Vec<PositionedGlyph>) {
        let size = self.measure(text, scale);
        let origin = align.pos_in_rect(&Rect::from_min_size(Pos2::ZERO, size));
        let ox = -origin.x;
        let oy = -origin.y;

        let mut out = Vec::with_capacity(text.len());
        let mut cursor_x = ox;
        let mut prev: Option<u32> = None;

        for ch in text.chars() {
            let Some((cid, g)) = self.resolve_glyph(ch) else {
                continue;
            };
            if let Some(p) = prev {
                if let Some(&k) = self.kerning.get(&(p, cid)) {
                    cursor_x += k as f32 * scale;
                }
            }
            if g.w > 0 && g.h > 0 {
                out.push(PositionedGlyph {
                    glyph: g,
                    local_x: cursor_x + g.xoffset as f32 * scale,
                    local_y: oy + g.yoffset as f32 * scale,
                    w: g.w as f32 * scale,
                    h: g.h as f32 * scale,
                });
            }
            cursor_x += g.xadvance as f32 * scale;
            prev = Some(cid);
        }

        (size, Vec2::new(ox, oy), out)
    }

    /// Word-wrap text into lines that fit inside `max_w`.
    pub fn wrap_lines(&self, text: &str, scale: f32, max_w: f32) -> Vec<String> {
        let max_w = max_w.max(12.0);
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let candidate = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{cur} {word}")
                };
                if !cur.is_empty() && self.measure(&candidate, scale).x > max_w {
                    lines.push(cur);
                    cur = word.to_string();
                } else {
                    cur = candidate;
                }
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
        }
        lines
    }
}

/// GPU-resident BMFont (uses `BmFontData` + `egui::TextureHandle` pages).
pub struct BmFont {
    pub data: BmFontData,
    pub pages: Vec<TextureHandle>,
}

#[allow(dead_code)]
impl BmFont {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(ctx: &egui::Context, fnt_path: &Path, tex_prefix: &str) -> Option<Self> {
        let data = BmFontData::parse(fnt_path)?;
        let mut pages = Vec::with_capacity(data.page_paths.len());
        for (idx, p) in data.page_paths.iter().enumerate() {
            let bytes = fs::read(p).ok()?;
            let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
            let sz = [img.width() as usize, img.height() as usize];
            let cimg = crate::game_assets::color_image_from_rgba_straight(sz, img.as_raw());
            pages.push(ctx.load_texture(
                format!("{tex_prefix}_p{idx}"),
                cimg,
                TextureOptions::NEAREST,
            ));
        }
        Some(Self { data, pages })
    }

    pub fn from_bytes(
        ctx: &egui::Context,
        fnt_bytes: &[u8],
        page_pngs: &[&[u8]],
        tex_prefix: &str,
    ) -> Option<Self> {
        let data = BmFontData::parse_bytes(fnt_bytes)?;
        let mut pages = Vec::with_capacity(page_pngs.len());
        for (idx, bytes) in page_pngs.iter().enumerate() {
            let img = image::load_from_memory(bytes).ok()?.to_rgba8();
            let sz = [img.width() as usize, img.height() as usize];
            let cimg = crate::game_assets::color_image_from_rgba_straight(sz, img.as_raw());
            pages.push(ctx.load_texture(
                format!("{tex_prefix}_p{idx}"),
                cimg,
                TextureOptions::NEAREST,
            ));
        }
        if pages.is_empty() {
            return None;
        }
        Some(Self { data, pages })
    }

    pub fn measure(&self, text: &str, scale: f32) -> Vec2 {
        self.data.measure(text, scale)
    }

    pub fn draw(
        &self,
        painter: &egui::Painter,
        anchor_pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
    ) -> Rect {
        let (size, offset, glyphs) = self.data.layout_line(text, scale, align);
        let base_x = anchor_pos.x.round();
        let base_y = anchor_pos.y.round();

        for pg in glyphs {
            if let Some(tex) = self.pages.get(pg.glyph.page as usize) {
                let tsz = tex.size_vec2();
                let uv = Rect::from_min_max(
                    Pos2::new(pg.glyph.x as f32 / tsz.x, pg.glyph.y as f32 / tsz.y),
                    Pos2::new(
                        (pg.glyph.x + pg.glyph.w) as f32 / tsz.x,
                        (pg.glyph.y + pg.glyph.h) as f32 / tsz.y,
                    ),
                );
                let dest = Rect::from_min_size(
                    Pos2::new(base_x + pg.local_x, base_y + pg.local_y),
                    Vec2::new(pg.w, pg.h),
                );
                painter.image(tex.id(), dest, uv, color);
            }
        }
        Rect::from_min_size(Pos2::new(base_x + offset.x, base_y + offset.y), size)
    }

    pub fn draw_truncated(
        &self,
        painter: &egui::Painter,
        anchor_pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        max_width: f32,
        color: Color32,
    ) -> Rect {
        let fitted = self.data.truncate_to_width(text, scale, max_width);
        self.draw(painter, anchor_pos, align, &fitted, scale, color)
    }

    pub fn draw_wrapped(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        text: &str,
        scale: f32,
        color: Color32,
        centered: bool,
    ) {
        let max_w = bounds.width().max(20.0);
        let line_h = self.data.line_height * scale * 0.92;
        let lines = self.data.wrap_lines(text, scale, max_w);
        let mut y = bounds.top();
        for line in lines {
            if y + line_h * 0.6 > bounds.bottom() {
                break;
            }
            if centered {
                self.draw_truncated(
                    painter,
                    Pos2::new(bounds.center().x, y),
                    Align2::CENTER_TOP,
                    &line,
                    scale,
                    max_w,
                    color,
                );
            } else {
                self.draw_truncated(
                    painter,
                    Pos2::new(bounds.left(), y),
                    Align2::LEFT_TOP,
                    &line,
                    scale,
                    max_w,
                    color,
                );
            }
            y += line_h;
        }
    }
}
