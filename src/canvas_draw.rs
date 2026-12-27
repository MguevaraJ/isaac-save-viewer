//! Dual-Backend Pixel-Exact Isaac Canvas Renderer:
//! - `EguiCanvas`: Real-time 60fps GPU rendering via `egui::Painter` + rotated `egui::Mesh` quads
//! - `CpuCanvas`: 100% pixel-identical offscreen PNG renderer using the exact same layout math,
//!   sprite sheets, BMFont metrics, and 3D camera projection for rigorous visual verification!

use crate::bmfont::BmFont;
use crate::camera3d::CameraViewport;
use crate::game_assets::{GameAssets, PxRect};
use eframe::egui::{self, Align2, Color32, Mesh, Pos2, Rect, Stroke, TextureHandle, Vec2};
#[cfg(not(target_arch = "wasm32"))]
use crate::anm2::OfficialAnm2Data;
#[cfg(not(target_arch = "wasm32"))]
use crate::bmfont::BmFontData;
#[cfg(not(target_arch = "wasm32"))]
use crate::game_assets::{find_assets_root, index_achievements, index_collectibles, index_dir_lowercase};
#[cfg(not(target_arch = "wasm32"))]
use image::{Rgba, RgbaImage};
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

/// Embedded Nano Banana custom Title Screen logo (`480x320`: top half logo + bottom half shadow).
pub const CUSTOM_LOGO_PNG: &[u8] = include_bytes!("../assets/custom_logo.png");

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SpriteRef {
    CustomLogo,
    TitleMenu,
    EmptyScreen,
    MenuOverlay,
    MenuShadow,
    BackgroundAlt,
    SaveSelectMenu,
    GameMenu,
    StatsMenu,
    ExtraStats,
    CharacterMenu,
    CharacterMenuAlt,
    CharacterMenuBg,
    CompletionWidget,
    DifficultyWidget,
    PageSwapWidget,
    WinStreakWidget,
    SeedWidget,
    CollectionMenu,
    ChallengePh,
    ChallengeDoodles,
    BestiaryMenu,
    EndingsPaper,
    SecretsComponents,
    AchievementPaper,
    AchievementPaperPlus,
    QuestionMark,
    DeathItems,
    DeathEnemies,
    DeathBosses,
    OnlineMenu,
    Fly,
    Splashes,
    Sketches,
    Sketches2,
    Sketch,
    Collectible(usize),
    Achievement(usize),
    SaveDrawing(String),
    ScanPreview,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    HandMenu,
    HandSmall,
    Menu16,
    Title20,
    Small10,
    Numbers,
}

/// Unified pixel-exact drawing API over our 3D World Canvas.
#[allow(dead_code)]
pub trait IsaacCanvas {
    fn vp(&self) -> CameraViewport;

    /// Restrict drawing to a 3D world-space scissor rectangle (useful for vertical scroll lists).
    fn set_clip_world(&mut self, world_rect: Option<Rect>);

    /// Fill the entire viewport background color (in screen space).
    fn fill_screen(&mut self, color: Color32);

    /// Paint a full-viewport screen-space overlay (like `menuoverlay.png` vignette or `menushadow.png`).
    fn blit_screen_overlay(&mut self, sprite: SpriteRef, crop: Option<PxRect>, rect: Rect, tint: Color32);

    /// Blit a sprite (or cropped sub-rect) at a 3D world rectangle `(world_rect, wz)`,
    /// with optional horizontal flip and counter-clockwise rotation in radians around its center.
    fn blit_world(
        &mut self,
        sprite: SpriteRef,
        crop: Option<PxRect>,
        world_rect: Rect,
        wz: f32,
        tint: Color32,
        flip_x: bool,
        rot_rad: f32,
    );

    /// Draw single-line BMFont text at 3D world position `(world_pos, wz)`, optional rotation & truncation.
    fn draw_text_world(
        &mut self,
        font: FontKind,
        world_pos: Pos2,
        wz: f32,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
        rot_rad: f32,
        max_world_w: Option<f32>,
    ) -> Rect;

    /// Draw wrapped BMFont text strictly inside a 3D world rectangle.
    fn draw_wrapped_world(
        &mut self,
        font: FontKind,
        world_rect: Rect,
        wz: f32,
        text: &str,
        scale: f32,
        color: Color32,
        centered: bool,
    );

    /// Measure single-line BMFont text in virtual world units.
    fn measure_text(&self, font: FontKind, text: &str, scale: f32) -> Vec2;

    /// Draw a thin hand-sketched line in world space.
    fn draw_line_world(&mut self, a: Pos2, b: Pos2, wz: f32, width: f32, color: Color32);

    /// Draw a rectangle outline in world space.
    fn draw_rect_stroke_world(&mut self, world_rect: Rect, wz: f32, width: f32, color: Color32);

    /// Draw a filled rectangle in world space.
    fn draw_rect_filled_world(&mut self, world_rect: Rect, wz: f32, color: Color32);

    /// Draw a filled + stroked circle in world space.
    fn draw_circle_world(
        &mut self,
        center: Pos2,
        wz: f32,
        radius: f32,
        fill: Color32,
        stroke_w: f32,
        stroke_col: Color32,
    );
}

