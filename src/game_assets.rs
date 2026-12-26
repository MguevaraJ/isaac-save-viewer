//! Real official The Binding of Isaac: Repentance+ asset loader, BMFont typography,
//! and strict aspect-ratio-preserving sprite renderer.
//! Reads assets directly from the user's own locally cached/installed game resources
//! with NEAREST pixel-art filtering so every sprite & font glyph stays razor-sharp.

use crate::anm2::OfficialAnm2Data;
use crate::bmfont::BmFont;
use crate::isaac_theme::{display_font, BLOOD_RED, INK, INK_SOFT, PAPER_CARD, TAINTED_RED};
use crate::parser::{CharacterMarks, Edition, MarkDef, MarkKind};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Pos2, Rect, TextureHandle, TextureOptions, Vec2,
};
#[cfg(not(target_arch = "wasm32"))]
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebAssetManifest {
    pub collectibles: HashMap<usize, String>,
    pub achievements: HashMap<usize, String>,
    pub savedrawings: HashMap<String, String>,
}

/// Core asset list shared between desktop `--export-web-bundle` and WASM `GameAssets::load`.
pub const WEB_CORE_SHEETS: &[(&str, &str, bool)] = &[
    ("titlemenu", "ui/main menu/titlemenu.png", true),
    ("emptyscreen", "ui/main menu/emptyscreen.png", true),
    ("menuoverlay", "ui/main menu/menuoverlay.png", false),
    ("menushadow", "ui/main menu/menushadow.png", false),
    ("background_alt", "ui/main menu/background alt.png", true),
    ("logo", "ui/main menu/logo.png", true),
    ("gamemenu", "ui/main menu/gamemenu.png", true),
    ("extrastats", "ui/main menu/extrastats.png", true),
    ("splashes", "ui/main menu/splashes.png", true),
    ("sketches", "ui/main menu/sketches.png", true),
    ("sketches2", "ui/main menu/sketches2.png", true),
    ("sketch", "ui/main menu/sketch.png", true),
    ("completion_widget", "ui/completion_widget.png", true),
    ("difficultywidget", "ui/main menu/difficultywidget.png", true),
    ("charactermenu", "ui/main menu/charactermenu.png", true),
    ("charactermenualt", "ui/main menu/charactermenualt.png", true),
    ("charactermenubg", "ui/main menu/charactermenubg.png", true),
    ("pageswapwidget", "ui/main menu/pageswapwidget.png", true),
    ("statsmenu", "ui/main menu/statsmenu.png", true),
    ("winstreakwidget", "ui/main menu/winstreakwidget.png", true),
    ("seedwidget", "ui/main menu/seedwidget.png", true),
    ("fly", "ui/main menu/fly.png", true),
    ("collectionmenu", "ui/main menu/collectionmenu.png", true),
    ("bestiarymenu", "ui/main menu/bestiarymenu.png", true),
    ("endingsmenupaper", "ui/main menu/endingsmenupaper.png", true),
    ("challengeph", "ui/main menu/challengeph.png", true),
    ("challengedoodles", "ui/main menu/challengedoodles.png", true),
    ("saveselectmenu", "ui/main menu/saveselectmenu.png", true),
    ("secretsmenucomponents", "ui/main menu/secretsmenucomponents.png", true),
    ("achievement_paper", "ui/achievement/paper.png", true),
    ("achievement_paper_plus", "ui/achievement/paper_plus.png", true),
    ("questionmark", "collectibles/questionmark.png", true),
    ("death_items", "ui/death items.png", true),
    ("death_enemies", "ui/death enemies.png", true),
    ("death_bosses", "ui/death bosses.png", true),
    ("onlinemenu", "ui/main menu/onlinemenu.png", true),
];

/// Extra transparent menu PNGs used solely by `hand_font::build_hand_fonts_from_sheets`.
pub const WEB_HAND_EXTRA_SHEETS: &[(&str, &str)] = &[
    ("endingsmenu.png", "ui/main menu/endingsmenu.png"),
    ("optionsmenu.png", "ui/main menu/optionsmenu.png"),
    ("menu_dailyrun.png", "ui/main menu/menu_dailyrun.png"),
];

pub const WEB_BMFONTS: &[(&str, &str, &str)] = &[
    ("bmf_tm16", "font/teammeatfont16bold.fnt", "font/teammeatfont16bold_0.png"),
    ("bmf_tm20", "font/teammeatfont20bold.fnt", "font/teammeatfont20bold_0.png"),
    ("bmf_tmx10", "font/teammeatex/teammeatex10.fnt", "font/teammeatex/teammeatex10_0.png"),
    ("bmf_uph", "font/upheaval.fnt", "font/upheaval_0.png"),
];

pub const WEB_ANM2_FILES: &[(&str, &str)] = &[
    ("char_normal", "ui/main menu/charactermenu.anm2"),
    ("char_tainted", "ui/main menu/charactermenualt.anm2"),
    ("challenges", "ui/main menu/challengemenu.anm2"),
    ("death_screen", "ui/death screen.anm2"),
];

/// Pixel rectangle inside a sprite sheet.
#[derive(Debug, Clone, Copy)]
pub struct PxRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[allow(dead_code)]
impl PxRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn to_uv(self, tex_size: Vec2) -> Rect {
        Rect::from_min_max(
            Pos2::new(self.x / tex_size.x, self.y / tex_size.y),
            Pos2::new((self.x + self.w) / tex_size.x, (self.y + self.h) / tex_size.y),
        )
    }

    pub fn to_uv_flipped_x(self, tex_size: Vec2) -> Rect {
        Rect::from_min_max(
            Pos2::new((self.x + self.w) / tex_size.x, self.y / tex_size.y),
            Pos2::new(self.x / tex_size.x, (self.y + self.h) / tex_size.y),
        )
    }

    pub fn to_uv_flipped_y(self, tex_size: Vec2) -> Rect {
        Rect::from_min_max(
            Pos2::new(self.x / tex_size.x, (self.y + self.h) / tex_size.y),
            Pos2::new((self.x + self.w) / tex_size.x, self.y / tex_size.y),
        )
    }
}

/// Official Repentance+ `completion_widget.anm2` mark layout on the 96x96 Post-It sheet.
pub const REAL_POSTIT_MARKS: &[(MarkKind, f32, f32, f32)] = &[
    (MarkKind::MomsHeart, 64.0, 22.0, 7.0),
    (MarkKind::Isaac, 32.0, 34.0, 17.0),
    (MarkKind::Satan, 48.0, 25.0, 23.0),
    (MarkKind::BossRush, 80.0, 14.0, 36.0),
    (MarkKind::BlueBaby, 0.0, 49.0, 20.0),
    (MarkKind::Lamb, 16.0, 37.0, 32.0),
    (MarkKind::MegaSatan, 112.0, 54.0, 37.0),
    (MarkKind::Greed, 144.0, 64.0, 16.0),
    (MarkKind::Hush, 128.0, 11.0, 51.0),
    (MarkKind::Mother, 160.0, 27.0, 49.0),
    (MarkKind::Beast, 176.0, 41.0, 54.0),
];

/// Exact official handwritten character name sprite crops from `charactermenu.anm2` & `charactermenualt.anm2`.
/// Returns `(crop, pos_x_offset, pos_y_offset)` in native 480x270 virtual coordinates.
pub fn character_name_sprite(char_id: usize, tainted: bool) -> (PxRect, f32, f32) {
    let base = if char_id >= 17 { char_id - 17 } else { char_id };
    match base {
        0 => (PxRect::new(0.0, 288.0, 80.0, 32.0), 219.0 - 16.0, 148.0 - 16.0),
        1 => (PxRect::new(0.0, 352.0, 80.0, 32.0), 213.0 - 16.0, 148.0 - 16.0),
        2 => (PxRect::new(0.0, 320.0, 80.0, 32.0), 219.0 - 16.0, 148.0 - 16.0),
        3 => (PxRect::new(0.0, 384.0, 80.0, 32.0), 219.0 - 16.0, 148.0 - 16.0),
        4 => (PxRect::new(0.0, 448.0, 80.0, 32.0), 223.0 - 16.0, 148.0 - 16.0), // ???
        5 => (PxRect::new(0.0, 416.0, 80.0, 32.0), 224.0 - 16.0, 148.0 - 16.0),
        6 => (PxRect::new(0.0, 480.0, 80.0, 32.0), 213.0 - 16.0, 148.0 - 16.0),
        7 => (PxRect::new(80.0, 320.0, 80.0, 32.0), 219.0 - 16.0, 148.0 - 16.0),
        8 => (PxRect::new(80.0, 288.0, 80.0, 32.0), 215.0 - 16.0, 148.0 - 16.0),
        9 => (PxRect::new(80.0, 352.0, 80.0, 32.0), 222.0 - 16.0, 149.0 - 16.0),
        10 => (PxRect::new(80.0, 384.0, 80.0, 32.0), 224.0 - 16.0, 148.0 - 16.0),
        11 => (PxRect::new(176.0, 480.0, 80.0, 32.0), 212.0 - 16.0, 148.0 - 16.0),
        12 => (PxRect::new(176.0, 512.0, 80.0, 32.0), 211.0 - 16.0, 148.0 - 16.0),
        13 => (PxRect::new(256.0, 480.0, 96.0, 32.0), 215.0 - 16.0, 148.0 - 16.0),
        14 => (PxRect::new(256.0, 512.0, 80.0, 32.0), 215.0 - 16.0, 148.0 - 16.0),
        15 => (PxRect::new(432.0, 768.0, 80.0, 32.0), 215.0 - 16.0, 148.0 - 16.0),
        16 => {
            let y = if tainted { 800.0 } else { 832.0 };
            (PxRect::new(432.0, y, 80.0, 32.0), 215.0 - 16.0, 148.0 - 16.0)
        }
        _ => (PxRect::new(432.0, 992.0, 80.0, 32.0), 213.0 - 16.0, 148.0 - 16.0),
    }
}