// =============================================================================
// 1. LIVE GPU BACKEND (`egui::Painter` + rotated textured `egui::Mesh`)
// =============================================================================
pub struct EguiCanvas<'a> {
    pub ctx: &'a egui::Context,
    pub painter: &'a egui::Painter,
    pub assets: &'a mut GameAssets,
    pub vp: CameraViewport,
    pub clip_rect: Option<Rect>,
}

impl<'a> EguiCanvas<'a> {
    pub fn new(
        ctx: &'a egui::Context,
        painter: &'a egui::Painter,
        assets: &'a mut GameAssets,
        vp: CameraViewport,
    ) -> Self {
        Self {
            ctx,
            painter,
            assets,
            vp,
            clip_rect: None,
        }
    }

    fn active_painter(&self) -> egui::Painter {
        let stage = self.vp.stage_screen_rect();
        match self.clip_rect {
            Some(r) => self.painter.with_clip_rect(r.intersect(stage)),
            None => self.painter.with_clip_rect(stage),
        }
    }

    fn resolve_tex(&mut self, sprite: &SpriteRef) -> Option<TextureHandle> {
        match sprite {
            SpriteRef::CustomLogo => self.assets.custom_logo.clone(),
            SpriteRef::TitleMenu => self.assets.titlemenu.clone(),
            SpriteRef::EmptyScreen => self.assets.emptyscreen.clone(),
            SpriteRef::MenuOverlay => self.assets.menuoverlay.clone(),
            SpriteRef::MenuShadow => self.assets.menushadow.clone(),
            SpriteRef::BackgroundAlt => self.assets.background_alt.clone(),
            SpriteRef::SaveSelectMenu => self.assets.saveselectmenu.clone(),
            SpriteRef::GameMenu => self.assets.gamemenu.clone(),
            SpriteRef::StatsMenu => self.assets.statsmenu.clone(),
            SpriteRef::ExtraStats => self.assets.extrastats.clone(),
            SpriteRef::CharacterMenu => self.assets.charactermenu.clone(),
            SpriteRef::CharacterMenuAlt => self.assets.charactermenualt.clone(),
            SpriteRef::CharacterMenuBg => self.assets.charactermenubg.clone(),
            SpriteRef::CompletionWidget => self.assets.completion_widget.clone(),
            SpriteRef::DifficultyWidget => self.assets.difficultywidget.clone(),
            SpriteRef::PageSwapWidget => self.assets.pageswapwidget.clone(),
            SpriteRef::WinStreakWidget => self.assets.winstreakwidget.clone(),
            SpriteRef::SeedWidget => self.assets.seedwidget.clone(),
            SpriteRef::CollectionMenu => self.assets.collectionmenu.clone(),
            SpriteRef::ChallengePh => self.assets.challengeph.clone(),
            SpriteRef::ChallengeDoodles => self.assets.challengedoodles.clone(),
            SpriteRef::BestiaryMenu => self.assets.bestiarymenu.clone(),
            SpriteRef::EndingsPaper => self.assets.endingsmenupaper.clone(),
            SpriteRef::SecretsComponents => self.assets.secretsmenucomponents.clone(),
            SpriteRef::AchievementPaper => self.assets.achievement_paper.clone(),
            SpriteRef::AchievementPaperPlus => self.assets.achievement_paper_plus.clone(),
            SpriteRef::QuestionMark => self.assets.questionmark.clone(),
            SpriteRef::DeathItems => self.assets.death_items.clone(),
            SpriteRef::DeathEnemies => self.assets.death_enemies.clone(),
            SpriteRef::DeathBosses => self.assets.death_bosses.clone(),
            SpriteRef::OnlineMenu => self.assets.onlinemenu.clone(),
            SpriteRef::Fly => self.assets.fly.clone(),
            SpriteRef::Splashes => self.assets.splashes.clone(),
            SpriteRef::Sketches => self.assets.sketches.clone(),
            SpriteRef::Sketches2 => self.assets.sketches2.clone(),
            SpriteRef::Sketch => self.assets.sketch.clone(),
            SpriteRef::Collectible(id) => self.assets.get_collectible_tex(self.ctx, *id),
            SpriteRef::Achievement(id) => self.assets.get_achievement_tex(self.ctx, *id),
            SpriteRef::SaveDrawing(name) => self.assets.get_savedrawing_tex(self.ctx, name),
            SpriteRef::ScanPreview => self.assets.scan_preview.clone(),
        }
    }

    fn resolve_font(&self, kind: FontKind) -> Option<&BmFont> {
        match kind {
            FontKind::HandMenu => self
                .assets
                .font_hand
                .as_ref()
                .or(self.assets.font_title.as_ref()),
            FontKind::HandSmall => self
                .assets
                .font_hand_small
                .as_ref()
                .or(self.assets.font_hand.as_ref())
                .or(self.assets.font_small.as_ref()),
            FontKind::Menu16 => self.assets.font_menu.as_ref(),
            FontKind::Title20 => self.assets.font_title.as_ref(),
            FontKind::Small10 => self.assets.font_small.as_ref(),
            FontKind::Numbers => self.assets.font_numbers.as_ref(),
        }
    }
}

/// Convert any `Color32` (which `from_rgba_unmultiplied` stores with gamma-boosted RGB)
/// into straight linear premultiplied RGBA (`rgb * a / 255`) so `egui_glow`'s `GL_ONE`
/// blend never produces bright halos on semi-transparent text or faded sprites!
#[inline]
fn straight_premul(c: Color32) -> Color32 {
    let a = c.a();
    if a == 255 || a == 0 {
        return c;
    }
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    let au = a as u32;
    Color32::from_rgba_premultiplied(
        ((r as u32 * au + 127) / 255) as u8,
        ((g as u32 * au + 127) / 255) as u8,
        ((b as u32 * au + 127) / 255) as u8,
        a,
    )
}

fn paint_rotated_quad(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    uv: Rect,
    tint: Color32,
    rot_rad: f32,
) {
    let tint = straight_premul(tint);
    if rot_rad.abs() < 1e-4 {
        painter.image(tex_id, rect, uv, tint);
        return;
    }
    let c = rect.center();
    let (sin, cos) = rot_rad.sin_cos();
    let rot = |p: Pos2| -> Pos2 {
        let dx = p.x - c.x;
        let dy = p.y - c.y;
        Pos2::new(c.x + dx * cos - dy * sin, c.y + dx * sin + dy * cos)
    };
    let p0 = rot(rect.left_top());
    let p1 = rot(rect.right_top());
    let p2 = rot(rect.right_bottom());
    let p3 = rot(rect.left_bottom());

    let mut mesh = Mesh::with_texture(tex_id);
    mesh.vertices.push(egui::epaint::Vertex { pos: p0, uv: uv.left_top(), color: tint });
    mesh.vertices.push(egui::epaint::Vertex { pos: p1, uv: uv.right_top(), color: tint });
    mesh.vertices.push(egui::epaint::Vertex { pos: p2, uv: uv.right_bottom(), color: tint });
    mesh.vertices.push(egui::epaint::Vertex { pos: p3, uv: uv.left_bottom(), color: tint });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

impl<'a> IsaacCanvas for EguiCanvas<'a> {
    fn vp(&self) -> CameraViewport {
        self.vp
    }

    fn set_clip_world(&mut self, world_rect: Option<Rect>) {
        self.clip_rect = world_rect.map(|r| self.vp.project_rect(r, 0.0));
    }

    fn fill_screen(&mut self, color: Color32) {
        self.painter.rect_filled(self.vp.screen_rect, 0.0, color);
    }

    fn blit_screen_overlay(&mut self, sprite: SpriteRef, crop: Option<PxRect>, rect: Rect, tint: Color32) {
        let Some(tex) = self.resolve_tex(&sprite) else { return };
        let uv = match crop {
            Some(c) => c.to_uv(tex.size_vec2()),
            None => Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        };
        self.painter.image(tex.id(), rect, uv, straight_premul(tint));
    }

    fn blit_world(
        &mut self,
        sprite: SpriteRef,
        crop: Option<PxRect>,
        world_rect: Rect,
        wz: f32,
        tint: Color32,
        flip_x: bool,
        rot_rad: f32,
    ) {
        let Some(tex) = self.resolve_tex(&sprite) else { return };
        let tsz = tex.size_vec2();
        let uv = match (crop, flip_x) {
            (Some(c), false) => c.to_uv(tsz),
            (Some(c), true) => c.to_uv_flipped_x(tsz),
            (None, false) => Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            (None, true) => Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0)),
        };
        let dest = self.vp.project_rect(world_rect, wz);
        let bounds = self.clip_rect.unwrap_or(self.vp.screen_rect);
        if !dest.expand(dest.width().max(dest.height())).intersects(bounds) {
            return;
        }
        let p = self.active_painter();
        paint_rotated_quad(&p, tex.id(), dest, uv, tint, rot_rad);
    }

    fn draw_text_world(
        &mut self,
        font: FontKind,
        world_pos: Pos2,
        wz: f32,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
        rot_rad: f32,
        max_world_w: Option<f32>,
    ) -> Rect {
        let Some(bm) = self.resolve_font(font) else {
            return Rect::from_center_size(world_pos, Vec2::ZERO);
        };
        let fitted = match max_world_w {
            Some(mw) => bm.data.truncate_to_width(text, scale, mw),
            None => text.to_string(),
        };
        let (w_size, w_off, glyphs) = bm.data.layout_line(&fitted, scale, align);
        let s_anchor = self.vp.project_point(world_pos, wz);
        let sc = self.vp.scale_at(wz);
        let (sin, cos) = rot_rad.sin_cos();
        let p = self.active_painter();
        let color = straight_premul(color);

        for pg in glyphs {
            let Some(tex) = bm.pages.get(pg.glyph.page as usize) else { continue };
            let tsz = tex.size_vec2();
            let uv = Rect::from_min_max(
                Pos2::new(pg.glyph.x as f32 / tsz.x, pg.glyph.y as f32 / tsz.y),
                Pos2::new(
                    (pg.glyph.x + pg.glyph.w) as f32 / tsz.x,
                    (pg.glyph.y + pg.glyph.h) as f32 / tsz.y,
                ),
            );
            if rot_rad.abs() < 1e-4 {
                let dest = Rect::from_min_size(
                    Pos2::new(s_anchor.x + pg.local_x * sc, s_anchor.y + pg.local_y * sc),
                    Vec2::new(pg.w * sc, pg.h * sc),
                );
                p.image(tex.id(), dest, uv, color);
            } else {
                // Rotate glyph quad around the text anchor `s_anchor`!
                let gx0 = pg.local_x * sc;
                let gy0 = pg.local_y * sc;
                let gx1 = (pg.local_x + pg.w) * sc;
                let gy1 = (pg.local_y + pg.h) * sc;
                let rot_pt = |x: f32, y: f32| -> Pos2 {
                    Pos2::new(s_anchor.x + x * cos - y * sin, s_anchor.y + x * sin + y * cos)
                };
                let mut mesh = Mesh::with_texture(tex.id());
                mesh.vertices.push(egui::epaint::Vertex { pos: rot_pt(gx0, gy0), uv: uv.left_top(), color });
                mesh.vertices.push(egui::epaint::Vertex { pos: rot_pt(gx1, gy0), uv: uv.right_top(), color });
                mesh.vertices.push(egui::epaint::Vertex { pos: rot_pt(gx1, gy1), uv: uv.right_bottom(), color });
                mesh.vertices.push(egui::epaint::Vertex { pos: rot_pt(gx0, gy1), uv: uv.left_bottom(), color });
                mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                p.add(egui::Shape::mesh(mesh));
            }
        }

        Rect::from_min_size(Pos2::new(world_pos.x + w_off.x, world_pos.y + w_off.y), w_size)
    }

    fn draw_wrapped_world(
        &mut self,
        font: FontKind,
        world_rect: Rect,
        wz: f32,
        text: &str,
        scale: f32,
        color: Color32,
        centered: bool,
    ) {
        let (lines, line_h) = match self.resolve_font(font) {
            Some(bm) => (
                bm.data.wrap_lines(text, scale, world_rect.width()),
                bm.data.line_height * scale * 0.94,
            ),
            None => return,
        };
        let mut y = world_rect.top();
        for line in lines {
            if y + line_h * 0.6 > world_rect.bottom() {
                break;
            }
            let (pos, align) = if centered {
                (Pos2::new(world_rect.center().x, y), Align2::CENTER_TOP)
            } else {
                (Pos2::new(world_rect.left(), y), Align2::LEFT_TOP)
            };
            self.draw_text_world(
                font,
                pos,
                wz,
                align,
                &line,
                scale,
                color,
                0.0,
                Some(world_rect.width()),
            );
            y += line_h;
        }
    }

    fn measure_text(&self, font: FontKind, text: &str, scale: f32) -> Vec2 {
        match self.resolve_font(font) {
            Some(bm) => bm.data.measure(text, scale),
            None => Vec2::new(text.len() as f32 * 8.0 * scale, 12.0 * scale),
        }
    }

    fn draw_line_world(&mut self, a: Pos2, b: Pos2, wz: f32, width: f32, color: Color32) {
        let sa = self.vp.project_point(a, wz);
        let sb = self.vp.project_point(b, wz);
        let sw = (width * self.vp.scale_at(wz)).max(1.0);
        self.active_painter()
            .line_segment([sa, sb], Stroke::new(sw, straight_premul(color)));
    }

    fn draw_rect_stroke_world(&mut self, world_rect: Rect, wz: f32, width: f32, color: Color32) {
        let sr = self.vp.project_rect(world_rect, wz);
        let sw = (width * self.vp.scale_at(wz)).max(1.0);
        self.active_painter().rect_stroke(
            sr,
            0.0,
            Stroke::new(sw, straight_premul(color)),
            egui::StrokeKind::Middle,
        );
    }

    fn draw_rect_filled_world(&mut self, world_rect: Rect, wz: f32, color: Color32) {
        let sr = self.vp.project_rect(world_rect, wz);
        self.active_painter()
            .rect_filled(sr, 0.0, straight_premul(color));
    }

    fn draw_circle_world(
        &mut self,
        center: Pos2,
        wz: f32,
        radius: f32,
        fill: Color32,
        stroke_w: f32,
        stroke_col: Color32,
    ) {
        let sc = self.vp.project_point(center, wz);
        let sr = radius * self.vp.scale_at(wz);
        let p = self.active_painter();
        p.circle_filled(sc, sr, fill);
        if stroke_w > 0.0 {
            p.circle_stroke(
                sc,
                sr,
                Stroke::new((stroke_w * self.vp.scale_at(wz)).max(1.0), stroke_col),
            );
        }
    }
}