/// Exact 48x48 portrait crop coordinates from `characterportraits.anm2` & `characterportraitsalt.anm2`.
pub fn character_portrait_crop(char_id: usize) -> PxRect {
    let base = if char_id >= 17 { char_id - 17 } else { char_id };
    let (x, y) = match base {
        0 => (176.0, 288.0),  // Isaac
        1 => (176.0, 336.0),  // Magdalene
        2 => (272.0, 288.0),  // Cain
        3 => (272.0, 336.0),  // Judas
        4 => (368.0, 288.0),  // ???
        5 => (368.0, 336.0),  // Eve
        6 => (176.0, 384.0),  // Samson
        7 => (272.0, 384.0),  // Azazel
        8 => (368.0, 384.0),  // Lazarus
        9 => (176.0, 432.0),  // Eden
        10 => (416.0, 288.0), // The Lost
        11 => (320.0, 432.0), // Lilith
        12 => (368.0, 432.0), // Keeper
        13 => (384.0, 928.0), // Apollyon
        14 => (336.0, 928.0), // The Forgotten
        15 => (464.0, 336.0), // Bethany
        16 => (464.0, 432.0), // Jacob & Esau
        _ => (224.0, 432.0),  // Random (?)
    };
    PxRect::new(x, y, 48.0, 48.0)
}

#[allow(dead_code)]
pub struct GameAssets {
    pub root: Option<PathBuf>,
    pub loaded_official: bool,

    // Real official Isaac BMFonts + game-extracted handwritten menu fonts
    pub font_menu: Option<BmFont>,
    pub font_title: Option<BmFont>,
    pub font_small: Option<BmFont>,
    pub font_numbers: Option<BmFont>,
    pub font_hand: Option<BmFont>,
    pub font_hand_small: Option<BmFont>,

    // Core UI sprite sheets (NEAREST pixel-art filtered)
    pub custom_logo: Option<TextureHandle>,
    pub titlemenu: Option<TextureHandle>,
    pub emptyscreen: Option<TextureHandle>,
    pub menuoverlay: Option<TextureHandle>,
    pub menushadow: Option<TextureHandle>,
    pub background_alt: Option<TextureHandle>,
    pub logo: Option<TextureHandle>,
    pub gamemenu: Option<TextureHandle>,
    pub extrastats: Option<TextureHandle>,
    pub splashes: Option<TextureHandle>,
    pub sketches: Option<TextureHandle>,
    pub sketches2: Option<TextureHandle>,
    pub sketch: Option<TextureHandle>,
    pub completion_widget: Option<TextureHandle>,
    pub difficultywidget: Option<TextureHandle>,
    pub charactermenu: Option<TextureHandle>,
    pub charactermenualt: Option<TextureHandle>,
    pub charactermenubg: Option<TextureHandle>,
    pub pageswapwidget: Option<TextureHandle>,
    pub statsmenu: Option<TextureHandle>,
    pub winstreakwidget: Option<TextureHandle>,
    pub seedwidget: Option<TextureHandle>,
    pub fly: Option<TextureHandle>,
    pub collectionmenu: Option<TextureHandle>,
    pub bestiarymenu: Option<TextureHandle>,
    pub endingsmenupaper: Option<TextureHandle>,
    pub challengeph: Option<TextureHandle>,
    pub challengedoodles: Option<TextureHandle>,
    pub saveselectmenu: Option<TextureHandle>,
    pub secretsmenucomponents: Option<TextureHandle>,
    pub achievement_paper: Option<TextureHandle>,
    pub achievement_paper_plus: Option<TextureHandle>,
    pub questionmark: Option<TextureHandle>,
    pub death_items: Option<TextureHandle>,
    pub death_enemies: Option<TextureHandle>,
    pub death_bosses: Option<TextureHandle>,
    pub onlinemenu: Option<TextureHandle>,
    pub scan_preview: Option<TextureHandle>,

    pub anm2: OfficialAnm2Data,

    // XML mappings & case-insensitive filename indices
    collectible_files: HashMap<usize, PathBuf>,
    achievement_files: HashMap<usize, PathBuf>,
    savedrawing_files: HashMap<String, PathBuf>,

    // Lazy GPU texture caches
    collectible_cache: HashMap<usize, Option<TextureHandle>>,
    achievement_cache: HashMap<usize, Option<TextureHandle>>,
    savedrawing_cache: HashMap<String, Option<TextureHandle>>,

    #[cfg(target_arch = "wasm32")]
    web_state: WebAssetState,
}