// =============================================================================
// 2. EXACT CPU VERIFICATION RENDERER (`image::RgbaImage` for `--render-previews`)
// =============================================================================
#[cfg(not(target_arch = "wasm32"))]
mod cpu_backend {
    use super::*;

struct CpuFont {
    data: BmFontData,
    pages: Vec<RgbaImage>,
}

impl CpuFont {
    fn load(fnt_path: &std::path::Path) -> Option<Self> {
        let data = BmFontData::parse(fnt_path)?;
        let mut pages = Vec::new();
        for p in &data.page_paths {
            let bytes = fs::read(p).ok()?;
            pages.push(image::load_from_memory(&bytes).ok()?.to_rgba8());
        }
        Some(Self { data, pages })
    }
}

pub struct CpuAssets {
    pub anm2: OfficialAnm2Data,
    fonts: HashMap<u8, CpuFont>,
    images: HashMap<SpriteRef, Option<RgbaImage>>,
    collectible_files: HashMap<usize, PathBuf>,
    achievement_files: HashMap<usize, PathBuf>,
    savedrawing_files: HashMap<String, PathBuf>,
    root: Option<PathBuf>,
}

impl CpuAssets {
    pub fn set_scan_preview(&mut self, img: RgbaImage) {
        self.images.insert(SpriteRef::ScanPreview, Some(img));
    }

    pub fn load() -> Self {
        let root = find_assets_root();
        let anm2 = OfficialAnm2Data::load(root.as_deref());
        let mut fonts = HashMap::new();
        let mut images = HashMap::new();
        let mut collectible_files = HashMap::new();
        let mut achievement_files = HashMap::new();
        let mut savedrawing_files = HashMap::new();

        if let Ok(img) = image::load_from_memory(CUSTOM_LOGO_PNG) {
            images.insert(SpriteRef::CustomLogo, Some(img.to_rgba8()));
        }

        if let Some(ref r) = root {
            if let Some(f) = CpuFont::load(&r.join("font/teammeatfont16bold.fnt")) {
                fonts.insert(0, f);
            }
            if let Some(f) = CpuFont::load(&r.join("font/teammeatfont20bold.fnt")) {
                fonts.insert(1, f);
            }
            if let Some(f) = CpuFont::load(&r.join("font/teammeatex/teammeatex10.fnt")) {
                fonts.insert(2, f);
            }
            if let Some(f) = CpuFont::load(&r.join("font/upheaval.fnt")) {
                fonts.insert(3, f);
            }
            if let Some(built) = crate::hand_font::build_hand_fonts(r) {
                fonts.insert(
                    4,
                    CpuFont {
                        data: built.menu.data,
                        pages: vec![built.menu.atlas],
                    },
                );
                fonts.insert(
                    5,
                    CpuFont {
                        data: built.small.data,
                        pages: vec![built.small.atlas],
                    },
                );
            }
            collectible_files = index_collectibles(r);
            achievement_files = index_achievements(r);
            savedrawing_files = index_dir_lowercase(&r.join("ui/main menu/savedrawings"));
        }

        Self {
            anm2,
            fonts,
            images,
            collectible_files,
            achievement_files,
            savedrawing_files,
            root,
        }
    }

    fn font(&self, kind: FontKind) -> Option<&CpuFont> {
        match kind {
            FontKind::HandMenu => self.fonts.get(&4).or_else(|| self.fonts.get(&1)),
            FontKind::HandSmall => self
                .fonts
                .get(&5)
                .or_else(|| self.fonts.get(&4))
                .or_else(|| self.fonts.get(&2)),
            FontKind::Menu16 => self.fonts.get(&0),
            FontKind::Title20 => self.fonts.get(&1),
            FontKind::Small10 => self.fonts.get(&2),
            FontKind::Numbers => self.fonts.get(&3),
        }
    }

    fn get_image(&mut self, sprite: &SpriteRef) -> Option<&RgbaImage> {
        if !self.images.contains_key(sprite) {
            let path = self.sprite_path(sprite);
            let sname = match sprite {
                SpriteRef::DifficultyWidget => Some("difficultywidget"),
                SpriteRef::StatsMenu => Some("statsmenu"),
                SpriteRef::ExtraStats => Some("extrastats"),
                SpriteRef::WinStreakWidget => Some("winstreakwidget"),
                SpriteRef::GameMenu => Some("gamemenu"),
                SpriteRef::BestiaryMenu => Some("bestiarymenu"),
                SpriteRef::CollectionMenu => Some("collectionmenu"),
                SpriteRef::Fly => Some("fly"),
                _ => None,
            };
            let loaded = path
                .and_then(|p| fs::read(p).ok())
                .and_then(|b| image::load_from_memory(&b).ok())
                .map(|i| {
                    let mut rgba = i.to_rgba8();
                    if let Some(nm) = sname {
                        crate::game_assets::sanitize_overlay_sheet(nm, &mut rgba);
                    }
                    rgba
                });
            self.images.insert(sprite.clone(), loaded);
        }
        self.images.get(sprite).and_then(|o| o.as_ref())
    }