#[cfg(target_arch = "wasm32")]
enum WebAssetEvent {
    CoreSheet { key: &'static str, nearest: bool, bytes: Vec<u8> },
    HandExtraSheet { sheet: &'static str, bytes: Vec<u8> },
    BmFontData { key: &'static str, fnt: Vec<u8>, png: Vec<u8> },
    Anm2Xml { key: &'static str, xml: String },
    Manifest(WebAssetManifest),
    Metadata(crate::metadata::GameMetadata),
    Collectible { id: usize, bytes: Vec<u8> },
    Achievement { id: usize, bytes: Vec<u8> },
    SaveDrawing { key: String, bytes: Vec<u8> },
    CoreFailed,
}

#[cfg(target_arch = "wasm32")]
struct WebAssetState {
    inbox: std::rc::Rc<std::cell::RefCell<Vec<WebAssetEvent>>>,
    manifest: WebAssetManifest,
    in_flight_collectibles: std::collections::HashSet<usize>,
    in_flight_achievements: std::collections::HashSet<usize>,
    in_flight_savedrawings: std::collections::HashSet<String>,
    hand_raw_sheets: HashMap<&'static str, image::RgbaImage>,
    hand_fonts_built: bool,
    anm2_xmls: HashMap<&'static str, String>,
    pub core_done: usize,
    pub core_total: usize,
    pub metadata_ready: bool,
}

#[cfg(target_arch = "wasm32")]
impl WebAssetState {
    fn new(core_total: usize) -> Self {
        Self {
            inbox: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            manifest: WebAssetManifest::default(),
            in_flight_collectibles: std::collections::HashSet::new(),
            in_flight_achievements: std::collections::HashSet::new(),
            in_flight_savedrawings: std::collections::HashSet::new(),
            hand_raw_sheets: HashMap::new(),
            hand_fonts_built: false,
            anm2_xmls: HashMap::new(),
            core_done: 0,
            core_total,
            metadata_ready: false,
        }
    }
}

#[allow(dead_code)]
impl GameAssets {
    pub fn set_scan_preview(&mut self, ctx: &egui::Context, img: &image::RgbaImage) {
        let sz = [img.width() as usize, img.height() as usize];
        let cimg = ColorImage::from_rgba_unmultiplied(sz, img.as_raw());
        self.scan_preview = Some(ctx.load_texture("scan_preview", cimg, TextureOptions::LINEAR));
    }

    pub fn load(ctx: &egui::Context) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let root = find_assets_root();
        #[cfg(target_arch = "wasm32")]
        let root: Option<PathBuf> = None;

        #[cfg(target_arch = "wasm32")]
        let web_total = WEB_CORE_SHEETS.len()
            + WEB_HAND_EXTRA_SHEETS.len()
            + WEB_BMFONTS.len()
            + WEB_ANM2_FILES.len()
            + 2; // manifest.json + metadata.json

        let mut this = Self {
            root: root.clone(),
            loaded_official: false,
            font_menu: None,
            font_title: None,
            font_small: None,
            font_numbers: None,
            font_hand: None,
            font_hand_small: None,
            custom_logo: None,
            titlemenu: None,
            emptyscreen: None,
            menuoverlay: None,
            menushadow: None,
            background_alt: None,
            logo: None,
            gamemenu: None,
            extrastats: None,
            splashes: None,
            sketches: None,
            sketches2: None,
            sketch: None,
            completion_widget: None,
            difficultywidget: None,
            charactermenu: None,
            charactermenualt: None,
            charactermenubg: None,
            pageswapwidget: None,
            statsmenu: None,
            winstreakwidget: None,
            seedwidget: None,
            fly: None,
            collectionmenu: None,
            bestiarymenu: None,
            endingsmenupaper: None,
            challengeph: None,
            challengedoodles: None,
            saveselectmenu: None,
            secretsmenucomponents: None,
            achievement_paper: None,
            achievement_paper_plus: None,
            questionmark: None,
            death_items: None,
            death_enemies: None,
            death_bosses: None,
            onlinemenu: None,
            scan_preview: None,
            anm2: OfficialAnm2Data::default(),
            collectible_files: HashMap::new(),
            achievement_files: HashMap::new(),
            savedrawing_files: HashMap::new(),
            collectible_cache: HashMap::new(),
            achievement_cache: HashMap::new(),
            savedrawing_cache: HashMap::new(),
            #[cfg(target_arch = "wasm32")]
            web_state: WebAssetState::new(web_total),
        };

        // Load embedded custom Nano Banana Title Screen logo
        if let Ok(dyn_img) = image::load_from_memory(crate::canvas_draw::CUSTOM_LOGO_PNG) {
            let rgba = dyn_img.to_rgba8();
            let sz = [rgba.width() as usize, rgba.height() as usize];
            let cimg = color_image_from_rgba_straight(sz, rgba.as_raw());
            this.custom_logo = Some(ctx.load_texture("custom_logo", cimg, TextureOptions::NEAREST));
        }

        #[cfg(target_arch = "wasm32")]
        {
            this.spawn_web_core_fetches(ctx.clone());
            return this;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(ref r) = root else {
                return this;
            };

            // Load official Isaac BMFonts (NEAREST pixel-crisp!)
            this.font_menu = BmFont::load(ctx, &r.join("font/teammeatfont16bold.fnt"), "bmf_tm16");
            this.font_title = BmFont::load(ctx, &r.join("font/teammeatfont20bold.fnt"), "bmf_tm20");
            this.font_small = BmFont::load(ctx, &r.join("font/teammeatex/teammeatex10.fnt"), "bmf_tmx10");
            this.font_numbers = BmFont::load(ctx, &r.join("font/upheaval.fnt"), "bmf_uph");
            if let Some(built) = crate::hand_font::build_hand_fonts(r) {
                let sz = [built.menu.atlas.width() as usize, built.menu.atlas.height() as usize];
                let cimg = color_image_from_rgba_straight(sz, built.menu.atlas.as_raw());
                let tex = ctx.load_texture("bmf_hand_menu", cimg, TextureOptions::NEAREST);
                this.font_hand = Some(BmFont {
                    data: built.menu.data,
                    pages: vec![tex],
                });

                let ssz = [built.small.atlas.width() as usize, built.small.atlas.height() as usize];
                let scimg = color_image_from_rgba_straight(ssz, built.small.atlas.as_raw());
                let stex = ctx.load_texture("bmf_hand_small", scimg, TextureOptions::NEAREST);
                this.font_hand_small = Some(BmFont {
                    data: built.small.data,
                    pages: vec![stex],
                });
            }

            // Load core UI sprite sheets
            this.titlemenu = load_png_tex(ctx, "titlemenu", &r.join("ui/main menu/titlemenu.png"), true);
            this.emptyscreen = load_png_tex(ctx, "emptyscreen", &r.join("ui/main menu/emptyscreen.png"), true);
            this.menuoverlay = load_png_tex(ctx, "menuoverlay", &r.join("ui/main menu/menuoverlay.png"), false);
            this.menushadow = load_png_tex(ctx, "menushadow", &r.join("ui/main menu/menushadow.png"), false);
            this.background_alt = load_png_tex(ctx, "background_alt", &r.join("ui/main menu/background alt.png"), true);
            this.logo = load_png_tex(ctx, "logo", &r.join("ui/main menu/logo.png"), true);
            this.gamemenu = load_png_tex(ctx, "gamemenu", &r.join("ui/main menu/gamemenu.png"), true);
            this.extrastats = load_png_tex(ctx, "extrastats", &r.join("ui/main menu/extrastats.png"), true);
            this.splashes = load_png_tex(ctx, "splashes", &r.join("ui/main menu/splashes.png"), true);
            this.sketches = load_png_tex(ctx, "sketches", &r.join("ui/main menu/sketches.png"), true);
            this.sketches2 = load_png_tex(ctx, "sketches2", &r.join("ui/main menu/sketches2.png"), true);
            this.sketch = load_png_tex(ctx, "sketch", &r.join("ui/main menu/sketch.png"), true);
            this.completion_widget = load_png_tex(ctx, "completion_widget", &r.join("ui/completion_widget.png"), true);
            this.difficultywidget = load_png_tex(ctx, "difficultywidget", &r.join("ui/main menu/difficultywidget.png"), true);
            this.charactermenu = load_png_tex(ctx, "charactermenu", &r.join("ui/main menu/charactermenu.png"), true);
            this.charactermenualt = load_png_tex(ctx, "charactermenualt", &r.join("ui/main menu/charactermenualt.png"), true);
            this.charactermenubg = load_png_tex(ctx, "charactermenubg", &r.join("ui/main menu/charactermenubg.png"), true);
            this.pageswapwidget = load_png_tex(ctx, "pageswapwidget", &r.join("ui/main menu/pageswapwidget.png"), true);
            this.statsmenu = load_png_tex(ctx, "statsmenu", &r.join("ui/main menu/statsmenu.png"), true);
            this.winstreakwidget = load_png_tex(ctx, "winstreakwidget", &r.join("ui/main menu/winstreakwidget.png"), true);
            this.seedwidget = load_png_tex(ctx, "seedwidget", &r.join("ui/main menu/seedwidget.png"), true);
            this.fly = load_png_tex(ctx, "fly", &r.join("ui/main menu/fly.png"), true);
            this.collectionmenu = load_png_tex(ctx, "collectionmenu", &r.join("ui/main menu/collectionmenu.png"), true);
            this.bestiarymenu = load_png_tex(ctx, "bestiarymenu", &r.join("ui/main menu/bestiarymenu.png"), true);
            this.endingsmenupaper = load_png_tex(ctx, "endingsmenupaper", &r.join("ui/main menu/endingsmenupaper.png"), true);
            this.challengeph = load_png_tex(ctx, "challengeph", &r.join("ui/main menu/challengeph.png"), true);
            this.challengedoodles = load_png_tex(ctx, "challengedoodles", &r.join("ui/main menu/challengedoodles.png"), true);
            this.saveselectmenu = load_png_tex(ctx, "saveselectmenu", &r.join("ui/main menu/saveselectmenu.png"), true);
            this.secretsmenucomponents = load_png_tex(ctx, "secretsmenucomponents", &r.join("ui/main menu/secretsmenucomponents.png"), true);
            this.achievement_paper = load_png_tex(ctx, "achievement_paper", &r.join("ui/achievement/paper.png"), true);
            this.achievement_paper_plus = load_png_tex(ctx, "achievement_paper_plus", &r.join("ui/achievement/paper_plus.png"), true);
            this.questionmark = load_png_tex(ctx, "questionmark", &r.join("collectibles/questionmark.png"), true);
            this.death_items = load_png_tex(ctx, "death_items", &r.join("ui/death items.png"), true);
            this.death_enemies = load_png_tex(ctx, "death_enemies", &r.join("ui/death enemies.png"), true);
            this.death_bosses = load_png_tex(ctx, "death_bosses", &r.join("ui/death bosses.png"), true);
            this.onlinemenu = load_png_tex(ctx, "onlinemenu", &r.join("ui/main menu/onlinemenu.png"), true);

            this.loaded_official = this.emptyscreen.is_some() && this.completion_widget.is_some();
            this.anm2 = OfficialAnm2Data::load(Some(r));

            this.collectible_files = index_collectibles(r);
            this.achievement_files = index_achievements(r);
            this.savedrawing_files = index_dir_lowercase(&r.join("ui/main menu/savedrawings"));

            this
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn web_loading_progress(&self) -> (usize, usize, bool) {
        let ready = self.web_state.core_done >= self.web_state.core_total
            && self.web_state.metadata_ready
            && self.loaded_official;
        (self.web_state.core_done, self.web_state.core_total, ready)
    }

    #[cfg(target_arch = "wasm32")]
    fn spawn_web_core_fetches(&self, ctx: egui::Context) {
        use crate::web_bridge::{encode_url_path, fetch_bytes, fetch_text};

        let base = "game_assets/";

        // 1. Core sheets
        for &(key, rel, nearest) in WEB_CORE_SHEETS {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            let url = format!("{base}{}", encode_url_path(rel));
            wasm_bindgen_futures::spawn_local(async move {
                match fetch_bytes(&url).await {
                    Ok(bytes) => inbox.borrow_mut().push(WebAssetEvent::CoreSheet {
                        key,
                        nearest,
                        bytes,
                    }),
                    Err(_) => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }

        // 2. Extra sheets for hand_font
        for &(sheet, rel) in WEB_HAND_EXTRA_SHEETS {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            let url = format!("{base}{}", encode_url_path(rel));
            wasm_bindgen_futures::spawn_local(async move {
                match fetch_bytes(&url).await {
                    Ok(bytes) => inbox
                        .borrow_mut()
                        .push(WebAssetEvent::HandExtraSheet { sheet, bytes }),
                    Err(_) => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }

        // 3. Official BMFonts
        for &(key, fnt_rel, png_rel) in WEB_BMFONTS {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            let fnt_url = format!("{base}{}", encode_url_path(fnt_rel));
            let png_url = format!("{base}{}", encode_url_path(png_rel));
            wasm_bindgen_futures::spawn_local(async move {
                match (fetch_bytes(&fnt_url).await, fetch_bytes(&png_url).await) {
                    (Ok(fnt), Ok(png)) => inbox
                        .borrow_mut()
                        .push(WebAssetEvent::BmFontData { key, fnt, png }),
                    _ => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }

        // 4. Official ANM2 XML layouts
        for &(key, rel) in WEB_ANM2_FILES {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            let url = format!("{base}{}", encode_url_path(rel));
            wasm_bindgen_futures::spawn_local(async move {
                match fetch_text(&url).await {
                    Ok(xml) => inbox.borrow_mut().push(WebAssetEvent::Anm2Xml { key, xml }),
                    Err(_) => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }

        // 5. Manifest (lazy sprite paths)
        {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match fetch_text("game_assets/manifest.json").await {
                    Ok(txt) => {
                        if let Ok(m) = serde_json::from_str::<WebAssetManifest>(&txt) {
                            inbox.borrow_mut().push(WebAssetEvent::Manifest(m));
                        } else {
                            inbox.borrow_mut().push(WebAssetEvent::CoreFailed);
                        }
                    }
                    Err(_) => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }

        // 6. Metadata (achievements, collectibles, EID Spanish/English, challenges, bestiary)
        {
            let inbox = self.web_state.inbox.clone();
            let ctx_c = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match fetch_text("game_assets/metadata.json").await {
                    Ok(txt) => {
                        if let Ok(meta) = crate::metadata::GameMetadata::from_json_str(&txt) {
                            inbox.borrow_mut().push(WebAssetEvent::Metadata(meta));
                        } else {
                            inbox.borrow_mut().push(WebAssetEvent::CoreFailed);
                        }
                    }
                    Err(_) => inbox.borrow_mut().push(WebAssetEvent::CoreFailed),
                }
                ctx_c.request_repaint();
            });
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn poll_web_loads(
        &mut self,
        ctx: &egui::Context,
        metadata_out: &mut crate::metadata::GameMetadata,
        anm2_out: &mut OfficialAnm2Data,
    ) -> bool {
        let events: Vec<WebAssetEvent> = {
            let mut guard = self.web_state.inbox.borrow_mut();
            std::mem::take(&mut *guard)
        };
        if events.is_empty() {
            return false;
        }
        let mut metadata_updated = false;
        for ev in events {
            match ev {
                WebAssetEvent::CoreSheet { key, nearest, bytes } => {
                    self.web_state.core_done += 1;
                    // Keep raw unsanitized copies of the 4 core sheets used by `hand_font`!
                    let hand_name: Option<&'static str> = match key {
                        "gamemenu" => Some("gamemenu.png"),
                        "statsmenu" => Some("statsmenu.png"),
                        "charactermenu" => Some("charactermenu.png"),
                        "onlinemenu" => Some("onlinemenu.png"),
                        _ => None,
                    };
                    if let Some(hn) = hand_name {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            self.web_state.hand_raw_sheets.insert(hn, dyn_img.to_rgba8());
                        }
                    }
                    let tex = load_png_tex_bytes(ctx, key, &bytes, nearest);
                    match key {
                        "titlemenu" => self.titlemenu = tex,
                        "emptyscreen" => self.emptyscreen = tex,
                        "menuoverlay" => self.menuoverlay = tex,
                        "menushadow" => self.menushadow = tex,
                        "background_alt" => self.background_alt = tex,
                        "logo" => self.logo = tex,
                        "gamemenu" => self.gamemenu = tex,
                        "extrastats" => self.extrastats = tex,
                        "splashes" => self.splashes = tex,
                        "sketches" => self.sketches = tex,
                        "sketches2" => self.sketches2 = tex,
                        "sketch" => self.sketch = tex,
                        "completion_widget" => self.completion_widget = tex,
                        "difficultywidget" => self.difficultywidget = tex,
                        "charactermenu" => self.charactermenu = tex,
                        "charactermenualt" => self.charactermenualt = tex,
                        "charactermenubg" => self.charactermenubg = tex,
                        "pageswapwidget" => self.pageswapwidget = tex,
                        "statsmenu" => self.statsmenu = tex,
                        "winstreakwidget" => self.winstreakwidget = tex,
                        "seedwidget" => self.seedwidget = tex,
                        "fly" => self.fly = tex,
                        "collectionmenu" => self.collectionmenu = tex,
                        "bestiarymenu" => self.bestiarymenu = tex,
                        "endingsmenupaper" => self.endingsmenupaper = tex,
                        "challengeph" => self.challengeph = tex,
                        "challengedoodles" => self.challengedoodles = tex,
                        "saveselectmenu" => self.saveselectmenu = tex,
                        "secretsmenucomponents" => self.secretsmenucomponents = tex,
                        "achievement_paper" => self.achievement_paper = tex,
                        "achievement_paper_plus" => self.achievement_paper_plus = tex,
                        "questionmark" => self.questionmark = tex,
                        "death_items" => self.death_items = tex,
                        "death_enemies" => self.death_enemies = tex,
                        "death_bosses" => self.death_bosses = tex,
                        "onlinemenu" => self.onlinemenu = tex,
                        _ => {}
                    }
                    self.loaded_official =
                        self.emptyscreen.is_some() && self.completion_widget.is_some();
                }
                WebAssetEvent::HandExtraSheet { sheet, bytes } => {
                    self.web_state.core_done += 1;
                    if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                        self.web_state.hand_raw_sheets.insert(sheet, dyn_img.to_rgba8());
                    }
                }
                WebAssetEvent::BmFontData { key, fnt, png } => {
                    self.web_state.core_done += 1;
                    let font = BmFont::from_bytes(ctx, &fnt, &[&png], key);
                    match key {
                        "bmf_tm16" => self.font_menu = font,
                        "bmf_tm20" => self.font_title = font,
                        "bmf_tmx10" => self.font_small = font,
                        "bmf_uph" => self.font_numbers = font,
                        _ => {}
                    }
                }
                WebAssetEvent::Anm2Xml { key, xml } => {
                    self.web_state.core_done += 1;
                    self.web_state.anm2_xmls.insert(key, xml);
                    let parsed = OfficialAnm2Data::from_xml_strings(
                        self.web_state.anm2_xmls.get("char_normal").map(String::as_str),
                        self.web_state.anm2_xmls.get("char_tainted").map(String::as_str),
                        self.web_state.anm2_xmls.get("challenges").map(String::as_str),
                        self.web_state.anm2_xmls.get("death_screen").map(String::as_str),
                    );
                    self.anm2 = parsed.clone();
                    *anm2_out = parsed;
                }
                WebAssetEvent::Manifest(m) => {
                    self.web_state.core_done += 1;
                    self.web_state.manifest = m;
                }
                WebAssetEvent::Metadata(meta) => {
                    self.web_state.core_done += 1;
                    self.web_state.metadata_ready = true;
                    *metadata_out = meta;
                    metadata_updated = true;
                }
                WebAssetEvent::Collectible { id, bytes } => {
                    self.web_state.in_flight_collectibles.remove(&id);
                    let tex = load_png_tex_bytes(ctx, &format!("item_{id}"), &bytes, true);
                    self.collectible_cache.insert(id, tex);
                }
                WebAssetEvent::Achievement { id, bytes } => {
                    self.web_state.in_flight_achievements.remove(&id);
                    let tex = load_png_tex_bytes(ctx, &format!("ach_{id}"), &bytes, true);
                    self.achievement_cache.insert(id, tex);
                }
                WebAssetEvent::SaveDrawing { key, bytes } => {
                    self.web_state.in_flight_savedrawings.remove(&key);
                    let tex = load_png_tex_bytes(ctx, &format!("sd_{key}"), &bytes, true);
                    self.savedrawing_cache.insert(key, tex);
                }
                WebAssetEvent::CoreFailed => {
                    self.web_state.core_done += 1;
                }
            }
        }

        // Build `HandMenu` & `HandSmall` the instant all 7 source sheets arrive!
        if !self.web_state.hand_fonts_built && self.web_state.hand_raw_sheets.len() >= 7 {
            if let Some(built) =
                crate::hand_font::build_hand_fonts_from_sheets(&self.web_state.hand_raw_sheets)
            {
                let sz = [built.menu.atlas.width() as usize, built.menu.atlas.height() as usize];
                let cimg = color_image_from_rgba_straight(sz, built.menu.atlas.as_raw());
                let tex = ctx.load_texture("bmf_hand_menu", cimg, TextureOptions::NEAREST);
                self.font_hand = Some(BmFont {
                    data: built.menu.data,
                    pages: vec![tex],
                });

                let ssz = [built.small.atlas.width() as usize, built.small.atlas.height() as usize];
                let scimg = color_image_from_rgba_straight(ssz, built.small.atlas.as_raw());
                let stex = ctx.load_texture("bmf_hand_small", scimg, TextureOptions::NEAREST);
                self.font_hand_small = Some(BmFont {
                    data: built.small.data,
                    pages: vec![stex],
                });
                self.web_state.hand_fonts_built = true;
                self.web_state.hand_raw_sheets.clear();
            }
        }

        metadata_updated
    }

    // -------------------------------------------------------------------------
    // Official Isaac BMFont text helpers (with graceful fallback)
    // -------------------------------------------------------------------------
    pub fn draw_menu_text(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
    ) -> Rect {
        if let Some(ref f) = self.font_menu {
            f.draw(painter, pos, align, text, scale, color)
        } else {
            painter.text(pos, align, text, display_font(16.0 * scale), color)
        }
    }

    pub fn draw_menu_text_trunc(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        max_w: f32,
        color: Color32,
    ) -> Rect {
        if let Some(ref f) = self.font_menu {
            f.draw_truncated(painter, pos, align, text, scale, max_w, color)
        } else {
            painter.text(pos, align, text, display_font(16.0 * scale), color)
        }
    }

    pub fn draw_title_text(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
    ) -> Rect {
        if let Some(ref f) = self.font_title {
            f.draw(painter, pos, align, text, scale, color)
        } else {
            painter.text(pos, align, text, display_font(20.0 * scale), color)
        }
    }

    pub fn draw_small_text(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        color: Color32,
    ) -> Rect {
        if let Some(ref f) = self.font_small {
            f.draw(painter, pos, align, text, scale, color)
        } else {
            painter.text(pos, align, text, display_font(12.0 * scale), color)
        }
    }

    pub fn draw_small_text_trunc(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        align: Align2,
        text: &str,
        scale: f32,
        max_w: f32,
        color: Color32,
    ) -> Rect {
        if let Some(ref f) = self.font_small {
            f.draw_truncated(painter, pos, align, text, scale, max_w, color)
        } else {
            painter.text(pos, align, text, display_font(12.0 * scale), color)
        }
    }

    pub fn draw_wrapped_small(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        text: &str,
        scale: f32,
        color: Color32,
        centered: bool,
    ) {
        if let Some(ref f) = self.font_small {
            f.draw_wrapped(painter, bounds, text, scale, color, centered);
        } else if let Some(ref f) = self.font_menu {
            f.draw_wrapped(painter, bounds, text, scale * 0.72, color, centered);
        } else {
            painter.text(
                bounds.center(),
                Align2::CENTER_CENTER,
                text,
                display_font(12.0 * scale),
                color,
            );
        }
    }

    pub fn measure_menu(&self, text: &str, scale: f32) -> Vec2 {
        if let Some(ref f) = self.font_menu {
            f.measure(text, scale)
        } else {
            Vec2::new(text.len() as f32 * 9.5 * scale, 18.0 * scale)
        }
    }

    // -------------------------------------------------------------------------
    // Lazy Sprite Caches
    // -------------------------------------------------------------------------
    pub fn get_collectible_tex(&mut self, ctx: &egui::Context, id: usize) -> Option<TextureHandle> {
        if let Some(cached) = self.collectible_cache.get(&id) {
            return cached.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let tex = self
                .collectible_files
                .get(&id)
                .and_then(|p| load_png_tex(ctx, &format!("item_{id}"), p, true));
            self.collectible_cache.insert(id, tex.clone());
            return tex;
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(rel) = self.web_state.manifest.collectibles.get(&id).cloned() {
                if self.web_state.in_flight_collectibles.insert(id) {
                    let inbox = self.web_state.inbox.clone();
                    let ctx_c = ctx.clone();
                    let url = format!("game_assets/{}", crate::web_bridge::encode_url_path(&rel));
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(bytes) = crate::web_bridge::fetch_bytes(&url).await {
                            inbox
                                .borrow_mut()
                                .push(WebAssetEvent::Collectible { id, bytes });
                            ctx_c.request_repaint();
                        }
                    });
                }
            }
            None
        }
    }

    pub fn get_achievement_tex(&mut self, ctx: &egui::Context, id: usize) -> Option<TextureHandle> {
        if let Some(cached) = self.achievement_cache.get(&id) {
            return cached.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let tex = self
                .achievement_files
                .get(&id)
                .and_then(|p| load_png_tex(ctx, &format!("ach_{id}"), p, true));
            self.achievement_cache.insert(id, tex.clone());
            return tex;
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(rel) = self.web_state.manifest.achievements.get(&id).cloned() {
                if self.web_state.in_flight_achievements.insert(id) {
                    let inbox = self.web_state.inbox.clone();
                    let ctx_c = ctx.clone();
                    let url = format!("game_assets/{}", crate::web_bridge::encode_url_path(&rel));
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(bytes) = crate::web_bridge::fetch_bytes(&url).await {
                            inbox
                                .borrow_mut()
                                .push(WebAssetEvent::Achievement { id, bytes });
                            ctx_c.request_repaint();
                        }
                    });
                }
            }
            None
        }
    }

    pub fn get_savedrawing_tex(&mut self, ctx: &egui::Context, filename: &str) -> Option<TextureHandle> {
        let key = filename.to_lowercase();
        if let Some(cached) = self.savedrawing_cache.get(&key) {
            return cached.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let tex = self
                .savedrawing_files
                .get(&key)
                .and_then(|p| load_png_tex(ctx, &format!("sd_{key}"), p, true));
            self.savedrawing_cache.insert(key, tex.clone());
            return tex;
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(rel) = self.web_state.manifest.savedrawings.get(&key).cloned() {
                if self.web_state.in_flight_savedrawings.insert(key.clone()) {
                    let inbox = self.web_state.inbox.clone();
                    let ctx_c = ctx.clone();
                    let url = format!("game_assets/{}", crate::web_bridge::encode_url_path(&rel));
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(bytes) = crate::web_bridge::fetch_bytes(&url).await {
                            inbox
                                .borrow_mut()
                                .push(WebAssetEvent::SaveDrawing { key, bytes });
                            ctx_c.request_repaint();
                        }
                    });
                }
            }
            None
        }
    }

    // -------------------------------------------------------------------------
    // Full-Window Backdrop + Ambient Animated Menu Flies
    // -------------------------------------------------------------------------
    pub fn paint_menu_backdrop(&self, painter: &egui::Painter, rect: Rect, tainted_blend: f32) -> bool {
        let Some(ref bg) = self.emptyscreen else {
            return false;
        };

        let tb = tainted_blend.clamp(0.0, 1.0);
        let r = (255.0 * (1.0 - tb) + 92.0 * tb) as u8;
        let g = (255.0 * (1.0 - tb) + 70.0 * tb) as u8;
        let b = (255.0 * (1.0 - tb) + 68.0 * tb) as u8;
        let tint = Color32::from_rgb(r, g, b);

        // Cover-fit emptyscreen.png cleanly preserving exact 16:9 aspect ratio (480x270)
        let tex_aspect = bg.size_vec2().x / bg.size_vec2().y.max(1.0);
        let rect_aspect = rect.width() / rect.height().max(1.0);
        let uv = if rect_aspect > tex_aspect {
            let h = tex_aspect / rect_aspect;
            let pad = (1.0 - h) * 0.5;
            Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
        } else {
            let w = rect_aspect / tex_aspect;
            let pad = (1.0 - w) * 0.5;
            Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
        };
        painter.image(bg.id(), rect, uv, tint);

        // Subtle margin doodles from `charactermenubg.png` in normal mode
        if tb < 0.85 {
            if let Some(ref cbg) = self.charactermenubg {
                let alpha = ((1.0 - tb) * 145.0) as u8;
                let sz = cbg.size_vec2();
                // Poop & stick doodle top-left margin
                let crop1 = PxRect::new(0.0, 0.0, 160.0, 160.0);
                let r1 = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 86.0), Vec2::splat(118.0));
                painter.image(cbg.id(), r1, crop1.to_uv(sz), Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
                // Crying Isaac doodle bottom-right margin
                let crop2 = PxRect::new(124.0, 326.0, 104.0, 100.0);
                let r2 = Rect::from_min_size(Pos2::new(rect.right() - 118.0, rect.bottom() - 108.0), Vec2::new(94.0, 90.0));
                painter.image(cbg.id(), r2, crop2.to_uv(sz), Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
            }
        }

        // Tainted closet torn wall holes (`background alt.png`) smoothly revealed with `tainted_blend`!
        if tb > 0.02 {
            if let Some(ref alt) = self.background_alt {
                let alpha = (tb * 230.0) as u8;
                let sz = alt.size_vec2();
                let hole1 = PxRect::new(0.0, 0.0, 64.0, 128.0);
                let hole2 = PxRect::new(0.0, 128.0, 88.0, 96.0);
                let r1 = Rect::from_min_size(
                    Pos2::new(rect.right() - 112.0, rect.top() + 72.0),
                    Vec2::new(96.0, 192.0),
                );
                let r2 = Rect::from_min_size(
                    Pos2::new(rect.left() + 16.0, rect.bottom() - 160.0),
                    Vec2::new(132.0, 144.0),
                );
                let c = Color32::from_rgba_unmultiplied(255, 225, 220, alpha);
                painter.image(alt.id(), r1, hole1.to_uv(sz), c);
                painter.image(alt.id(), r2, hole2.to_uv(sz), c);
            }
        }

        // Real `menuoverlay.png` edge vignette
        if let Some(ref ov) = self.menuoverlay {
            let ov_tint = Color32::from_rgba_unmultiplied(
                (120.0 * (1.0 - tb) + 32.0 * tb) as u8,
                (96.0 * (1.0 - tb) + 10.0 * tb) as u8,
                (86.0 * (1.0 - tb) + 10.0 * tb) as u8,
                (95.0 * (1.0 - tb) + 175.0 * tb) as u8,
            );
            painter.image(
                ov.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                ov_tint,
            );
        }

        true
    }

    /// Paint 2 authentic flapping Isaac menu flies (`fly.png`) gently buzzing in the margins!
    pub fn paint_ambient_flies(&self, painter: &egui::Painter, bounds: Rect, time: f64) {
        let Some(ref tex) = self.fly else { return };
        let sz = tex.size_vec2();
        let wing_frame = ((time * 22.0) as u64) % 2;
        let fw = sz.x * 0.5;
        let fh = sz.y * 0.5;
        let fly_crop = PxRect::new(0.0, wing_frame as f32 * fh, fw, fh);
        let shadow_crop = PxRect::new(fw, wing_frame as f32 * fh, fw, fh);

        let t = time as f32;
        let flies = [
            (
                Pos2::new(
                    bounds.left() + 46.0 + (t * 0.9).sin() * 24.0 + (t * 2.3).cos() * 6.0,
                    bounds.bottom() - 62.0 + (t * 1.4).cos() * 18.0,
                ),
                Vec2::new(28.0, 23.3),
            ),
            (
                Pos2::new(
                    bounds.right() - 56.0 + (t * 0.75 + 2.0).cos() * 26.0,
                    bounds.top() + 128.0 + (t * 1.15 + 1.0).sin() * 22.0,
                ),
                Vec2::new(24.0, 20.0),
            ),
        ];

        for (pos, size) in flies {
            let shadow_r = Rect::from_center_size(pos + Vec2::new(6.0, 8.0), size);
            let fly_r = Rect::from_center_size(pos, size);
            painter.image(
                tex.id(),
                shadow_r,
                shadow_crop.to_uv(sz),
                Color32::from_rgba_unmultiplied(255, 255, 255, 110),
            );
            painter.image(tex.id(), fly_r, fly_crop.to_uv(sz), Color32::WHITE);
        }
    }

    // -------------------------------------------------------------------------
    // Aspect-Ratio-Locked Official UI Widgets & Paper Buttons
    // -------------------------------------------------------------------------
    pub fn paint_official_logo(&self, painter: &egui::Painter, rect: Rect) -> bool {
        let Some(ref logo) = self.logo else { return false };
        let crop = PxRect::new(72.0, 0.0, 336.0, 152.0);
        paint_crop_fit(painter, logo, rect, crop, Color32::WHITE);
        true
    }

    pub fn paint_official_cursor(&self, painter: &egui::Painter, rect: Rect, tint: Color32) -> bool {
        let Some(ref sm) = self.statsmenu else { return false };
        let crop = PxRect::new(234.0, 24.0, 19.0, 21.0);
        paint_crop_fit(painter, sm, rect, crop, tint);
        true
    }

    /// Authentic Isaac paper-slip button using `seedwidget.png` `(0,0,148,86)` or `collectionmenu.png`
    /// tan banner `(8,185,354,68)` depending on label width, ALWAYS preserving exact native aspect ratio!
    pub fn draw_paper_button(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        height: f32,
        active: bool,
        tainted: bool,
    ) -> egui::Response {
        let base_scale = (height / 36.0).clamp(0.52, 0.90);
        let text_w = self.measure_menu(label, base_scale).x;
        let short_w = height * (148.0 / 86.0);
        let use_wide_banner = text_w + 18.0 > short_w * 1.15;
        let width = if use_wide_banner {
            (height * (354.0 / 68.0) * 0.72).max(text_w + 26.0).min(height * (354.0 / 68.0))
        } else {
            short_w
        };

        let size = Vec2::new(width, height);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

        let lift = if resp.hovered() || active { -2.0 } else { 0.0 };
        let draw_r = rect.translate(Vec2::new(0.0, lift));

        let tint = if active {
            if tainted {
                Color32::from_rgb(220, 148, 148)
            } else {
                Color32::from_rgb(245, 208, 204)
            }
        } else if resp.hovered() {
            Color32::from_rgb(255, 248, 244)
        } else if tainted {
            Color32::from_rgb(175, 145, 142)
        } else {
            Color32::WHITE
        };

        if use_wide_banner {
            if let Some(ref tex) = self.collectionmenu {
                let crop = PxRect::new(8.0, 185.0, 354.0, 68.0);
                let placed = fit_rect_aspect(draw_r, crop.w / crop.h);
                ui.painter().image(tex.id(), placed, crop.to_uv(tex.size_vec2()), tint);
            } else {
                ui.painter().rect_filled(draw_r, CornerRadius::same(3), PAPER_CARD);
            }
        } else if let Some(ref tex) = self.seedwidget {
            let crop = PxRect::new(0.0, 0.0, 148.0, 86.0);
            let placed = fit_rect_aspect(draw_r, crop.w / crop.h);
            ui.painter().image(tex.id(), placed, crop.to_uv(tex.size_vec2()), tint);
        } else {
            ui.painter().rect_filled(draw_r, CornerRadius::same(3), PAPER_CARD);
        }

        let txt_col = if active {
            if tainted { TAINTED_RED } else { BLOOD_RED }
        } else {
            INK
        };
        let fit_scale = if text_w > draw_r.width() - 16.0 {
            base_scale * ((draw_r.width() - 16.0) / text_w.max(1.0))
        } else {
            base_scale
        };
        self.draw_menu_text_trunc(
            ui.painter(),
            draw_r.center() + Vec2::new(0.0, -1.0),
            Align2::CENTER_CENTER,
            label,
            fit_scale.clamp(0.45, 0.95),
            draw_r.width() - 14.0,
            txt_col,
        );

        resp
    }

    /// Paint the real tilted `"WIN STREAK"` paper widget (`winstreakwidget.png`, exact 114x82 aspect!)
    pub fn paint_winstreak_widget(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        streak: i32,
        best_streak: i32,
    ) -> Rect {
        let crop = PxRect::new(0.0, 0.0, 114.0, 82.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.winstreakwidget {
            let sz = tex.size_vec2();
            painter.image(tex.id(), placed, crop.to_uv(sz), Color32::WHITE);

            // Real happy face (streak >= 0) or poop doodle (streak < 0)
            let icon_crop = if streak >= 0 {
                PxRect::new(70.0, 102.0, 22.0, 22.0)
            } else {
                PxRect::new(100.0, 102.0, 22.0, 22.0)
            };
            let s = placed.width() / crop.w;
            let icon_r = Rect::from_min_size(
                Pos2::new(placed.left() + 18.0 * s, placed.top() + 38.0 * s),
                Vec2::splat(20.0 * s),
            );
            painter.image(tex.id(), icon_r, icon_crop.to_uv(sz), Color32::WHITE);

            let num_col = if streak > 0 {
                Color32::from_rgb(44, 118, 60)
            } else if streak < 0 {
                BLOOD_RED
            } else {
                INK
            };
            self.draw_title_text(
                painter,
                Pos2::new(placed.left() + 66.0 * s, placed.top() + 45.0 * s),
                Align2::CENTER_CENTER,
                &streak.to_string(),
                (0.75 * s).clamp(0.7, 1.5),
                num_col,
            );
            self.draw_small_text(
                painter,
                Pos2::new(placed.center().x, placed.bottom() - 14.0 * s),
                Align2::CENTER_CENTER,
                &format!("BEST: {best_streak}"),
                (0.55 * s).clamp(0.55, 1.1),
                INK_SOFT,
            );
        }
        placed
    }

    /// Paint the real official `statsmenu.png` Paper 1 (`208x224`) strictly preserving aspect ratio!
    /// Returns the exact screen `Rect` where the paper was drawn.
    pub fn paint_stats_paper1_fit(&self, painter: &egui::Painter, bounds: Rect) -> Rect {
        let crop = PxRect::new(0.0, 0.0, 208.0, 224.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.statsmenu {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint the real official `statsmenu.png` Paper 2 (`208x176`) strictly preserving aspect ratio!
    pub fn paint_stats_paper2_fit(&self, painter: &egui::Painter, bounds: Rect) -> Rect {
        let crop = PxRect::new(0.0, 336.0, 208.0, 176.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.statsmenu {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint the real `"WHO AM I ?"` parchment sheet strictly preserving exact `232x246` aspect ratio!
    pub fn paint_who_am_i_sheet_fit(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        tainted: bool,
    ) -> Rect {
        let crop = PxRect::new(124.0, 16.0, 232.0, 246.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        let tex = if tainted {
            self.charactermenualt.as_ref()
        } else {
            self.charactermenu.as_ref()
        };
        if let Some(tex) = tex {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint real Left/Right arrows from `charactermenu.png` `(0,272,32,16)` and `(32,272,32,16)`.
    pub fn paint_char_arrow(&self, painter: &egui::Painter, rect: Rect, right: bool, tint: Color32) {
        if let Some(ref tex) = self.charactermenu {
            let crop = if right {
                PxRect::new(32.0, 272.0, 32.0, 16.0)
            } else {
                PxRect::new(0.0, 272.0, 32.0, 16.0)
            };
            paint_crop_fit(painter, tex, rect, crop, tint);
        }
    }

    /// Paint real official 48x48 character portrait (`charactermenu.png` or `charactermenualt.png`) with tint/alpha.
    pub fn paint_real_character_portrait_tinted(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        char_id: usize,
        tainted: bool,
        tint: Color32,
    ) -> bool {
        let tex = if tainted {
            self.charactermenualt.as_ref()
        } else {
            self.charactermenu.as_ref()
        };
        let Some(tex) = tex else { return false };
        let crop = character_portrait_crop(char_id);
        paint_crop_fit(painter, tex, rect, crop, tint);
        true
    }

    /// Paint the real official Repentance+ Post-It Note (`completion_widget.png`, exact 1:1 square)
    /// with exact `.anm2` mark placement, Delirium crumpled/bloody paper, and hover tooltips!
    pub fn draw_real_postit_in_rect(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        ch: &CharacterMarks,
        edition: Edition,
        interactive_tooltips: bool,
    ) -> bool {
        let Some(ref tex) = self.completion_widget else {
            return false;
        };
        let tex_sz = tex.size_vec2();
        let placed = fit_rect_aspect(rect, 1.0);
        let painter = ui.painter();

        let delirium_lvl = ch
            .marks
            .iter()
            .find(|(m, _)| m.kind == MarkKind::Delirium)
            .map(|(_, l)| *l)
            .unwrap_or(0);

        let paper_x = if ch.tainted { 96.0 } else { 0.0 };
        let paper_y = match delirium_lvl {
            2 => 224.0,
            1 => 128.0,
            _ => 0.0,
        };
        let paper_crop = PxRect::new(paper_x, paper_y, 96.0, 96.0);
        painter.image(tex.id(), placed, paper_crop.to_uv(tex_sz), Color32::WHITE);

        let scale = placed.width() / 96.0;
        let hover_pos = ui.input(|i| i.pointer.hover_pos());
        let mut hovered_mark: Option<(MarkDef, u8)> = None;

        for &(kind, x_crop, px, py) in REAL_POSTIT_MARKS {
            let Some(&(mdef, lvl)) = ch.marks.iter().find(|(m, _)| m.kind == kind) else {
                continue;
            };
            let dest = Rect::from_min_size(
                Pos2::new(placed.left() + px * scale, placed.top() + py * scale),
                Vec2::splat(16.0 * scale),
            );

            match lvl {
                0 => {
                    let crop = PxRect::new(x_crop, 112.0, 16.0, 16.0);
                    painter.image(
                        tex.id(),
                        dest,
                        crop.to_uv(tex_sz),
                        Color32::from_rgba_unmultiplied(110, 92, 88, 34),
                    );
                }
                1 => {
                    let crop = PxRect::new(x_crop, 112.0, 16.0, 16.0);
                    painter.image(tex.id(), dest, crop.to_uv(tex_sz), Color32::WHITE);
                }
                _ => {
                    let crop = PxRect::new(x_crop, 96.0, 16.0, 16.0);
                    painter.image(tex.id(), dest, crop.to_uv(tex_sz), Color32::WHITE);
                }
            }

            if interactive_tooltips {
                if let Some(hp) = hover_pos {
                    if dest.contains(hp) {
                        hovered_mark = Some((mdef, lvl));
                    }
                }
            }
        }

        if let Some((mdef, lvl)) = hovered_mark {
            let resp = ui.interact(placed, ui.id().with(("postit_tip", ch.id)), egui::Sense::hover());
            let lvl_str = match lvl {
                2 => "Hard (Borde Rojo)",
                1 => "Normal (Tinta Negra)",
                _ => "Pendiente",
            };
            let del_note = if edition.mark_count() >= 10 {
                let d_txt = match delirium_lvl {
                    2 => "Hard (Papel arrugado + sangre)",
                    1 => "Normal (Papel arrugado)",
                    _ => "Pendiente (Papel liso)",
                };
                format!("\nDelirium: {d_txt}")
            } else {
                String::new()
            };
            resp.on_hover_text(format!("{} — {}: {}{}", ch.name, mdef.name, lvl_str, del_note));
        }

        true
    }

    pub fn paint_real_mark_icon(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        kind: MarkKind,
        lvl: u8,
    ) -> bool {
        let Some(ref tex) = self.completion_widget else {
            return false;
        };
        let _tex_sz = tex.size_vec2();
        if kind == MarkKind::Delirium {
            let py = match lvl {
                2 => 224.0,
                1 => 128.0,
                _ => 0.0,
            };
            let crop = PxRect::new(0.0, py, 96.0, 96.0);
            let tint = if lvl == 0 {
                Color32::from_rgba_unmultiplied(180, 170, 165, 130)
            } else {
                Color32::WHITE
            };
            paint_crop_fit(painter, tex, rect, crop, tint);
            return true;
        }
        let Some(&(_, x_crop, _, _)) = REAL_POSTIT_MARKS.iter().find(|&&(k, _, _, _)| k == kind) else {
            return false;
        };
        let (y_crop, tint) = match lvl {
            2 => (96.0, Color32::WHITE),
            1 => (112.0, Color32::WHITE),
            _ => (112.0, Color32::from_rgba_unmultiplied(110, 95, 92, 65)),
        };
        paint_crop_fit(painter, tex, rect, PxRect::new(x_crop, y_crop, 16.0, 16.0), tint);
        true
    }

    /// Paint the real official Repentance+ `[E]` Page Swap Widget (`pageswapwidget.png`, exact 64x48 aspect!).
    pub fn paint_page_swap_widget(&self, painter: &egui::Painter, bounds: Rect, tainted: bool) -> Rect {
        let crop = PxRect::new(0.0, 0.0, 64.0, 48.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.pageswapwidget {
            let sz = tex.size_vec2();
            let tint = if tainted {
                Color32::from_rgb(235, 168, 168)
            } else {
                Color32::WHITE
            };
            painter.image(tex.id(), placed, crop.to_uv(sz), tint);

            let icon_crop = if tainted {
                PxRect::new(64.0, 24.0, 24.0, 24.0)
            } else {
                PxRect::new(88.0, 0.0, 24.0, 24.0)
            };
            let key_crop = PxRect::new(88.0, 24.0, 24.0, 24.0);
            let s = placed.height() / 48.0;
            let key_r = Rect::from_min_size(
                Pos2::new(placed.left() + 8.0 * s, placed.top() + 11.0 * s),
                Vec2::splat(22.0 * s),
            );
            let icon_r = Rect::from_min_size(
                Pos2::new(placed.left() + 31.0 * s, placed.top() + 10.0 * s),
                Vec2::splat(22.0 * s),
            );
            painter.image(tex.id(), key_r, key_crop.to_uv(sz), Color32::WHITE);
            painter.image(tex.id(), icon_r, icon_crop.to_uv(sz), Color32::WHITE);
        }
        placed
    }

    /// Paint the real pinned `"STUFF I FOUND"` paper (`collectionmenu.png`, exact 390x185 aspect!).
    pub fn paint_collection_paper_fit(&self, painter: &egui::Painter, bounds: Rect) -> Rect {
        let crop = PxRect::new(0.0, 0.0, 390.0, 185.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.collectionmenu {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint the real tan item-name banner (`collectionmenu.png`, exact 354x68 aspect!).
    pub fn paint_collection_banner_fit(&self, painter: &egui::Painter, bounds: Rect) -> Rect {
        let crop = PxRect::new(8.0, 185.0, 354.0, 68.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.collectionmenu {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint real page bullet dots from `collectionmenu.png` (`(432,80,16,16)` filled / `(432,96,16,16)` hollow).
    pub fn paint_collection_bullet(&self, painter: &egui::Painter, rect: Rect, active: bool) {
        if let Some(ref tex) = self.collectionmenu {
            let crop = if active {
                PxRect::new(432.0, 80.0, 16.0, 16.0)
            } else {
                PxRect::new(432.0, 96.0, 16.0, 16.0)
            };
            paint_crop_fit(painter, tex, rect, crop, Color32::WHITE);
        }
    }

    /// Paint real vertical/horizontal arrows from `secretsmenucomponents.png` (`CursorLeft`/`CursorRight`).
    pub fn paint_secret_arrow(&self, painter: &egui::Painter, rect: Rect, right: bool, tint: Color32) {
        if let Some(ref tex) = self.secretsmenucomponents {
            let crop = if right {
                PxRect::new(32.0, 64.0, 32.0, 32.0)
            } else {
                PxRect::new(0.0, 64.0, 32.0, 32.0)
            };
            paint_crop_fit(painter, tex, rect, crop, tint);
        }
    }

    pub fn paint_real_secret_icon(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        id: usize,
        unlocked: bool,
        tint: Color32,
    ) -> bool {
        let Some(ref tex) = self.secretsmenucomponents else {
            return false;
        };
        let variant = (id % 3) as f32;
        let crop = PxRect::new(variant * 32.0, if unlocked { 0.0 } else { 32.0 }, 32.0, 32.0);
        paint_crop_fit(painter, tex, rect, crop, tint);
        true
    }

    /// Paint the real official `"You Unlocked ..."` achievement popup card (`paper.png` + `achievement_*.png`, exact 263x176!).
    pub fn paint_real_achievement_card_fit(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        bounds: Rect,
        ach_id: usize,
        unlocked: bool,
    ) -> Rect {
        let placed = fit_rect_aspect(bounds, 263.0 / 176.0);
        let paper = if ach_id >= 638 {
            self.achievement_paper_plus.as_ref().or(self.achievement_paper.as_ref())
        } else {
            self.achievement_paper.as_ref()
        };
        if let Some(paper) = paper {
            let tint = if unlocked {
                Color32::WHITE
            } else {
                Color32::from_rgb(165, 155, 150)
            };
            painter.image(
                paper.id(),
                placed,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );

            if unlocked {
                if let Some(art) = self.get_achievement_tex(ctx, ach_id) {
                    painter.image(
                        art.id(),
                        placed,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    /// Paint the real official `challengeph.png` tall Challenges paper (`272x240`, exact aspect ratio!).
    pub fn paint_challenges_paper_fit(&self, painter: &egui::Painter, bounds: Rect) -> Rect {
        let crop = PxRect::new(0.0, 0.0, 272.0, 240.0);
        let placed = fit_rect_aspect(bounds, crop.w / crop.h);
        if let Some(ref tex) = self.challengeph {
            painter.image(tex.id(), placed, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }

    pub fn paint_real_strikeout(&self, painter: &egui::Painter, rect: Rect) -> bool {
        let Some(ref tex) = self.challengeph else { return false };
        let crop = PxRect::new(0.0, 832.0, 272.0, 16.0);
        let strike_r = Rect::from_center_size(
            rect.center(),
            Vec2::new(rect.width() + 10.0, (rect.height() * 0.92).clamp(10.0, 20.0)),
        );
        painter.image(tex.id(), strike_r, crop.to_uv(tex.size_vec2()), Color32::WHITE);
        true
    }

    /// Paint the real two-page open Bestiary Book (`bestiarymenu.png`, Left 240x230 + Right 230x230, exact aspect!).
    /// Returns `(left_page_rect, right_page_rect)`.
    pub fn paint_bestiary_book_fit(&self, painter: &egui::Painter, bounds: Rect) -> (Rect, Rect) {
        let placed = fit_rect_aspect(bounds, 470.0 / 230.0);
        let left_w = placed.width() * (240.0 / 470.0);
        let left_r = Rect::from_min_size(placed.min, Vec2::new(left_w, placed.height()));
        let right_r = Rect::from_min_max(
            Pos2::new(placed.left() + left_w, placed.top()),
            placed.max,
        );

        if let Some(ref tex) = self.bestiarymenu {
            let sz = tex.size_vec2();
            painter.image(
                tex.id(),
                left_r,
                PxRect::new(0.0, 0.0, 240.0, 230.0).to_uv(sz),
                Color32::WHITE,
            );
            painter.image(
                tex.id(),
                right_r,
                PxRect::new(240.0, 0.0, 230.0, 230.0).to_uv(sz),
                Color32::WHITE,
            );
        } else {
            painter.rect_filled(left_r, CornerRadius::same(3), PAPER_CARD);
            painter.rect_filled(right_r, CornerRadius::same(3), PAPER_CARD);
        }

        (left_r, right_r)
    }

    pub fn paint_bestiary_arrow(&self, painter: &egui::Painter, rect: Rect, point_right: bool) {
        if let Some(ref tex) = self.bestiarymenu {
            let sz = tex.size_vec2();
            let crop = PxRect::new(480.0, 110.0, 30.0, 30.0);
            let placed = fit_rect_aspect(rect, 1.0);
            let uv = if point_right {
                crop.to_uv_flipped_x(sz)
            } else {
                crop.to_uv(sz)
            };
            painter.image(tex.id(), placed, uv, Color32::WHITE);
        }
    }

    pub fn paint_file_select_title(&self, painter: &egui::Painter, bounds: Rect) -> bool {
        let Some(ref tex) = self.saveselectmenu else { return false };
        let crop = PxRect::new(16.0, 0.0, 144.0, 32.0);
        paint_crop_fit(painter, tex, bounds, crop, Color32::WHITE);
        true
    }

    /// Paint the real official `FILE 1 / 2 / 3` sheet (`saveselectmenu.png`, exact aspect ratio!) + official 2-frame save drawing!
    pub fn paint_real_save_card_fit(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        bounds: Rect,
        slot: Option<u32>,
        drawing_name: &str,
        frame_toggle: bool,
    ) -> Rect {
        let slot_crop = match slot.unwrap_or(1) {
            2 => PxRect::new(160.0, 272.0, 144.0, 208.0),
            3 => PxRect::new(304.0, 272.0, 144.0, 208.0),
            _ => PxRect::new(0.0, 272.0, 160.0, 208.0),
        };
        let placed = fit_rect_aspect(bounds, slot_crop.w / slot_crop.h);

        if let Some(ref sheet) = self.saveselectmenu {
            painter.image(sheet.id(), placed, slot_crop.to_uv(sheet.size_vec2()), Color32::WHITE);

            if let Some(dtex) = self.get_savedrawing_tex(ctx, drawing_name) {
                let dsz = dtex.size_vec2();
                let crop = if dsz.x >= 200.0 {
                    let half = dsz.x * 0.5;
                    PxRect::new(if frame_toggle { half } else { 0.0 }, 0.0, half, dsz.y)
                } else {
                    PxRect::new(0.0, 0.0, dsz.x, dsz.y)
                };
                let draw_r = Rect::from_min_max(
                    Pos2::new(placed.left() + placed.width() * 0.10, placed.top() + placed.height() * 0.10),
                    Pos2::new(placed.right() - placed.width() * 0.10, placed.bottom() - placed.height() * 0.28),
                );
                paint_crop_fit(painter, &dtex, draw_r, crop, Color32::WHITE);
            }
        } else {
            painter.rect_filled(placed, CornerRadius::same(3), PAPER_CARD);
        }
        placed
    }
}

pub fn pick_official_savedrawing(
    edition: Edition,
    ach_unlocked: usize,
    ach_total: usize,
    hard_marks: usize,
    mom_kills: i32,
    any_beast: bool,
    any_mother: bool,
    any_mega_satan: bool,
) -> &'static str {
    let frac = ach_unlocked as f32 / ach_total.max(1) as f32;
    if frac >= 0.995 {
        return match edition {
            Edition::Rebirth => "15_realplatinumgod.png",
            Edition::Afterbirth | Edition::AfterbirthPlus => "17_1000percent.png",
            _ => "deadgod.png",
        };
    }
    if any_beast {
        return "beast.png";
    }
    if any_mother {
        return "mother.png";
    }
    if any_mega_satan {
        return "16_killmegasatan.png";
    }
    if hard_marks >= 20 {
        return "07_goldengod.png";
    }
    if mom_kills >= 11 {
        return "04_everythingisterrible.png";
    }
    if mom_kills >= 1 {
        return "03_heart.png";
    }
    if ach_unlocked >= 10 {
        return "02_momkill.png";
    }
    "01_basement.png"
}

/// Fit a rectangle inside `bounds` preserving exact `aspect = w / h` (NEVER distorts!).
pub fn fit_rect_aspect(bounds: Rect, aspect: f32) -> Rect {
    let mut w = bounds.width().max(1.0);
    let mut h = w / aspect.max(0.01);
    if h > bounds.height() {
        h = bounds.height().max(1.0);
        w = h * aspect;
    }
    Rect::from_center_size(bounds.center(), Vec2::new(w, h))
}

fn paint_crop_fit(
    painter: &egui::Painter,
    tex: &TextureHandle,
    bounds: Rect,
    crop: PxRect,
    tint: Color32,
) {
    let dest = fit_rect_aspect(bounds, crop.w / crop.h.max(1.0));
    painter.image(tex.id(), dest, crop.to_uv(tex.size_vec2()), tint);
}

/// Clean baked light-paper holes (`#E9DADF`) and opaque light-grey anti-aliasing fringes (`#999092`/`#9F9698`)
/// on official text & icon overlay subregions so they composite cleanly over dark/Tainted backgrounds too.
pub(crate) fn sanitize_overlay_sheet(name: &str, img: &mut image::RgbaImage) {
    if name == "fly" {
        // `fly.png` is 192x160 (96x80 per frame), ~4x denser than the rest of the 480x270 pixel-art UI,
        // with harsh pure-#000000 outlines. Quantize cleanly 4x -> 48x40 (24x20 per frame) and harmonize
        // pure black/white into official Isaac `#372B2D` ink + `#DDD0CC` warm paper wings so flies blend 1:1!
        let nw = (img.width() / 4).max(1);
        let nh = (img.height() / 4).max(1);
        let mut out = image::RgbaImage::new(nw, nh);
        let half_w = nw / 2;
        for by in 0..nh {
            for bx in 0..nw {
                let mut sa = 0.0_f32;
                let mut sr = 0.0_f32;
                let mut sg = 0.0_f32;
                let mut sb = 0.0_f32;
                for dy in 0..4 {
                    for dx in 0..4 {
                        let p = *img.get_pixel(bx * 4 + dx, by * 4 + dy);
                        let a = p[3] as f32;
                        sa += a;
                        sr += p[0] as f32 * a;
                        sg += p[1] as f32 * a;
                        sb += p[2] as f32 * a;
                    }
                }
                let avg_a = sa / 16.0;
                if avg_a < 18.0 || sa <= 0.01 {
                    out.put_pixel(bx, by, image::Rgba([0, 0, 0, 0]));
                    continue;
                }
                if bx < half_w {
                    let r = sr / sa;
                    let g = sg / sa;
                    let b = sb / sa;
                    let lum = ((r + g + b) / (3.0 * 255.0)).clamp(0.0, 1.0);
                    // Harmonize pure black -> `#372B2D` ink (55,43,45) and pure white -> warm wing (220,206,202)
                    let hr = (55.0 + lum * (220.0 - 55.0)).round().clamp(0.0, 255.0) as u8;
                    let hg = (43.0 + lum * (206.0 - 43.0)).round().clamp(0.0, 255.0) as u8;
                    let hb = (45.0 + lum * (202.0 - 45.0)).round().clamp(0.0, 255.0) as u8;
                    let ha = (avg_a * 0.90).round().clamp(0.0, 255.0) as u8;
                    out.put_pixel(bx, by, image::Rgba([hr, hg, hb, ha]));
                } else {
                    // Soft warm-sepia shadow half
                    let ha = (avg_a * 0.78).round().clamp(0.0, 255.0) as u8;
                    out.put_pixel(bx, by, image::Rgba([55, 43, 45, ha]));
                }
            }
        }
        *img = out;
        return;
    }

    let regions: &[(u32, u32, u32, u32)] = match name {
        "difficultywidget" => &[(0, 96, 256, 32), (112, 0, 16, 80)],
        "statsmenu" => &[(0, 224, 256, 112), (208, 24, 48, 104), (224, 400, 32, 112)],
        "extrastats" => &[(0, 0, 128, 128)],
        "winstreakwidget" => &[(64, 96, 64, 32)],
        "gamemenu" => &[(0, 288, 288, 252)],
        "bestiarymenu" => &[(470, 0, 42, 140)],
        "collectionmenu" => &[(432, 32, 16, 80)],
        _ => return,
    };
    let iw = img.width();
    let ih = img.height();
    for &(rx, ry, rw, rh) in regions {
        let x1 = (rx + rw).min(iw);
        let y1 = (ry + rh).min(ih);
        for y in ry..y1 {
            for x in rx..x1 {
                let p = *img.get_pixel(x, y);
                if p[3] <= 180 {
                    continue;
                }
                let max_c = p[0].max(p[1]).max(p[2]);
                let min_c = p[0].min(p[1]).min(p[2]);
                let sat = max_c - min_c;
                let luma = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
                if luma > 200.0 && sat < 32 {
                    // Trapped pale `#E9DADF` paper background inside letter loops (`O/R/A/D`, Pentagram, Coin)
                    img.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                } else if luma > 125.0 && sat < 24 {
                    // Opaque light-grey `#999092`/`#9F9698` AA fringe -> true translucent `#372B2D` dark-ink AA!
                    img.put_pixel(x, y, image::Rgba([55, 43, 45, 100]));
                }
            }
        }
    }
}

/// Convert straight-alpha RGBA bytes to `egui::ColorImage` using true linear premultiplication
/// (`rgb * a / 255`) instead of egui's gamma-boosted `from_rgba_unmultiplied`, preventing bright
/// glowing edge halos around semi-transparent text & anti-aliased sprites on dark or normal paper!
pub(crate) fn color_image_from_rgba_straight(size: [usize; 2], rgba: &[u8]) -> ColorImage {
    let pixels = rgba
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as u32;
            Color32::from_rgba_premultiplied(
                ((p[0] as u32 * a + 127) / 255) as u8,
                ((p[1] as u32 * a + 127) / 255) as u8,
                ((p[2] as u32 * a + 127) / 255) as u8,
                p[3],
            )
        })
        .collect();
    ColorImage { size, pixels }
}

fn load_png_tex_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    nearest: bool,
) -> Option<TextureHandle> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let mut rgba = dyn_img.to_rgba8();
    sanitize_overlay_sheet(name, &mut rgba);
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_img = color_image_from_rgba_straight(size, rgba.as_raw());
    let opts = if nearest {
        TextureOptions::NEAREST
    } else {
        TextureOptions::LINEAR
    };
    Some(ctx.load_texture(name, color_img, opts))
}

#[cfg(not(target_arch = "wasm32"))]
fn load_png_tex(
    ctx: &egui::Context,
    name: &str,
    path: &Path,
    nearest: bool,
) -> Option<TextureHandle> {
    let bytes = fs::read(path).ok()?;
    load_png_tex_bytes(ctx, name, &bytes, nearest)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn find_assets_root() -> Option<PathBuf> {
    if let Some(cache) = dirs::cache_dir() {
        let p = cache.join("isaac-save-viewer/game_assets");
        if p.join("ui/completion_widget.png").is_file() {
            return Some(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let p = home.join(".cache/isaac-save-viewer/game_assets");
        if p.join("ui/completion_widget.png").is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("game_assets");
            if p.join("ui/completion_widget.png").is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn index_dir_lowercase(dir: &Path) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return map;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                map.insert(name.to_lowercase(), p);
            }
        }
    }
    map
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn index_collectibles(root: &Path) -> HashMap<usize, PathBuf> {
    let mut out = HashMap::new();
    let files = index_dir_lowercase(&root.join("collectibles"));
    let Ok(xml) = fs::read_to_string(root.join("items.xml")) else {
        return out;
    };
    let re_tag = Regex::new(r#"<(?:passive|active|familiar)\b[^>]*>"#).unwrap();
    let re_id = Regex::new(r#"\bid="(\d+)""#).unwrap();
    let re_gfx = Regex::new(r#"\bgfx="([^"]+)""#).unwrap();

    for m in re_tag.find_iter(&xml) {
        let tag = m.as_str();
        let Some(id_cap) = re_id.captures(tag) else {
            continue;
        };
        let Some(gfx_cap) = re_gfx.captures(tag) else {
            continue;
        };
        if let Ok(id) = id_cap[1].parse::<usize>() {
            let fname = gfx_cap[1].to_lowercase();
            if let Some(p) = files.get(&fname) {
                out.insert(id, p.clone());
            }
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn index_achievements(root: &Path) -> HashMap<usize, PathBuf> {
    let mut out = HashMap::new();
    let files = index_dir_lowercase(&root.join("ui/achievement"));
    let Ok(xml) = fs::read_to_string(root.join("achievements.xml")) else {
        return out;
    };
    let re_tag = Regex::new(r#"<achievement\b[^>]*>"#).unwrap();
    let re_id = Regex::new(r#"\bid="(\d+)""#).unwrap();
    let re_gfx = Regex::new(r#"\bgfx="([^"]+)""#).unwrap();

    for m in re_tag.find_iter(&xml) {
        let tag = m.as_str();
        let Some(id_cap) = re_id.captures(tag) else {
            continue;
        };
        let Some(gfx_cap) = re_gfx.captures(tag) else {
            continue;
        };
        if let Ok(id) = id_cap[1].parse::<usize>() {
            let fname = gfx_cap[1].to_lowercase();
            if let Some(p) = files.get(&fname) {
                out.insert(id, p.clone());
            }
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub fn export_web_bundle(out_dir: &Path, metadata: &crate::metadata::GameMetadata) -> Result<(), String> {
    let root = find_assets_root()
        .ok_or_else(|| "No se encontro ~/.cache/isaac-save-viewer/game_assets".to_string())?;
    let assets_out = out_dir.join("game_assets");
    fs::create_dir_all(&assets_out).map_err(|e| format!("mkdir failed: {e}"))?;

    let copy_rel = |rel: &str| -> Result<(), String> {
        let src = root.join(rel);
        if !src.is_file() {
            return Err(format!("Falta asset requerido: {}", src.display()));
        }
        let dst = assets_out.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
        }
        fs::copy(&src, &dst).map_err(|e| format!("copy {} failed: {e}", src.display()))?;
        Ok(())
    };

    for &(_, rel, _) in WEB_CORE_SHEETS {
        copy_rel(rel)?;
    }
    for &(_, rel) in WEB_HAND_EXTRA_SHEETS {
        copy_rel(rel)?;
    }
    for &(_, fnt_rel, png_rel) in WEB_BMFONTS {
        copy_rel(fnt_rel)?;
        copy_rel(png_rel)?;
    }
    for &(_, rel) in WEB_ANM2_FILES {
        copy_rel(rel)?;
    }

    let mut manifest = WebAssetManifest::default();

    for (id, src) in index_collectibles(&root) {
        if let Ok(rel) = src.strip_prefix(&root) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            copy_rel(&rel_str)?;
            manifest.collectibles.insert(id, rel_str);
        }
    }
    for (id, src) in index_achievements(&root) {
        if let Ok(rel) = src.strip_prefix(&root) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            copy_rel(&rel_str)?;
            manifest.achievements.insert(id, rel_str);
        }
    }
    for (key, src) in index_dir_lowercase(&root.join("ui/main menu/savedrawings")) {
        if let Ok(rel) = src.strip_prefix(&root) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            copy_rel(&rel_str)?;
            manifest.savedrawings.insert(key, rel_str);
        }
    }

    let manifest_json =
        serde_json::to_string(&manifest).map_err(|e| format!("manifest json error: {e}"))?;
    fs::write(assets_out.join("manifest.json"), manifest_json)
        .map_err(|e| format!("write manifest.json failed: {e}"))?;

    let meta_json =
        serde_json::to_string(metadata).map_err(|e| format!("metadata json error: {e}"))?;
    fs::write(assets_out.join("metadata.json"), meta_json)
        .map_err(|e| format!("write metadata.json failed: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_cached_official_assets() {
        let Some(root) = find_assets_root() else {
            return;
        };
        let items = index_collectibles(&root);
        let achs = index_achievements(&root);
        assert!(items.len() >= 700, "expected >=700 collectibles, got {}", items.len());
        assert!(achs.len() >= 600, "expected >=600 achievements, got {}", achs.len());
        assert!(root.join("ui/completion_widget.png").is_file());
        assert!(root.join("ui/main menu/emptyscreen.png").is_file());
        assert!(root.join("font/teammeatfont16bold.fnt").is_file());
        assert!(root.join("font/teammeatfont20bold.fnt").is_file());
        assert!(root.join("font/teammeatex/teammeatex10.fnt").is_file());
    }
}