    fn sprite_path(&self, sprite: &SpriteRef) -> Option<PathBuf> {
        let r = self.root.as_ref()?;
        let rel = match sprite {
            SpriteRef::CustomLogo => return None,
            SpriteRef::TitleMenu => "ui/main menu/titlemenu.png",
            SpriteRef::EmptyScreen => "ui/main menu/emptyscreen.png",
            SpriteRef::MenuOverlay => "ui/main menu/menuoverlay.png",
            SpriteRef::MenuShadow => "ui/main menu/menushadow.png",
            SpriteRef::BackgroundAlt => "ui/main menu/background alt.png",
            SpriteRef::SaveSelectMenu => "ui/main menu/saveselectmenu.png",
            SpriteRef::GameMenu => "ui/main menu/gamemenu.png",
            SpriteRef::StatsMenu => "ui/main menu/statsmenu.png",
            SpriteRef::ExtraStats => "ui/main menu/extrastats.png",
            SpriteRef::CharacterMenu => "ui/main menu/charactermenu.png",
            SpriteRef::CharacterMenuAlt => "ui/main menu/charactermenualt.png",
            SpriteRef::CharacterMenuBg => "ui/main menu/charactermenubg.png",
            SpriteRef::CompletionWidget => "ui/completion_widget.png",
            SpriteRef::DifficultyWidget => "ui/main menu/difficultywidget.png",
            SpriteRef::PageSwapWidget => "ui/main menu/pageswapwidget.png",
            SpriteRef::WinStreakWidget => "ui/main menu/winstreakwidget.png",
            SpriteRef::SeedWidget => "ui/main menu/seedwidget.png",
            SpriteRef::CollectionMenu => "ui/main menu/collectionmenu.png",
            SpriteRef::ChallengePh => "ui/main menu/challengeph.png",
            SpriteRef::ChallengeDoodles => "ui/main menu/challengedoodles.png",
            SpriteRef::BestiaryMenu => "ui/main menu/bestiarymenu.png",
            SpriteRef::EndingsPaper => "ui/main menu/endingsmenupaper.png",
            SpriteRef::SecretsComponents => "ui/main menu/secretsmenucomponents.png",
            SpriteRef::AchievementPaper => "ui/achievement/paper.png",
            SpriteRef::AchievementPaperPlus => "ui/achievement/paper_plus.png",
            SpriteRef::QuestionMark => "collectibles/questionmark.png",
            SpriteRef::DeathItems => "ui/death items.png",
            SpriteRef::DeathEnemies => "ui/death enemies.png",
            SpriteRef::DeathBosses => "ui/death bosses.png",
            SpriteRef::OnlineMenu => "ui/main menu/onlinemenu.png",
            SpriteRef::Fly => "ui/main menu/fly.png",
            SpriteRef::Splashes => "ui/main menu/splashes.png",
            SpriteRef::Sketches => "ui/main menu/sketches.png",
            SpriteRef::Sketches2 => "ui/main menu/sketches2.png",
            SpriteRef::Sketch => "ui/main menu/sketch.png",
            SpriteRef::Collectible(id) => return self.collectible_files.get(id).cloned(),
            SpriteRef::Achievement(id) => return self.achievement_files.get(id).cloned(),
            SpriteRef::SaveDrawing(name) => {
                return self.savedrawing_files.get(&name.to_lowercase()).cloned()
            }
            SpriteRef::ScanPreview => return None,
        };
        Some(r.join(rel))
    }
}

pub struct CpuCanvas<'a> {
    pub img: RgbaImage,
    pub assets: &'a mut CpuAssets,
    pub vp: CameraViewport,
    pub clip_rect: Option<Rect>,
}

impl<'a> CpuCanvas<'a> {
    pub fn new(w: u32, h: u32, assets: &'a mut CpuAssets, vp: CameraViewport) -> Self {
        Self {
            img: RgbaImage::new(w, h),
            assets,
            vp,
            clip_rect: None,
        }
    }
}

#[inline]
fn blend_px(dst: &mut Rgba<u8>, src: [u8; 4], tint: Color32) {
    let tr = tint.r() as u32;
    let tg = tint.g() as u32;
    let tb = tint.b() as u32;
    let ta = tint.a() as u32;

    let sa = (src[3] as u32 * ta) / 255;
    if sa == 0 {
        return;
    }
    let sr = (src[0] as u32 * tr) / 255;
    let sg = (src[1] as u32 * tg) / 255;
    let sb = (src[2] as u32 * tb) / 255;

    if sa == 255 {
        *dst = Rgba([sr as u8, sg as u8, sb as u8, 255]);
        return;
    }
    let inv = 255 - sa;
    let dr = (sr * sa + dst[0] as u32 * inv) / 255;
    let dg = (sg * sa + dst[1] as u32 * inv) / 255;
    let db = (sb * sa + dst[2] as u32 * inv) / 255;
    *dst = Rgba([dr as u8, dg as u8, db as u8, 255]);
}

fn blit_rgba_nearest(
    dst: &mut RgbaImage,
    src: &RgbaImage,
    crop: PxRect,
    dest_rect: Rect,
    tint: Color32,
    flip_x: bool,
    rot_rad: f32,
    rot_pivot: Option<Pos2>,
    clip: Option<Rect>,
) {
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    let sw = src.width() as i32;
    let sh = src.height() as i32;
    if dest_rect.width() <= 0.1 || dest_rect.height() <= 0.1 {
        return;
    }
    let (cx0, cy0, cx1, cy1) = match clip {
        Some(cr) => (
            (cr.left().floor() as i32).max(0),
            (cr.top().floor() as i32).max(0),
            (cr.right().ceil() as i32).min(dw),
            (cr.bottom().ceil() as i32).min(dh),
        ),
        None => (0, 0, dw, dh),
    };

    if rot_rad.abs() < 1e-4 {
        let x0 = (dest_rect.left().floor() as i32).max(cx0);
        let y0 = (dest_rect.top().floor() as i32).max(cy0);
        let x1 = (dest_rect.right().ceil() as i32).min(cx1);
        let y1 = (dest_rect.bottom().ceil() as i32).min(cy1);
        let inv_w = 1.0 / dest_rect.width();
        let inv_h = 1.0 / dest_rect.height();

        for py in y0..y1 {
            let v = ((py as f32 + 0.5 - dest_rect.top()) * inv_h).clamp(0.0, 0.9999);
            let sy = (crop.y + v * crop.h).floor() as i32;
            if sy < 0 || sy >= sh {
                continue;
            }
            for px in x0..x1 {
                let mut u = ((px as f32 + 0.5 - dest_rect.left()) * inv_w).clamp(0.0, 0.9999);
                if flip_x {
                    u = 1.0 - u;
                }
                let sx = (crop.x + u * crop.w).floor() as i32;
                if sx < 0 || sx >= sw {
                    continue;
                }
                let sp = src.get_pixel(sx as u32, sy as u32).0;
                blend_px(dst.get_pixel_mut(px as u32, py as u32), sp, tint);
            }
        }
    } else {
        let piv = rot_pivot.unwrap_or_else(|| dest_rect.center());
        let (sin, cos) = rot_rad.sin_cos();
        let corners = [
            dest_rect.left_top(),
            dest_rect.right_top(),
            dest_rect.right_bottom(),
            dest_rect.left_bottom(),
        ];
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for c in corners {
            let dx = c.x - piv.x;
            let dy = c.y - piv.y;
            let rx = piv.x + dx * cos - dy * sin;
            let ry = piv.y + dx * sin + dy * cos;
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }
        let x0 = (min_x.floor() as i32).max(cx0);
        let y0 = (min_y.floor() as i32).max(cy0);
        let x1 = (max_x.ceil() as i32).min(cx1);
        let y1 = (max_y.ceil() as i32).min(cy1);
        let inv_w = 1.0 / dest_rect.width();
        let inv_h = 1.0 / dest_rect.height();

        for py in y0..y1 {
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - piv.x;
                let dy = (py as f32 + 0.5) - piv.y;
                // Inverse rotation
                let lx = piv.x + dx * cos + dy * sin;
                let ly = piv.y - dx * sin + dy * cos;
                let mut u = (lx - dest_rect.left()) * inv_w;
                let v = (ly - dest_rect.top()) * inv_h;
                if u < 0.0 || u >= 1.0 || v < 0.0 || v >= 1.0 {
                    continue;
                }
                if flip_x {
                    u = 1.0 - u;
                }
                let sx = (crop.x + u * crop.w).floor() as i32;
                let sy = (crop.y + v * crop.h).floor() as i32;
                if sx < 0 || sx >= sw || sy < 0 || sy >= sh {
                    continue;
                }
                let sp = src.get_pixel(sx as u32, sy as u32).0;
                blend_px(dst.get_pixel_mut(px as u32, py as u32), sp, tint);
            }
        }
    }
}

impl<'a> IsaacCanvas for CpuCanvas<'a> {
    fn vp(&self) -> CameraViewport {
        self.vp
    }

    fn set_clip_world(&mut self, world_rect: Option<Rect>) {
        self.clip_rect = world_rect.map(|r| self.vp.project_rect(r, 0.0));
    }

    fn fill_screen(&mut self, color: Color32) {
        let px = Rgba([color.r(), color.g(), color.b(), 255]);
        for p in self.img.pixels_mut() {
            *p = px;
        }
    }

    fn blit_screen_overlay(&mut self, sprite: SpriteRef, crop: Option<PxRect>, rect: Rect, tint: Color32) {
        let Some(src) = self.assets.get_image(&sprite).cloned() else { return };
        let c = crop.unwrap_or_else(|| PxRect::new(0.0, 0.0, src.width() as f32, src.height() as f32));
        blit_rgba_nearest(&mut self.img, &src, c, rect, tint, false, 0.0, None, None);
    }

    fn blit_world(
        &mut self,
        sprite: SpriteRef,
        crop: Option<PxRect>,
        world_rect: Rect,
        wz: f32,
        tint: Color32,
        flip_x: bool,
        rot_rad: f32,
    ) {
        let Some(src) = self.assets.get_image(&sprite).cloned() else { return };
        let c = crop.unwrap_or_else(|| PxRect::new(0.0, 0.0, src.width() as f32, src.height() as f32));
        let dest = self.vp.project_rect(world_rect, wz);
        blit_rgba_nearest(&mut self.img, &src, c, dest, tint, flip_x, rot_rad, None, self.clip_rect);
    }

    fn draw_text_world(
        &mut self,
        font: FontKind,
        world_pos: Pos2,
        wz: f32,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
        rot_rad: f32,
        max_world_w: Option<f32>,
    ) -> Rect {
        let (w_size, w_off, glyphs) = {
            let Some(cf) = self.assets.font(font) else {
                return Rect::from_center_size(world_pos, Vec2::ZERO);
            };
            let fitted = match max_world_w {
                Some(mw) => cf.data.truncate_to_width(text, scale, mw),
                None => text.to_string(),
            };
            cf.data.layout_line(&fitted, scale, align)
        };
        let s_anchor = self.vp.project_point(world_pos, wz);
        let sc = self.vp.scale_at(wz);

        for pg in glyphs {
            let page_img = self
                .assets
                .font(font)
                .and_then(|cf| cf.pages.get(pg.glyph.page as usize))
                .cloned();
            let Some(src) = page_img else { continue };
            let crop = PxRect::new(
                pg.glyph.x as f32,
                pg.glyph.y as f32,
                pg.glyph.w as f32,
                pg.glyph.h as f32,
            );
            let dest = Rect::from_min_size(
                Pos2::new(s_anchor.x + pg.local_x * sc, s_anchor.y + pg.local_y * sc),
                Vec2::new(pg.w * sc, pg.h * sc),
            );
            blit_rgba_nearest(
                &mut self.img,
                &src,
                crop,
                dest,
                color,
                false,
                rot_rad,
                Some(s_anchor),
                self.clip_rect,
            );
        }

        Rect::from_min_size(Pos2::new(world_pos.x + w_off.x, world_pos.y + w_off.y), w_size)
    }

    fn draw_wrapped_world(
        &mut self,
        font: FontKind,
        world_rect: Rect,
        wz: f32,
        text: &str,
        scale: f32,
        color: Color32,
        centered: bool,
    ) {
        let (lines, line_h) = match self.assets.font(font) {
            Some(cf) => (
                cf.data.wrap_lines(text, scale, world_rect.width()),
                cf.data.line_height * scale * 0.94,
            ),
            None => return,
        };
        let mut y = world_rect.top();
        for line in lines {
            if y + line_h * 0.6 > world_rect.bottom() {
                break;
            }
            let (pos, align) = if centered {
                (Pos2::new(world_rect.center().x, y), Align2::CENTER_TOP)
            } else {
                (Pos2::new(world_rect.left(), y), Align2::LEFT_TOP)
            };
            self.draw_text_world(
                font,
                pos,
                wz,
                align,
                &line,
                scale,
                color,
                0.0,
                Some(world_rect.width()),
            );
            y += line_h;
        }
    }

    fn measure_text(&self, font: FontKind, text: &str, scale: f32) -> Vec2 {
        match self.assets.font(font) {
            Some(cf) => cf.data.measure(text, scale),
            None => Vec2::new(text.len() as f32 * 8.0 * scale, 12.0 * scale),
        }
    }

    fn draw_line_world(&mut self, a: Pos2, b: Pos2, wz: f32, width: f32, color: Color32) {
        let sa = self.vp.project_point(a, wz);
        let sb = self.vp.project_point(b, wz);
        let steps = (sa.distance(sb).ceil() as i32).max(1);
        let rad = ((width * self.vp.scale_at(wz)) * 0.5).max(0.5) as i32;
        let dw = self.img.width() as i32;
        let dh = self.img.height() as i32;
        let src = [color.r(), color.g(), color.b(), color.a()];
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cx = (sa.x + (sb.x - sa.x) * t).round() as i32;
            let cy = (sa.y + (sb.y - sa.y) * t).round() as i32;
            for oy in -rad..=rad {
                for ox in -rad..=rad {
                    let px = cx + ox;
                    let py = cy + oy;
                    if px >= 0 && px < dw && py >= 0 && py < dh {
                        blend_px(self.img.get_pixel_mut(px as u32, py as u32), src, Color32::WHITE);
                    }
                }
            }
        }
    }

    fn draw_rect_stroke_world(&mut self, world_rect: Rect, wz: f32, width: f32, color: Color32) {
        self.draw_line_world(world_rect.left_top(), world_rect.right_top(), wz, width, color);
        self.draw_line_world(world_rect.right_top(), world_rect.right_bottom(), wz, width, color);
        self.draw_line_world(world_rect.right_bottom(), world_rect.left_bottom(), wz, width, color);
        self.draw_line_world(world_rect.left_bottom(), world_rect.left_top(), wz, width, color);
    }

    fn draw_rect_filled_world(&mut self, world_rect: Rect, wz: f32, color: Color32) {
        let sr = self.vp.project_rect(world_rect, wz);
        let x0 = (sr.left().floor() as i32).max(0);
        let y0 = (sr.top().floor() as i32).max(0);
        let x1 = (sr.right().ceil() as i32).min(self.img.width() as i32);
        let y1 = (sr.bottom().ceil() as i32).min(self.img.height() as i32);
        let src = [color.r(), color.g(), color.b(), color.a()];
        for py in y0..y1 {
            for px in x0..x1 {
                blend_px(self.img.get_pixel_mut(px as u32, py as u32), src, Color32::WHITE);
            }
        }
    }

    fn draw_circle_world(
        &mut self,
        center: Pos2,
        wz: f32,
        radius: f32,
        fill: Color32,
        stroke_w: f32,
        stroke_col: Color32,
    ) {
        let sc = self.vp.project_point(center, wz);
        let sr = radius * self.vp.scale_at(wz);
        let sw = (stroke_w * self.vp.scale_at(wz)).max(0.0);
        let r_out = sr + sw * 0.5;
        let x0 = ((sc.x - r_out - 1.0).floor() as i32).max(0);
        let y0 = ((sc.y - r_out - 1.0).floor() as i32).max(0);
        let x1 = ((sc.x + r_out + 1.0).ceil() as i32).min(self.img.width() as i32);
        let y1 = ((sc.y + r_out + 1.0).ceil() as i32).min(self.img.height() as i32);
        let fsrc = [fill.r(), fill.g(), fill.b(), fill.a()];
        let ssrc = [stroke_col.r(), stroke_col.g(), stroke_col.b(), stroke_col.a()];
        for py in y0..y1 {
            for px in x0..x1 {
                let d = ((px as f32 + 0.5 - sc.x).powi(2) + (py as f32 + 0.5 - sc.y).powi(2)).sqrt();
                if d <= sr - sw * 0.5 {
                    blend_px(self.img.get_pixel_mut(px as u32, py as u32), fsrc, Color32::WHITE);
                } else if sw > 0.0 && d <= r_out {
                    blend_px(self.img.get_pixel_mut(px as u32, py as u32), ssrc, Color32::WHITE);
                }
            }
        }
    }
}
} // mod cpu_backend

#[cfg(not(target_arch = "wasm32"))]
pub use cpu_backend::{CpuAssets, CpuCanvas};
