//! Unified 3D World-Space Renderer — 1:1 Pixel-Exact Official Binding of Isaac: Repentance+ Replicas.
//!
//! Renders all 9 screens physically on one continuous `#CCBEBB` parchment sketchbook table
//! (`480x270` virtual pixels per cell) using exact `.anm2` coordinates, spritesheets, handwritten
//! art layers, and BMFont typography through the backend-agnostic `IsaacCanvas` trait.

use crate::anm2::{AnmFrame, OfficialAnm2Data};
use crate::camera3d::{WorldScreen, CELL_H, CELL_W};
use crate::canvas_draw::{FontKind, IsaacCanvas, SpriteRef};
use crate::character_unlocks::{
    build_character_unlocks, build_general_unlocks, matches_unlock_filter, CharUnlockFilter,
    ResolvedCharUnlock, UnlockDifficulty, UnlockIcon,
};
use crate::discovery::DiscoveredSave;
use crate::game_assets::{
    character_name_sprite, character_portrait_crop, fit_rect_aspect, pick_official_savedrawing,
    PxRect, REAL_POSTIT_MARKS,
};
use crate::isaac_theme::{
    BLOOD_BRIGHT, BLOOD_RED, GOLD_WAX, INK_MUTED, INK_SOFT, PURPLE_INK, TAINTED_MUTED, TEAR_BLUE,
};
use crate::metadata::GameMetadata;
use crate::parser::{CharacterMarks, Edition, LiveEvent, LiveEventKind, MarkKind, SaveData};
use crate::room_scanner::{
    ActiveCharacter, ItemVerdict, ModelInstallStatus, RoomScanResult, ScanStatus, ScannedItem,
    RECOMMENDED_VISION_MODELS,
};
use crate::unlock_guides::{
    achievement_how_to_unlock, bestiary_how_to_find, challenge_guide, character_locked_hint,
    item_how_to_get,
};
use chrono::{Local, TimeZone};
use eframe::egui::{Align2, Color32, Pos2, Rect, Vec2};
use std::path::PathBuf;

/// Exact base paper-table RGB from `emptyscreen.png` / `titlemenu.png` / `saveselectmenu.png`.
pub const TABLE_BASE_RGB: [f32; 3] = [204.0, 190.0, 187.0];
pub const TAINTED_TABLE_RGB: [f32; 3] = [44.0, 32.0, 32.0];

/// Exact official dark charcoal ink from `gamemenu.png` / `statsmenu.png` / `endingsmenu.png` (`#372B2D`).
const GAME_INK: Color32 = Color32::from_rgb(55, 43, 45);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchFilter {
    All,
    Unlocked,
    Locked,
    RepPlus,
}

impl AchFilter {
    pub fn next(self, has_rep_plus: bool) -> Self {
        match self {
            Self::All => Self::Unlocked,
            Self::Unlocked => Self::Locked,
            Self::Locked => {
                if has_rep_plus {
                    Self::RepPlus
                } else {
                    Self::All
                }
            }
            Self::RepPlus => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Unlocked => "UNLOCKED",
            Self::Locked => "LOCKED",
            Self::RepPlus => "REP+",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemFilter {
    All,
    Collected,
    Missing,
}

impl ItemFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Collected,
            Self::Collected => Self::Missing,
            Self::Missing => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Collected => "FOUND",
            Self::Missing => "MISSING",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeFilter {
    All,
    Done,
    Todo,
}

impl ChallengeFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Done,
            Self::Done => Self::Todo,
            Self::Todo => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Done => "DONE",
            Self::Todo => "TODO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BestiarySort {
    Book,
    Missing,
    Seen,
    Deaths,
    Kills,
}

impl BestiarySort {
    pub fn next(self) -> Self {
        match self {
            Self::Book => Self::Missing,
            Self::Missing => Self::Seen,
            Self::Seen => Self::Deaths,
            Self::Deaths => Self::Kills,
            Self::Kills => Self::Book,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Book => "BOOK",
            Self::Missing => "FALTA",
            Self::Seen => "SEEN",
            Self::Deaths => "DEATHS",
            Self::Kills => "KILLS",
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    GoScreen(WorldScreen),
    GoBack,
    ToggleSearch,
    SelectFileSlot(usize),
    FilePageDelta(i32),
    BrowseSave,
    RescanSaves,
    ToggleBackups,
    TogglePin,
    Export09R,
    MainMenuHover(usize),
    MainMenuActivate(usize),
    CharWheelSelect(usize),
    CharWheelDelta(i32),
    CharDiffDelta(i32),
    OpenCharUnlocks,
    CharUnlockSelect(usize),
    CharUnlockFilterSet(CharUnlockFilter),
    CharUnlockFilterCycle,
    CharUnlockPageDelta(i32),
    ToggleTainted,
    SecretFilterCycle,
    SecretSelect(usize),
    SecretDelta(i32),
    ItemFilterCycle,
    ItemSelect(usize),
    ItemPageSet(usize),
    ItemPageDelta(i32),
    ChallengeFilterCycle,
    ChallengeSelect(usize),
    ChallengeDelta(i32),
    BestiarySortCycle,
    BestiarySelect(usize),
    BestiaryPageDelta(i32),
    BestiaryGridMove(i32, i32),
    BestiaryToggleBosses,
    ScanCapture,
    ScanOpenImage,
    ScanSelect(usize),
    ScanClickItem(usize),
    ScanPageDelta(i32),
    ScanCycleModel,
    ScanRefreshOllama,
    ScanOpenOverlay,
    ScanCloseOverlay,
    ScanExpandFull,
    OnboardingOpen,
    OnboardingSelectModel(usize),
    OnboardingStartInstall,
    OnboardingDismiss,
}

#[derive(Debug, Clone)]
pub struct Hitbox {
    pub world_rect: Rect,
    pub wz: f32,
    pub action: UiAction,
    pub hover_action: Option<UiAction>,
    #[allow(dead_code)]
    pub tooltip: Option<String>,
    pub secondary_path: Option<PathBuf>,
}

/// Immutable read-only snapshot of app state needed to draw the entire 3D world canvas.
#[allow(dead_code)]
pub struct WorldSnapshot<'a> {
    pub active_screen: WorldScreen,
    pub time: f64,
    pub boil_frame: bool,
    pub cursor_bob: f32,

    pub saves: &'a [DiscoveredSave],
    pub active_path: Option<&'a PathBuf>,
    pub save: Option<&'a SaveData>,
    pub metadata: &'a GameMetadata,
    pub anm2: &'a OfficialAnm2Data,
    pub live_feed: &'a [LiveEvent],
    pub always_on_top: bool,
    pub show_backups: bool,
    pub search_open: bool,

    pub file_selected: usize,
    pub file_page: usize,
    pub file_lifts: [f32; 3],
    pub file_bright: [f32; 3],
    pub file_strip_hover: [f32; 2],
    pub file_strip_press: [f32; 2],

    pub main_menu_idx: usize,

    pub tainted_roster: bool,
    pub tainted_blend: f32,
    pub char_wheel_idx: usize,
    pub char_wheel_anim: f32,
    pub char_diff_idx: usize,
    pub char_unlock_filter: CharUnlockFilter,
    pub char_unlock_sel: usize,
    pub char_unlock_page: usize,

    pub achs_filter: AchFilter,
    pub achs_search: &'a str,
    pub secret_pos: usize,
    pub secret_anim: f32,
    pub secret_card_pop: f32,

    pub items_filter: ItemFilter,
    pub items_search: &'a str,
    pub items_page: usize,
    pub items_page_slide: f32,
    pub selected_item_id: Option<usize>,

    pub challenges_filter: ChallengeFilter,
    pub challenges_search: &'a str,
    pub challenge_sel: usize,
    pub challenge_scroll_y: f32,

    pub bestiary_sort: BestiarySort,
    pub bestiary_search: &'a str,
    pub bestiary_idx: usize,
    pub bestiary_page: usize,

    // Room Scanner state (100% offline Item & Character Advisor)
    pub scan_status: &'a ScanStatus,
    pub scan_result: Option<&'a RoomScanResult>,
    pub scan_has_image: bool,
    pub scan_selected: usize,
    pub scan_page: usize,
    pub scan_ollama_installed: bool,
    pub scan_ollama_online: bool,
    pub scan_model: &'a str,
    pub scan_global_hotkey: bool,
    pub scan_overlay_open: bool,
    pub onboarding_open: bool,
    pub onboarding_model_idx: usize,
    pub install_status: &'a ModelInstallStatus,

    pub hovered_world_pos: Option<Pos2>,
}

pub const MAIN_MENU_ITEMS: &[(WorldScreen, &str)] = &[
    (WorldScreen::WhoAmI, "NEW RUN"),
    (WorldScreen::Secrets, "SECRETS"),
    (WorldScreen::StuffIFound, "ITEMS"),
    (WorldScreen::Challenges, "CHALLENGES"),
    (WorldScreen::Bestiary, "BESTIARY"),
];

pub fn fmt_num(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

pub fn fmt_ts(ts: i64) -> String {
    if ts <= 0 {
        return "-".into();
    }
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%d/%m %H:%M").to_string())
        .unwrap_or_else(|| "-".into())
}

pub fn shortest_wrap_delta(cur: f32, target: f32, n: usize) -> f32 {
    if n <= 1 {
        return 0.0;
    }
    let nf = n as f32;
    let mut d = (target - cur) % nf;
    if d > nf * 0.5 {
        d -= nf;
    } else if d < -nf * 0.5 {
        d += nf;
    }
    d
}

#[allow(dead_code)]
pub fn event_ink_color(kind: LiveEventKind) -> Color32 {
    match kind {
        LiveEventKind::Achievement => GOLD_WAX,
        LiveEventKind::Item => TEAR_BLUE,
        LiveEventKind::Challenge => PURPLE_INK,
        LiveEventKind::Mark => BLOOD_RED,
        LiveEventKind::Stat | LiveEventKind::Sync => GAME_INK,
        LiveEventKind::Error => BLOOD_BRIGHT,
    }
}

pub fn edition_collectible_total(metadata: &GameMetadata, s: &SaveData) -> usize {
    let count = metadata
        .collectibles
        .keys()
        .filter(|&&id| id <= s.total_collectible_slots)
        .count();
    if count > 0 {
        count
    } else {
        s.total_collectible_slots
    }
}

#[allow(dead_code)]
pub fn current_save_drawing_name(s: &SaveData) -> &'static str {
    let any_beast = s
        .characters
        .iter()
        .any(|c| c.marks.iter().any(|(m, l)| m.kind == MarkKind::Beast && *l > 0));
    let any_mother = s
        .characters
        .iter()
        .any(|c| c.marks.iter().any(|(m, l)| m.kind == MarkKind::Mother && *l > 0));
    let any_mega = s.characters.iter().any(|c| {
        c.marks
            .iter()
            .any(|(m, l)| m.kind == MarkKind::MegaSatan && *l > 0)
    });
    pick_official_savedrawing(
        s.edition,
        s.unlocked_achievements.len(),
        s.total_achievements,
        s.total_marks_hard,
        s.stats.mom_kills,
        any_beast,
        any_mother,
        any_mega,
    )
}

pub fn roster_indices(s: &SaveData, tainted_roster: bool) -> Vec<usize> {
    s.characters
        .iter()
        .enumerate()
        .filter(|(_, c)| !s.edition.is_rep_or_plus() || c.tainted == tainted_roster)
        .map(|(i, _)| i)
        .collect()
}

/// Target vertical scroll offset for `challengemenu.anm2` so `challenge_sel` stays framed cleanly
/// inside `Paper1..Paper7` (last printed challenge is `#44 RED REDEMPTION`, Paper7 bottom = `y=1075`).
pub fn challenge_target_scroll(anm2: &OfficialAnm2Data, sel: usize) -> f32 {
    let clamped_sel = sel.min(43);
    let y = if let Some(fr) = anm2.challenges.titles.get(clamped_sel) {
        fr.y
    } else {
        73.0 + clamped_sel as f32 * 22.0
    };
    (y - 135.0).clamp(0.0, 816.0)
}

/// Master entry point: draws the entire visible 3D world canvas and returns interactive hitboxes.
pub fn render_world<C: IsaacCanvas>(c: &mut C, st: &WorldSnapshot<'_>) -> Vec<Hitbox> {
    let mut hits = Vec::new();
    let vp = c.vp();
    let tb = st.tainted_blend.clamp(0.0, 1.0);

    // 1. Continuous seamless table backdrop (`#CCBEBB` blending to Tainted dark crimson-charcoal)
    let bg_r = (TABLE_BASE_RGB[0] * (1.0 - tb) + TAINTED_TABLE_RGB[0] * tb) as u8;
    let bg_g = (TABLE_BASE_RGB[1] * (1.0 - tb) + TAINTED_TABLE_RGB[1] * tb) as u8;
    let bg_b = (TABLE_BASE_RGB[2] * (1.0 - tb) + TAINTED_TABLE_RGB[2] * tb) as u8;
    c.fill_screen(Color32::from_rgb(bg_r, bg_g, bg_b));

    // 2. Subtle deep-table interstitial doodles (`wz = -14.0` for 3D parallax during camera pans)
    paint_world_table_doodles(c, tb);

    // 3. Frustum-culled rendering of every visible screen on the 3D canvas!
    for screen in WorldScreen::ALL {
        if !vp.is_screen_visible(screen) {
            continue;
        }
        let interactive = screen == st.active_screen;
        match screen {
            WorldScreen::Title => render_title_screen(c, st, interactive, &mut hits),
            WorldScreen::FileSelect => render_file_select_screen(c, st, interactive, &mut hits),
            WorldScreen::MainMenu => render_main_menu_screen(c, st, interactive, &mut hits),
            WorldScreen::WhoAmI => render_who_am_i_screen(c, st, interactive, &mut hits),
            WorldScreen::CharacterUnlocks => render_char_unlocks_screen(c, st, interactive, &mut hits),
            WorldScreen::StuffIFound => render_collection_screen(c, st, interactive, &mut hits),
            WorldScreen::Secrets => render_secrets_screen(c, st, interactive, &mut hits),
            WorldScreen::Challenges => render_challenges_screen(c, st, interactive, &mut hits),
            WorldScreen::Bestiary => render_bestiary_screen(c, st, interactive, &mut hits),
            WorldScreen::RoomScanner => render_room_scanner_screen(c, st, interactive, &mut hits),
        }
    }

    // 4. On-demand authentic pixel-art Search Banner (drawn on active screen when search is open!)
    if st.search_open
        && !st.scan_overlay_open
        && matches!(
            st.active_screen,
            WorldScreen::StuffIFound
                | WorldScreen::Secrets
                | WorldScreen::Challenges
                | WorldScreen::Bestiary
        )
    {
        render_world_search_bar(c, st, &mut hits);
    }

    // 4b. Quick Room Scanner Overlay floating on top of ANY screen (dismiss with ESC / click outside!)
    if st.scan_overlay_open && !st.onboarding_open && st.active_screen != WorldScreen::RoomScanner {
        hits.clear();
        render_room_scanner_overlay(c, st, &mut hits);
    }

    // 4c. First-run / Model Installer Onboarding Modal (pixel-art parchment sheet!)
    if st.onboarding_open {
        hits.clear();
        render_onboarding_modal(c, st, &mut hits);
    }

    // 5. Ambient buzzing Isaac flies floating above the table (`wz = +14.0`)
    paint_world_flies(c, st.time);

    // 5. Authentic Isaac Menu Shadow (`menushadow.png`) & Vignette (`menuoverlay.png`)
    let sr = vp.screen_rect;
    let sh_alpha = (46.0 * (1.0 - tb) + 72.0 * tb) as u8;
    let sh_w = sr.width() * 0.56;
    let sh_h = sr.height() * 0.56;
    let sh_drift_x = (st.time as f32 * 0.35).sin() * sr.width() * 0.02;
    let sh_drift_y = (st.time as f32 * 0.25).cos() * sr.height() * 0.02;
    c.blit_screen_overlay(
        SpriteRef::MenuShadow,
        None,
        Rect::from_min_size(
            Pos2::new(
                sr.left() - sh_w * 0.08 + sh_drift_x,
                sr.bottom() - sh_h * 0.92 + sh_drift_y,
            ),
            Vec2::new(sh_w, sh_h),
        ),
        Color32::from_rgba_unmultiplied(255, 255, 255, sh_alpha),
    );

    let ov_tint = Color32::from_rgba_unmultiplied(
        (115.0 * (1.0 - tb) + 36.0 * tb) as u8,
        (92.0 * (1.0 - tb) + 12.0 * tb) as u8,
        (84.0 * (1.0 - tb) + 12.0 * tb) as u8,
        (98.0 * (1.0 - tb) + 175.0 * tb) as u8,
    );
    c.blit_screen_overlay(SpriteRef::MenuOverlay, None, sr, ov_tint);

    hits
}

/// Blit an exact `.anm2` `<Frame>` with exact pivot, scale, flip, rotation, and alpha.
fn blit_anm_frame<C: IsaacCanvas>(
    c: &mut C,
    sprite: SpriteRef,
    fr: &AnmFrame,
    origin: Pos2,
    wz: f32,
    alpha_mul: f32,
) {
    if !fr.visible {
        return;
    }
    let sx = fr.scale_x.abs() / 100.0;
    let sy = fr.scale_y.abs() / 100.0;
    let w = fr.crop.w * sx;
    let h = fr.crop.h * sy;
    if w <= 0.1 || h <= 0.1 {
        return;
    }
    let a = ((fr.alpha as f32) * alpha_mul).clamp(0.0, 255.0) as u8;
    if a == 0 {
        return;
    }
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, a);
    let rot_rad = fr.rotation_deg.to_radians();

    let rect = if rot_rad.abs() < 1e-4 {
        let (tl_x, tl_y, _, _) = fr.top_left_and_size();
        Rect::from_min_size(Pos2::new(origin.x + tl_x, origin.y + tl_y), Vec2::new(w, h))
    } else {
        let dx = w * 0.5 - fr.pivot_x * sx;
        let dy = h * 0.5 - fr.pivot_y * sy;
        let (sin, cos) = rot_rad.sin_cos();
        let cx = origin.x + fr.x + dx * cos - dy * sin;
        let cy = origin.y + fr.y + dx * sin + dy * cos;
        Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(w, h))
    };

    c.blit_world(sprite, Some(fr.crop), rect, wz, tint, fr.is_flipped_x(), rot_rad);
}

fn sheet_name_to_sprite(sheet: &str) -> Option<SpriteRef> {
    match sheet {
        "challengeph.png" => Some(SpriteRef::ChallengePh),
        "challengedoodles.png" => Some(SpriteRef::ChallengeDoodles),
        "sketch.png" => Some(SpriteRef::Sketch),
        "sketches.png" => Some(SpriteRef::Sketches),
        "sketches2.png" => Some(SpriteRef::Sketches2),
        "splashes.png" => Some(SpriteRef::Splashes),
        "seedwidget.png" => Some(SpriteRef::SeedWidget),
        _ => None,
    }
}

/// Subtle world-space doodles placed along seams between cells so 3D camera pans feel alive.
fn paint_world_table_doodles<C: IsaacCanvas>(c: &mut C, tainted_blend: f32) {
    let alpha = ((1.0 - tainted_blend) * 135.0) as u8;
    if alpha < 8 {
        return;
    }
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let doodles: &[(SpriteRef, PxRect, Pos2, Vec2)] = &[
        (
            SpriteRef::Sketches,
            PxRect::new(0.0, 0.0, 80.0, 80.0),
            Pos2::new(430.0, 210.0),
            Vec2::new(64.0, 64.0),
        ),
        (
            SpriteRef::Sketches2,
            PxRect::new(0.0, 0.0, 96.0, 80.0),
            Pos2::new(-54.0, 420.0),
            Vec2::new(72.0, 60.0),
        ),
        (
            SpriteRef::Sketches2,
            PxRect::new(112.0, 84.0, 128.0, 108.0),
            Pos2::new(430.0, 495.0),
            Vec2::new(82.0, 70.0),
        ),
        (
            SpriteRef::Sketches,
            PxRect::new(128.0, 0.0, 80.0, 80.0),
            Pos2::new(910.0, 505.0),
            Vec2::new(66.0, 66.0),
        ),
        (
            SpriteRef::Sketches2,
            PxRect::new(0.0, 176.0, 112.0, 80.0),
            Pos2::new(425.0, 1030.0),
            Vec2::new(80.0, 58.0),
        ),
        (
            SpriteRef::Splashes,
            PxRect::new(20.0, 370.0, 148.0, 148.0),
            Pos2::new(880.0, 770.0),
            Vec2::new(110.0, 110.0),
        ),
    ];
    for (sp, crop, pos, sz) in doodles {
        c.blit_world(
            sp.clone(),
            Some(*crop),
            Rect::from_min_size(*pos, *sz),
            -14.0,
            tint,
            false,
            0.0,
        );
    }
}

fn paint_world_flies<C: IsaacCanvas>(c: &mut C, time: f64) {
    let vp = c.vp();
    let cam = vp.cam_pos;
    let wing = ((time * 22.0) as u64) % 2;
    // Pixel-matched 4x-quantized `fly.png` (`48x40` -> `24x20` per frame) rendered at 1:1 world pixel density!
    let fly_crop = PxRect::new(0.0, wing as f32 * 20.0, 24.0, 20.0);
    let sh_crop = PxRect::new(24.0, wing as f32 * 20.0, 24.0, 20.0);
    let t = time as f32;

    let flies = [
        (
            Pos2::new(
                cam.x - 208.0 + (t * 0.9).sin() * 14.0 + (t * 2.3).cos() * 3.0,
                cam.y + 98.0 + (t * 1.4).cos() * 10.0,
            ),
            Vec2::new(24.0, 20.0),
        ),
        (
            Pos2::new(
                cam.x + 210.0 + (t * 0.75 + 2.0).cos() * 15.0,
                cam.y - 96.0 + (t * 1.15 + 1.0).sin() * 11.0,
            ),
            Vec2::new(21.0, 17.5),
        ),
    ];

    for (pos, sz) in flies {
        c.blit_world(
            SpriteRef::Fly,
            Some(sh_crop),
            Rect::from_center_size(pos + Vec2::new(4.0, 5.0), sz),
            4.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 115),
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::Fly,
            Some(fly_crop),
            Rect::from_center_size(pos, sz),
            14.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 232),
            false,
            0.0,
        );
    }
}

/// Subtle, hand-inked bottom-left `< ESC` cue (blends invisibly with table margin).
fn paint_back_cue<C: IsaacCanvas>(
    c: &mut C,
    o: Pos2,
    tainted: bool,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let r = Rect::from_min_size(Pos2::new(o.x + 8.0, o.y + 252.0), Vec2::new(42.0, 14.0));
    let col = if tainted { TAINTED_MUTED } else { INK_SOFT };
    c.blit_world(
        SpriteRef::SecretsComponents,
        Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
        Rect::from_min_size(Pos2::new(r.left(), r.top() + 1.5), Vec2::splat(11.0)),
        4.0,
        col,
        false,
        0.0,
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(r.left() + 13.0, r.center().y),
        4.0,
        Align2::LEFT_CENTER,
        "ESC",
        0.72,
        col,
        0.0,
        None,
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: r.expand(4.0),
            wz: 4.0,
            action: UiAction::GoBack,
            hover_action: None,
            tooltip: Some("Volver (ESC)".into()),
            secondary_path: None,
        });
    }
}

/// Subtle hand-inked text cue in the bottom-right margin (zero bulky buttons breaking official art!).
fn paint_margin_cue<C: IsaacCanvas>(
    c: &mut C,
    right_x: f32,
    y: f32,
    label: &str,
    col: Color32,
    interactive: bool,
    action: UiAction,
    tooltip: Option<&str>,
    hits: &mut Vec<Hitbox>,
) -> f32 {
    let w = c.measure_text(FontKind::HandSmall, label, 0.72).x.max(24.0);
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(right_x, y),
        4.0,
        Align2::RIGHT_CENTER,
        label,
        0.72,
        col,
        0.0,
        None,
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: Rect::from_min_size(Pos2::new(right_x - w - 4.0, y - 8.0), Vec2::new(w + 8.0, 16.0)),
            wz: 4.0,
            action,
            hover_action: None,
            tooltip: tooltip.map(str::to_string),
            secondary_path: None,
        });
    }
    right_x - w - 12.0
}

// =============================================================================
// 1. TITLE SCREEN `(0, 0)` — Exact 1:1 `titlemenu.anm2` + Nano Banana Custom Logo!
// =============================================================================
fn render_title_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::Title.origin();

    // Layer 0 (Background): Exact `titlemenu.png` `(0, 0, 480, 270)` at `(0, 0)`
    c.blit_world(
        SpriteRef::TitleMenu,
        Some(PxRect::new(0.0, 0.0, 480.0, 270.0)),
        Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H)),
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Layer 1 (Drawing): Exact 2-frame boiling Isaac-in-shaft `PRESS START` `(0/160, 384, 156, 160)` at `(153, 86)`
    let draw_crop = if st.boil_frame {
        PxRect::new(160.0, 384.0, 156.0, 160.0)
    } else {
        PxRect::new(0.0, 384.0, 156.0, 160.0)
    };
    c.blit_world(
        SpriteRef::TitleMenu,
        Some(draw_crop),
        Rect::from_min_size(Pos2::new(o.x + 153.0, o.y + 86.0), Vec2::new(156.0, 160.0)),
        2.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Layer 3 (LogoShadow): `pos=(230,0) piv=(230,6)` -> `(0, -6)` + gentle offset
    c.blit_world(
        SpriteRef::CustomLogo,
        Some(PxRect::new(0.0, 160.0, 480.0, 160.0)),
        Rect::from_min_size(Pos2::new(o.x, o.y + 2.0), Vec2::new(480.0, 160.0)),
        6.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Layer 2 (Logo): Nano Banana custom logo with exact `titlemenu.anm2` bobbing!
    let bob = (st.time as f32 * 3.2).sin() * 1.4;
    c.blit_world(
        SpriteRef::CustomLogo,
        Some(PxRect::new(0.0, 0.0, 480.0, 160.0)),
        Rect::from_min_size(Pos2::new(o.x, o.y - 2.0 + bob), Vec2::new(480.0, 160.0)),
        15.0,
        Color32::WHITE,
        false,
        0.0,
    );

    if interactive {
        hits.push(Hitbox {
            world_rect: Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H)),
            wz: 0.0,
            action: UiAction::GoScreen(WorldScreen::FileSelect),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }
}

// =============================================================================
// 2. FILE SELECT `(0, 270)` — Exact 1:1 `saveselectmenu.anm2`!
// =============================================================================
fn render_file_select_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::FileSelect.origin();

    // Layer 9 (Stain): `splashes.png` `(16, 368, 160, 144)` at `(305-16, 140-16) = (289, 124)` a=180
    c.blit_world(
        SpriteRef::Splashes,
        Some(PxRect::new(16.0, 368.0, 160.0, 144.0)),
        Rect::from_min_size(Pos2::new(o.x + 289.0, o.y + 124.0), Vec2::new(160.0, 144.0)),
        -6.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 180),
        false,
        0.0,
    );

    // Layer 4 (Title): `'FILE SELECT'` `(16, 0, 144, 32)` at `(181-16, 13-16)` -> `(165, 1)`
    c.blit_world(
        SpriteRef::SaveSelectMenu,
        Some(PxRect::new(16.0, 0.0, 144.0, 32.0)),
        Rect::from_min_size(Pos2::new(o.x + 165.0, o.y + 1.0), Vec2::new(144.0, 32.0)),
        2.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Layers 1, 2, 3 (`File1`, `File2`, `File3`) at exact `saveselectmenu.anm2` positions:
    // File1: pos=(94,104) piv=(80,80) => (14, 24), size 160x208
    // File2: pos=(252,104) piv=(80,80) => (172, 24), size 144x208
    // File3: pos=(390,100) piv=(80,80) => (310, 20), size 144x208
    let card_specs: [(PxRect, Pos2, Vec2, Pos2); 3] = [
        (
            PxRect::new(0.0, 272.0, 160.0, 208.0),
            Pos2::new(o.x + 14.0, o.y + 24.0),
            Vec2::new(160.0, 204.0),
            Pos2::new(o.x + 32.0, o.y + 30.0),
        ),
        (
            PxRect::new(160.0, 272.0, 144.0, 208.0),
            Pos2::new(o.x + 172.0, o.y + 24.0),
            Vec2::new(144.0, 204.0),
            Pos2::new(o.x + 179.0, o.y + 30.0),
        ),
        (
            PxRect::new(304.0, 272.0, 144.0, 208.0),
            Pos2::new(o.x + 310.0, o.y + 20.0),
            Vec2::new(144.0, 204.0),
            Pos2::new(o.x + 317.0, o.y + 26.0),
        ),
    ];

    let start = st.file_page * 3;
    let num_pages = ((st.saves.len() + 2) / 3).max(1);
    // True interior horizontal centers of each card inside `saveselectmenu.png` (excluding shadow/margin!)
    let card_inner_cx: [f32; 3] = [83.0, 69.0, 73.0];

    for i in 0..3 {
        let (crop, base_pos, card_sz, draw_pos) = card_specs[i];
        let lift = st.file_lifts[i]; // smoothly -10px when selected
        let bright = st.file_bright[i].clamp(0.70, 1.0);
        let shade = (bright * 255.0) as u8;
        let card_tint = Color32::from_rgb(shade, shade, shade);
        let wz = (-lift * 0.9).clamp(0.0, 10.0);

        let card_r = Rect::from_min_size(Pos2::new(base_pos.x, base_pos.y + lift), card_sz);
        let true_cx = card_r.left() + card_inner_cx[i];
        c.blit_world(
            SpriteRef::SaveSelectMenu,
            Some(crop),
            card_r,
            wz,
            card_tint,
            false,
            0.0,
        );

        let sv_opt = st.saves.get(start + i);
        let draw_r = Rect::from_min_size(
            Pos2::new(draw_pos.x, draw_pos.y + lift),
            Vec2::new(124.0, 122.0),
        );

        if let Some(sv) = sv_opt {
            let drawing_name = pick_official_savedrawing(
                sv.edition,
                sv.unlocked_count,
                sv.total_achievements,
                sv.marks_hard,
                if sv.unlocked_count > 10 { 2 } else { 0 },
                false,
                false,
                false,
            );
            let frame_crop =
                PxRect::new(if st.boil_frame { 128.0 } else { 0.0 }, 0.0, 128.0, 144.0);
            let fit_dr = fit_rect_aspect(draw_r, 128.0 / 144.0);
            c.blit_world(
                SpriteRef::SaveDrawing(drawing_name.to_string()),
                Some(frame_crop),
                fit_dr,
                wz + 0.5,
                card_tint,
                false,
                0.0,
            );

            // Edition & progress inked CLEANLY INSIDE the bottom of each card (below `FILE 1/2/3`, clear of bottom edge!)
            let is_active_loaded = st.active_path == Some(&sv.path);
            let info_col = if is_active_loaded {
                BLOOD_RED
            } else {
                Color32::from_rgb(
                    (GAME_INK.r() as f32 * bright) as u8,
                    (GAME_INK.g() as f32 * bright) as u8,
                    (GAME_INK.b() as f32 * bright) as u8,
                )
            };
            let card_meta_dy = [173.0_f32, 171.0, 173.0][i];
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(true_cx, card_r.top() + card_meta_dy),
                wz + 0.8,
                Align2::CENTER_CENTER,
                &format!(
                    "{} {}/{} - {}H",
                    sv.edition.short_tag(),
                    sv.unlocked_count,
                    sv.total_achievements,
                    sv.marks_hard
                ),
                0.58,
                info_col,
                0.0,
                Some(108.0),
            );

            if interactive {
                hits.push(Hitbox {
                    world_rect: card_r,
                    wz,
                    action: UiAction::SelectFileSlot(start + i),
                    hover_action: None,
                    tooltip: Some(format!(
                        "{} ({})\n{}/{} Secrets - {} Hard ({})\nClic izq: abrir - Clic der: carpeta",
                        sv.filename,
                        sv.edition.label(),
                        sv.unlocked_count,
                        sv.total_achievements,
                        sv.marks_hard,
                        sv.source
                    )),
                    secondary_path: Some(sv.path.clone()),
                });
            }
        } else {
            // Authentic empty slot cue centered inside the card's true parchment bounds
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(true_cx, card_r.top() + 82.0),
                wz + 1.0,
                Align2::CENTER_CENTER,
                "NEW FILE",
                0.76,
                INK_MUTED,
                0.0,
                Some(108.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(true_cx, card_r.top() + 104.0),
                wz + 1.0,
                Align2::CENTER_CENTER,
                "+ ABRIR .DAT",
                0.76,
                INK_SOFT,
                0.0,
                Some(108.0),
            );
            if interactive {
                hits.push(Hitbox {
                    world_rect: card_r,
                    wz,
                    action: UiAction::BrowseSave,
                    hover_action: None,
                    tooltip: Some("Abrir un archivo .dat manualmente".into()),
                    secondary_path: None,
                });
            }
        }
    }

    // Left/Right arrows if > 3 saves detected
    if num_pages > 1 {
        let la = Rect::from_center_size(Pos2::new(o.x + 8.0, o.y + 130.0), Vec2::splat(16.0));
        let ra = Rect::from_center_size(Pos2::new(o.x + 472.0, o.y + 130.0), Vec2::splat(16.0));
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
            la,
            4.0,
            if st.file_page > 0 { GAME_INK } else { INK_MUTED },
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
            ra,
            4.0,
            if st.file_page + 1 < num_pages {
                GAME_INK
            } else {
                INK_MUTED
            },
            false,
            0.0,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: la.expand(4.0),
                wz: 4.0,
                action: UiAction::FilePageDelta(-1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            hits.push(Hitbox {
                world_rect: ra.expand(4.0),
                wz: 4.0,
                action: UiAction::FilePageDelta(1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // Authentic hand-drawn ragged paper strips below the 3 save cards
    // Share the exact same hover lift/brightness/cursor + click press spring feel as the save cards!
    #[cfg(not(target_arch = "wasm32"))]
    let strips: [(&str, Rect, UiAction, bool); 2] = [
        (
            "RE-ESCANEAR",
            Rect::from_min_size(Pos2::new(o.x + 114.0, o.y + 240.0), Vec2::new(118.0, 23.0)),
            UiAction::RescanSaves,
            false,
        ),
        (
            if st.show_backups {
                "BACKUPS: ON"
            } else {
                "BACKUPS: OFF"
            },
            Rect::from_min_size(Pos2::new(o.x + 248.0, o.y + 240.0), Vec2::new(118.0, 23.0)),
            UiAction::ToggleBackups,
            st.show_backups,
        ),
    ];
    #[cfg(target_arch = "wasm32")]
    let strips: [(&str, Rect, UiAction, bool); 2] = [
        (
            "SUBIR .DAT",
            Rect::from_min_size(Pos2::new(o.x + 114.0, o.y + 240.0), Vec2::new(118.0, 23.0)),
            UiAction::BrowseSave,
            false,
        ),
        (
            "LIMPIAR SLOTS",
            Rect::from_min_size(Pos2::new(o.x + 248.0, o.y + 240.0), Vec2::new(118.0, 23.0)),
            UiAction::ToggleBackups,
            false,
        ),
    ];
    for (idx, (lbl, r, act, active)) in strips.into_iter().enumerate() {
        let hov = st.file_strip_hover[idx];
        let prs = st.file_strip_press[idx];
        paint_save_paper_strip(c, r, 2.0 + hov * 1.5, lbl, active, hov, prs, st.cursor_bob);
        if interactive {
            hits.push(Hitbox {
                world_rect: r.expand(2.0),
                wz: 2.5,
                action: act,
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 3. MAIN MENU `(0, 540)` — Exact 1:1 `gamemenu.anm2` Pinned Paper Menu!
// =============================================================================
fn render_main_menu_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::MainMenu.origin();

    // Layer 10 (Stain): `splashes.png` `(192,368,176,160)` at `(316-16, 13-16) = (300, -3)` a=200
    c.blit_world(
        SpriteRef::Splashes,
        Some(PxRect::new(192.0, 368.0, 176.0, 160.0)),
        Rect::from_min_size(Pos2::new(o.x + 300.0, o.y - 3.0), Vec2::new(176.0, 160.0)),
        -4.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 200),
        false,
        0.0,
    );

    // Layer 11 (Sketch): `sketches2.png` `(192,0,64,67)` at `(96-16, 112-16) = (80, 96)`
    c.blit_world(
        SpriteRef::Sketches2,
        Some(PxRect::new(192.0, 0.0, 64.0, 67.0)),
        Rect::from_min_size(Pos2::new(o.x + 80.0, o.y + 96.0), Vec2::new(64.0, 67.0)),
        -2.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Layer 0 (Main): Exact `gamemenu.png` pinned paper with 2 tacks, Isaac, chest, spider (480x270)
    c.blit_world(
        SpriteRef::GameMenu,
        Some(PxRect::new(0.0, 0.0, 480.0, 270.0)),
        Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H)),
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Exact 5 imposing menu rows matching `gamemenu.png` & `gamemenu.anm2` proportions (~20px chunky letters!)
    let cursor_coords: [(f32, f32); 5] = [
        (161.0, 67.0),
        (165.0, 100.0),
        (168.0, 134.0),
        (172.0, 168.0),
        (176.0, 202.0),
    ];
    let slant = -0.056_f32;

    for (idx, &(_target_scr, label)) in MAIN_MENU_ITEMS.iter().enumerate() {
        let (cx, cy) = cursor_coords[idx];
        let is_sel = idx == st.main_menu_idx;

        if is_sel {
            let cur_r = Rect::from_center_size(
                Pos2::new(o.x + cx + st.cursor_bob * 0.55, o.y + cy),
                Vec2::splat(32.0),
            );
            c.blit_world(
                SpriteRef::GameMenu,
                Some(PxRect::new(0.0, 304.0, 32.0, 32.0)),
                cur_r,
                4.0,
                Color32::WHITE,
                false,
                0.0,
            );
        }

        // Match official `gamemenu.png` bold imposing letter size (`scale = 1.04`);
        // proportionally condense long labels (e.g. `CHALLENGES`) so zero words truncate with `...`!
        let base_scale = 1.04_f32;
        let avail_w = 138.0_f32;
        let nat_w = c.measure_text(FontKind::HandMenu, label, base_scale).x;
        let eff_scale = if nat_w > avail_w {
            base_scale * (avail_w / nat_w)
        } else {
            base_scale
        };
        let txt_pos = Pos2::new(o.x + cx + 10.0, o.y + cy - 1.0);
        c.draw_text_world(
            FontKind::HandMenu,
            txt_pos,
            3.0,
            Align2::LEFT_CENTER,
            label,
            eff_scale,
            GAME_INK,
            slant,
            None,
        );

        if interactive {
            let row_r = Rect::from_min_size(
                Pos2::new(o.x + cx - 10.0, o.y + cy - 15.0),
                Vec2::new(162.0, 30.0),
            );
            hits.push(Hitbox {
                world_rect: row_r,
                wz: 3.0,
                action: UiAction::MainMenuActivate(idx),
                hover_action: Some(UiAction::MainMenuHover(idx)),
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // Layer 13 (ModsTab): Exact `SeedWidget.png` `(0, 2, 143, 82)` at `(334, 136)`!
    let slip_r = Rect::from_min_size(Pos2::new(o.x + 334.0, o.y + 136.0), Vec2::new(143.0, 82.0));
    c.blit_world(
        SpriteRef::SeedWidget,
        Some(PxRect::new(0.0, 2.0, 143.0, 82.0)),
        slip_r,
        3.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Live save status inked cleanly at exact `+11.2 deg` slant matching `SeedWidget.png`!
    let slip_rot = 0.195_f32;
    let slot_txt = st
        .saves
        .iter()
        .find(|d| st.active_path == Some(&d.path))
        .and_then(|d| d.slot)
        .map(|sl| format!("FILE {sl}"))
        .unwrap_or_else(|| "SAVE".into());
    let (ed_txt, live_txt) = if let Some(s) = st.save {
        (
            format!("{slot_txt} - {}", s.edition.short_tag()),
            format!("EN VIVO {}", fmt_ts(s.mtime)),
        )
    } else {
        ("SIN ARCHIVO".into(), "PULSA ESC".into())
    };

    // Centered strictly inside `SeedWidget.png`'s true interior safe box (100% hand-drawn pixel ink, no vector dots!)
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(slip_r.left() + 67.0, slip_r.top() + 24.0),
        4.0,
        Align2::CENTER_CENTER,
        &ed_txt,
        0.60,
        GAME_INK,
        slip_rot,
        Some(94.0),
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(slip_r.left() + 67.0, slip_r.top() + 42.0),
        4.0,
        Align2::CENTER_CENTER,
        &live_txt,
        0.58,
        if st.save.is_some() { GAME_INK } else { INK_SOFT },
        slip_rot,
        Some(102.0),
    );

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 4. WHO AM I `(480, 540)` — Exact 1:1 `charactermenu.anm2` + ALL Official Side Widgets!
// =============================================================================
fn render_who_am_i_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::WhoAmI.origin();
    let tb = st.tainted_blend.clamp(0.0, 1.0);
    let tainted = st.tainted_roster
        && st
            .save
            .map(|s| s.edition.is_rep_or_plus())
            .unwrap_or(false);

    // Background doodles (`charactermenubg.png`) in Normal mode
    if tb < 0.92 {
        let a = ((1.0 - tb) * 255.0) as u8;
        c.blit_world(
            SpriteRef::CharacterMenuBg,
            Some(PxRect::new(0.0, 0.0, 480.0, 270.0)),
            Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H)),
            -4.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, a),
            false,
            0.0,
        );
    }

    // Tainted torn closet holes (`background alt.png`) smoothly revealed!
    if tb > 0.02 {
        let a = (tb * 230.0) as u8;
        let c_alt = Color32::from_rgba_unmultiplied(255, 225, 220, a);
        c.blit_world(
            SpriteRef::BackgroundAlt,
            Some(PxRect::new(0.0, 0.0, 64.0, 128.0)),
            Rect::from_min_size(Pos2::new(o.x + 414.0, o.y + 42.0), Vec2::new(64.0, 128.0)),
            -3.0,
            c_alt,
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::BackgroundAlt,
            Some(PxRect::new(0.0, 128.0, 88.0, 96.0)),
            Rect::from_min_size(Pos2::new(o.x + 2.0, o.y + 168.0), Vec2::new(88.0, 96.0)),
            -3.0,
            c_alt,
            false,
            0.0,
        );
    }

    // Exact `"WHO AM I ?"` Sheet (`charactermenu.png` or `charactermenualt.png` `(0,0,480,270)`)
    let sheet_sprite = if tainted {
        SpriteRef::CharacterMenuAlt
    } else {
        SpriteRef::CharacterMenu
    };
    c.blit_world(
        sheet_sprite.clone(),
        Some(PxRect::new(0.0, 0.0, 480.0, 270.0)),
        Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H)),
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Exact top thumbtack pin (`charactermenubg.anm2` Layer 2 at `(220, 7)`)
    c.blit_world(
        SpriteRef::CharacterMenuBg,
        Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
        Rect::from_min_size(Pos2::new(o.x + 220.0, o.y + 7.0), Vec2::splat(32.0)),
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );

    let Some(s) = st.save else {
        paint_back_cue(c, o, tainted, interactive, hits);
        return;
    };
    let roster = roster_indices(s, tainted);
    if roster.is_empty() {
        paint_back_cue(c, o, tainted, interactive, hits);
        return;
    }
    let active_pos = st.char_wheel_idx.min(roster.len() - 1);
    let ch = &s.characters[roster[active_pos]];

    // --- CENTER: Exact 1:1 Official Binding of Isaac 3D-Perspective Circular Character Wheel! ---
    // True 3D perspective ring spreads the front characters cleanly apart (zero crowding!) while
    // smoothly tucking side & back characters inside the `WHO AM I ?` sheet (`x = 135..345`).
    let wheel_cx = o.x + 240.0;
    let wheel_cy = o.y + 115.0;
    let ring_r = 132.0_f32;
    let wheel_ry = 16.0_f32;
    let n_f = roster.len().max(1) as f32;

    let mut draw_order: Vec<(usize, f32, f32)> = (0..roster.len())
        .map(|pos| {
            let d = shortest_wrap_delta(st.char_wheel_anim, pos as f32, roster.len());
            let theta = d * (std::f32::consts::TAU / n_f);
            (pos, theta, theta.cos())
        })
        .collect();
    // Strictly back-to-front painter's order (`cos(theta) = -1` back -> `+1` front!)
    draw_order.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    for (pos, theta, cos_t) in draw_order {
        let char_rec = &s.characters[roster[pos]];
        let depth_t = (cos_t + 1.0) * 0.5; // 0.0 (far back) .. 1.0 (front center)
        // Perspective projection: front = 1.00x (48px), sides = 0.61x, far back = 0.44x!
        let persp = 0.88 / (1.44 - 0.56 * cos_t);
        let px = wheel_cx + theta.sin() * ring_r * persp;
        let py = wheel_cy - (1.0 - cos_t) * wheel_ry;

        let p_sz = 48.0 * persp.clamp(0.42, 1.0);
        let alpha = if pos == active_pos && depth_t > 0.96 {
            255u8
        } else {
            ((0.32 + 0.68 * depth_t.powf(0.85)) * 255.0).clamp(72.0, 255.0) as u8
        };
        let shade = (186.0 + 69.0 * depth_t) as u8;
        let wz = 1.0 + depth_t * 6.0;
        let p_rect = Rect::from_center_size(Pos2::new(px, py), Vec2::splat(p_sz));

        c.blit_world(
            sheet_sprite.clone(),
            Some(character_portrait_crop(char_rec.id)),
            p_rect,
            wz,
            Color32::from_rgba_unmultiplied(shade, shade, shade, alpha),
            false,
            0.0,
        );

        // Front-arc portraits are clickable: side characters spin wheel, centered character opens Unlocks!
        if interactive && depth_t > 0.42 {
            hits.push(Hitbox {
                world_rect: p_rect,
                wz,
                action: if pos == active_pos {
                    UiAction::OpenCharUnlocks
                } else {
                    UiAction::CharWheelSelect(pos)
                },
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // Exact official Left/Right arrows (`charactermenu.anm2` Layer 1 & 2 at `(157, 140)` & `(291, 140)`)
    let l_arr = Rect::from_min_size(Pos2::new(o.x + 157.0, o.y + 140.0), Vec2::new(32.0, 16.0));
    let r_arr = Rect::from_min_size(Pos2::new(o.x + 291.0, o.y + 140.0), Vec2::new(32.0, 16.0));
    c.blit_world(
        sheet_sprite.clone(),
        Some(PxRect::new(0.0, 272.0, 32.0, 16.0)),
        l_arr,
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        sheet_sprite.clone(),
        Some(PxRect::new(32.0, 272.0, 32.0, 16.0)),
        r_arr,
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: l_arr.expand(6.0),
            wz: 4.0,
            action: UiAction::CharWheelDelta(-1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
        hits.push(Hitbox {
            world_rect: r_arr.expand(6.0),
            wz: 4.0,
            action: UiAction::CharWheelDelta(1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // EXACT 1:1 Official `.anm2` Character Name + Life/Speed/Power Icons & Tally Bars + Starting Item(s)!
    let base_id = if ch.id >= 17 { ch.id - 17 } else { ch.id };
    let anm_map = if tainted {
        &st.anm2.char_tainted
    } else {
        &st.anm2.char_normal
    };
    if let Some(layout) = anm_map.get(&base_id) {
        if let Some(ref f) = layout.name {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.life_icon {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.life_stat {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.speed_icon {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.speed_stat {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.power_icon {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        if let Some(ref f) = layout.power_stat {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
        for (_, f) in &layout.extras {
            blit_anm_frame(c, sheet_sprite.clone(), f, o, 4.0, 1.0);
        }
    } else {
        // Fallback if `.anm2` missing
        let (name_crop, nx, ny) = character_name_sprite(ch.id, ch.tainted);
        c.blit_world(
            sheet_sprite,
            Some(name_crop),
            Rect::from_min_size(Pos2::new(o.x + nx, o.y + ny), Vec2::new(name_crop.w, name_crop.h)),
            4.0,
            Color32::WHITE,
            false,
            0.0,
        );
    }

    // --- TOP-LEFT: Exact 96x96 `completion_widget.png` Post-It Note (click opens Unlocks!) ---
    let postit_r = Rect::from_min_size(Pos2::new(o.x + 14.0, o.y + 18.0), Vec2::splat(96.0));
    paint_world_postit(c, postit_r, 8.0, ch, s.edition, false, hits);
    if interactive {
        hits.push(Hitbox {
            world_rect: postit_r,
            wz: 8.5,
            action: UiAction::OpenCharUnlocks,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // --- BOTTOM-LEFT: Exact Official `winstreakwidget.png` (just like in-game Character Select!) ---
    let ws_r = Rect::from_min_size(Pos2::new(o.x + 8.0, o.y + 162.0), Vec2::new(112.0, 80.5));
    paint_world_winstreak(c, ws_r, 5.0, s.stats.win_streak);

    // --- TOP-RIGHT: Exact Official `difficultywidget.anm2` (`NORMAL / HARD / GREED`) ---
    let diff_origin = Pos2::new(o.x + 354.0, o.y + 10.0);
    paint_world_difficulty_widget(c, diff_origin, 4.0, ch, tainted, st.char_diff_idx);
    if interactive {
        hits.push(Hitbox {
            world_rect: Rect::from_min_size(diff_origin, Vec2::new(120.0, 96.0)),
            wz: 4.8,
            action: UiAction::CharDiffDelta(1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // --- MIDDLE-RIGHT: Exact Official `[E]` `pageswapwidget.png` (Normal <-> Tainted) ---
    if s.edition.is_rep_or_plus() {
        let sw_r = Rect::from_min_size(Pos2::new(o.x + 382.0, o.y + 112.0), Vec2::new(64.0, 48.0));
        paint_world_pageswap(c, sw_r, 6.0, tainted);
        if interactive {
            hits.push(Hitbox {
                world_rect: sw_r.expand(6.0),
                wz: 6.0,
                action: UiAction::ToggleTainted,
                hover_action: None,
                tooltip: Some("Alternar personajes Normales / Tainted (E)".into()),
                secondary_path: None,
            });
        }
    }

    // --- BOTTOM-RIGHT: Exact Official `seedwidget.png` inked with Completion Summary OR Locked Unlock Guide! ---
    let slip_r = Rect::from_min_size(Pos2::new(o.x + 336.0, o.y + 174.0), Vec2::new(140.0, 80.0));
    c.blit_world(
        SpriteRef::SeedWidget,
        Some(PxRect::new(0.0, 2.0, 143.0, 82.0)),
        slip_r,
        4.0,
        if tainted {
            Color32::from_rgb(205, 178, 174)
        } else {
            Color32::WHITE
        },
        false,
        0.0,
    );
    let del_lvl = ch
        .marks
        .iter()
        .find(|(m, _)| m.kind == MarkKind::Delirium)
        .map(|(_, l)| *l)
        .unwrap_or(0);
    let slip_rot = 0.195_f32;
    if let Some(lock_hint) = character_locked_hint(ch.id, s, st.metadata) {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(slip_r.left() + 67.0, slip_r.top() + 18.0),
            5.0,
            Align2::CENTER_CENTER,
            "BLOQUEADO",
            0.56,
            BLOOD_RED,
            slip_rot,
            Some(92.0),
        );
        // Word-wrap unlock hint across up to 3 tilted lines strictly inside `SeedWidget`'s cream paper!
        let wrapped = wrap_short_lines(c, FontKind::HandSmall, &lock_hint, 0.44, 92.0, 3);
        let start_y = match wrapped.len() {
            1 => 39.0,
            2 => 34.0,
            _ => 30.0,
        };
        let line_step = 10.5_f32;
        let (sin_r, cos_r) = slip_rot.sin_cos();
        for (li, line) in wrapped.iter().enumerate() {
            let dy = li as f32 * line_step;
            let px = slip_r.left() + 66.0 - dy * sin_r;
            let py = slip_r.top() + start_y + dy * cos_r;
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(px, py),
                5.0,
                Align2::CENTER_CENTER,
                line,
                0.44,
                GAME_INK,
                slip_rot,
                Some(94.0),
            );
        }
    } else {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(slip_r.left() + 66.0, slip_r.top() + 24.0),
            5.0,
            Align2::CENTER_CENTER,
            &format!("{}/{} HARD", ch.hard_done, ch.possible),
            0.62,
            if ch.all_hard { GOLD_WAX } else { BLOOD_RED },
            slip_rot,
            Some(92.0),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(slip_r.left() + 66.0, slip_r.top() + 41.0),
            5.0,
            Align2::CENTER_CENTER,
            &format!(
                "{}/{} NORM - {}",
                ch.normal_done,
                ch.possible,
                match del_lvl {
                    2 => "DEL: HARD",
                    1 => "DEL: NORM",
                    _ => "DEL: NO",
                }
            ),
            0.60,
            GAME_INK,
            slip_rot,
            Some(92.0),
        );
    }

    if interactive {
        hits.push(Hitbox {
            world_rect: slip_r,
            wz: 5.5,
            action: UiAction::OpenCharUnlocks,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    paint_margin_cue(
        c,
        o.x + 472.0,
        o.y + 259.0,
        "[ENTER] UNLOCKS",
        if tainted { TAINTED_MUTED } else { BLOOD_RED },
        interactive,
        UiAction::OpenCharUnlocks,
        None,
        hits,
    );

    paint_back_cue(c, o, tainted, interactive, hits);
}

// =============================================================================
// 4B. CHARACTER UNLOCKS `(480, 270)` — Original Official-Style Character Dossier!
// =============================================================================
fn render_char_unlocks_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::CharacterUnlocks.origin();
    let tb = st.tainted_blend.clamp(0.0, 1.0);
    let tainted = st.tainted_roster
        && st
            .save
            .map(|s| s.edition.is_rep_or_plus())
            .unwrap_or(false);

    // Subtle sketchbook background doodles (normal) or Tainted torn closet walls!
    if tb < 0.92 {
        let a = ((1.0 - tb) * 185.0) as u8;
        c.blit_world(
            SpriteRef::Splashes,
            Some(PxRect::new(208.0, 372.0, 96.0, 122.0)),
            Rect::from_min_size(Pos2::new(o.x + 388.0, o.y + 150.0), Vec2::new(96.0, 122.0)),
            -6.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, a),
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::Sketches,
            Some(PxRect::new(128.0, 0.0, 80.0, 80.0)),
            Rect::from_min_size(Pos2::new(o.x + 2.0, o.y + 100.0), Vec2::new(72.0, 72.0)),
            -5.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, a),
            false,
            0.0,
        );
    }
    if tb > 0.02 {
        let a = (tb * 230.0) as u8;
        let c_alt = Color32::from_rgba_unmultiplied(255, 225, 220, a);
        c.blit_world(
            SpriteRef::BackgroundAlt,
            Some(PxRect::new(0.0, 0.0, 64.0, 128.0)),
            Rect::from_min_size(Pos2::new(o.x + 416.0, o.y + 42.0), Vec2::new(64.0, 128.0)),
            -3.0,
            c_alt,
            false,
            0.0,
        );
    }

    let Some(s) = st.save else {
        paint_back_cue(c, o, tainted, interactive, hits);
        return;
    };
    let roster = roster_indices(s, tainted);
    if roster.is_empty() {
        paint_back_cue(c, o, tainted, interactive, hits);
        return;
    }
    let active_pos = st.char_wheel_idx.min(roster.len() - 1);
    let ch = &s.characters[roster[active_pos]];

    let is_general_tab = st.char_unlock_filter == CharUnlockFilter::General;
    let all_unlocks = if is_general_tab {
        build_general_unlocks(s, st.metadata)
    } else {
        build_character_unlocks(ch, s, st.metadata)
    };
    let total_unlocks = all_unlocks.len();
    let unlocked_count = all_unlocks.iter().filter(|u| u.unlocked).count();
    let missing_count = total_unlocks.saturating_sub(unlocked_count);

    let filtered: Vec<&ResolvedCharUnlock> = all_unlocks
        .iter()
        .filter(|u| matches_unlock_filter(u, st.char_unlock_filter))
        .collect();
    let per_page = if is_general_tab { 14usize } else { filtered.len().max(1) };
    let num_pages = ((filtered.len() + per_page - 1) / per_page).max(1);
    let page = if is_general_tab {
        st.char_unlock_page.min(num_pages - 1)
    } else {
        0
    };
    let page_start = page * per_page;
    let visible: &[&ResolvedCharUnlock] = if filtered.is_empty() {
        &[]
    } else {
        &filtered[page_start..(page_start + per_page).min(filtered.len())]
    };
    let sel_idx = if visible.is_empty() {
        0
    } else {
        st.char_unlock_sel.min(visible.len() - 1)
    };

    let paper_tint = if tainted {
        Color32::from_rgb(212, 186, 182)
    } else {
        Color32::WHITE
    };

    // =========================================================================
    // LEFT COLUMN (`x = 10..126`): Post-It + Character Portrait/Switcher + Progress Slip
    // =========================================================================
    let left_cx = o.x + 68.0;
    let postit_r = Rect::from_min_size(Pos2::new(o.x + 20.0, o.y + 8.0), Vec2::splat(96.0));
    paint_world_postit_clickable(
        c,
        postit_r,
        6.0,
        ch,
        visible,
        interactive,
        hits,
    );

    // Character Portrait (`44x44`) flanked by `<` and `>` quick-switch arrows!
    let sheet_sprite = if tainted {
        SpriteRef::CharacterMenuAlt
    } else {
        SpriteRef::CharacterMenu
    };
    let portrait_c = Pos2::new(left_cx, o.y + 132.0);
    let port_r = Rect::from_center_size(portrait_c, Vec2::splat(44.0));
    c.blit_world(
        sheet_sprite.clone(),
        Some(character_portrait_crop(ch.id)),
        port_r,
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );

    let arrow_col = if tainted { TAINTED_MUTED } else { GAME_INK };
    let la_r = Rect::from_center_size(Pos2::new(left_cx - 38.0, o.y + 132.0), Vec2::splat(16.0));
    let ra_r = Rect::from_center_size(Pos2::new(left_cx + 38.0, o.y + 132.0), Vec2::splat(16.0));
    c.blit_world(
        SpriteRef::SecretsComponents,
        Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
        la_r,
        4.5,
        arrow_col,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::SecretsComponents,
        Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
        ra_r,
        4.5,
        arrow_col,
        false,
        0.0,
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: la_r.expand(5.0),
            wz: 4.5,
            action: UiAction::CharWheelDelta(-1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
        hits.push(Hitbox {
            world_rect: ra_r.expand(5.0),
            wz: 4.5,
            action: UiAction::CharWheelDelta(1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // Character Name cleanly centered under portrait (no redundant NORMAL/TAINTED subtitle!)
    let clean_name = ch
        .name
        .strip_prefix("Tainted ")
        .unwrap_or(ch.name)
        .to_uppercase();
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(left_cx, o.y + 165.0),
        4.0,
        Align2::CENTER_CENTER,
        &clean_name,
        0.72,
        if tainted { Color32::from_rgb(232, 212, 206) } else { GAME_INK },
        0.0,
        Some(108.0),
    );

    // Bottom-Left tilted `SeedWidget.png` progress slip (`112x64`, exact 1.75 native aspect!)
    let slip_r = Rect::from_min_size(Pos2::new(o.x + 12.0, o.y + 186.0), Vec2::new(112.0, 64.0));
    c.blit_world(
        SpriteRef::SeedWidget,
        Some(PxRect::new(0.0, 2.0, 143.0, 82.0)),
        slip_r,
        3.0,
        paper_tint,
        false,
        0.0,
    );
    let slip_rot = 0.195_f32;
    let headline = if missing_count == 0 {
        "ALL DONE!".to_string()
    } else {
        format!("{missing_count} FALTAN")
    };
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(slip_r.left() + 53.0, slip_r.top() + 19.0),
        4.0,
        Align2::CENTER_CENTER,
        &headline,
        0.52,
        if missing_count == 0 { GAME_INK } else { BLOOD_RED },
        slip_rot,
        Some(76.0),
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(slip_r.left() + 53.0, slip_r.top() + 33.0),
        4.0,
        Align2::CENTER_CENTER,
        &if is_general_tab {
            format!("{unlocked_count}/{total_unlocks} GRAL")
        } else {
            format!("{unlocked_count}/{total_unlocks} UNLOCKS")
        },
        0.52,
        GAME_INK,
        slip_rot,
        Some(76.0),
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: slip_r,
            wz: 4.5,
            action: UiAction::CharUnlockFilterSet(if st.char_unlock_filter == CharUnlockFilter::Missing {
                CharUnlockFilter::All
            } else {
                CharUnlockFilter::Missing
            }),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // =========================================================================
    // RIGHT TOP (`x = 136..464, y = 5..193`): FULL Intact `endingsmenupaper.png` Checklist!
    // Crop `(4, 4, 404, 232)` -> native aspect `1.741` -> `328 x 188` (`1.745`, 0.2% exact!)
    // =========================================================================
    let sheet_r = Rect::from_min_size(Pos2::new(o.x + 136.0, o.y + 5.0), Vec2::new(328.0, 188.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        sheet_r,
        1.0,
        paper_tint,
        false,
        0.0,
    );
    // Authentic thumbtack pin at top center of checklist sheet
    c.blit_world(
        SpriteRef::CharacterMenuBg,
        Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
        Rect::from_min_size(Pos2::new(o.x + 286.0, o.y - 5.0), Vec2::splat(24.0)),
        5.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Header inside parchment: Title (left) + 5 Filter Tabs (right)
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(o.x + 148.0, o.y + 24.0),
        3.0,
        Align2::LEFT_CENTER,
        if is_general_tab {
            "GENERALES"
        } else if tainted {
            "TAINTED"
        } else {
            "PERSONAJE"
        },
        0.54,
        if is_general_tab {
            GOLD_WAX
        } else if tainted {
            BLOOD_RED
        } else {
            GAME_INK
        },
        0.0,
        Some(94.0),
    );

    let filter_tabs = [
        (CharUnlockFilter::All, "ALL", o.x + 258.0),
        (CharUnlockFilter::Missing, "FALTA", o.x + 300.0),
        (CharUnlockFilter::Hard, "HARD", o.x + 344.0),
        (CharUnlockFilter::Greed, "GREED", o.x + 388.0),
        (CharUnlockFilter::General, "GRAL", o.x + 434.0),
    ];
    for &(flt, lbl, cx) in &filter_tabs {
        let is_active = st.char_unlock_filter == flt;
        let col = if is_active { BLOOD_RED } else { INK_SOFT };
        let tw = c.measure_text(FontKind::HandSmall, lbl, 0.54).x;
        if is_active {
            c.blit_world(
                SpriteRef::StatsMenu,
                Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                Rect::from_center_size(Pos2::new(cx - tw * 0.5 - 5.0, o.y + 24.0), Vec2::splat(8.0)),
                3.5,
                BLOOD_RED,
                false,
                0.0,
            );
        }
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(cx, o.y + 24.0),
            3.0,
            Align2::CENTER_CENTER,
            lbl,
            0.54,
            col,
            0.0,
            None,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: Rect::from_center_size(Pos2::new(cx, o.y + 24.0), Vec2::new(38.0, 15.0)),
                wz: 4.0,
                action: UiAction::CharUnlockFilterSet(flt),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // Hand-inked divider line strictly inside sheet
    c.draw_line_world(
        Pos2::new(o.x + 148.0, o.y + 34.0),
        Pos2::new(o.x + 450.0, o.y + 34.0),
        2.5,
        1.0,
        Color32::from_rgba_unmultiplied(55, 43, 45, 110),
    );

    if visible.is_empty() {
        let empty_msg = match st.char_unlock_filter {
            CharUnlockFilter::Missing => "TODO DESBLOQUEADO CON ESTE PERSONAJE!",
            _ => "SIN DESBLOQUEABLES EN ESTE FILTRO",
        };
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(o.x + 298.0, o.y + 102.0),
            3.0,
            Align2::CENTER_CENTER,
            empty_msg,
            0.60,
            GAME_INK,
            0.0,
            Some(288.0),
        );
    } else if !tainted || is_general_tab {
        // NORMAL CHARACTER OR GENERAL UNLOCKS: Condensed 2-column checklist cleanly inside parchment!
        let cols = 2usize;
        let rows_per_col = if is_general_tab {
            7
        } else {
            (visible.len() + 1) / cols
        };
        let col_w = 148.0_f32;
        let row_h = 16.0_f32;
        let start_x = o.x + 148.0;
        let start_y = o.y + 40.0;

        for (i, u) in visible.iter().enumerate() {
            let col_i = i / rows_per_col.max(1);
            let row_i = i % rows_per_col.max(1);
            let rx = start_x + col_i as f32 * (col_w + 6.0);
            let ry = start_y + row_i as f32 * row_h;
            let row_r = Rect::from_min_size(Pos2::new(rx, ry), Vec2::new(col_w, row_h - 1.5));
            let is_sel = i == sel_idx;

            if is_sel {
                c.draw_rect_filled_world(
                    row_r.expand2(Vec2::new(2.0, 0.5)),
                    2.0,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 28),
                );
                c.blit_world(
                    SpriteRef::StatsMenu,
                    Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                    Rect::from_center_size(Pos2::new(rx + 2.0, row_r.center().y), Vec2::splat(8.0)),
                    3.8,
                    GAME_INK,
                    false,
                    0.0,
                );
            }

            // Boss / Mode mini icon (`11x11`)
            paint_unlock_mini_icon(
                c,
                Pos2::new(rx + 12.0, row_r.center().y),
                3.0,
                u.icon,
                u.unlocked,
                u.difficulty,
            );

            // Reward name (bold dark ink if missing, muted + hand-drawn strikeout if unlocked!)
            let name_col = if u.unlocked {
                Color32::from_rgba_unmultiplied(55, 43, 45, 135)
            } else {
                GAME_INK
            };
            let upper_name = u.reward_name.to_uppercase();
            let drawn_r = c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(rx + 20.0, row_r.center().y),
                3.0,
                Align2::LEFT_CENTER,
                &upper_name,
                0.56,
                name_col,
                0.0,
                Some(92.0),
            );
            if u.unlocked {
                c.draw_line_world(
                    Pos2::new(rx + 19.0, row_r.center().y),
                    Pos2::new((drawn_r.right() + 2.0).min(rx + 112.0), row_r.center().y),
                    3.4,
                    0.9,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 145),
                );
            }

            // Right-aligned status / difficulty tag
            let (tag_txt, tag_col) = unlock_tag_style(u);
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(rx + col_w - 2.0, row_r.center().y),
                3.0,
                Align2::RIGHT_CENTER,
                tag_txt,
                0.52,
                tag_col,
                0.0,
                Some(32.0),
            );

            if interactive {
                hits.push(Hitbox {
                    world_rect: row_r,
                    wz: 3.5,
                    action: UiAction::CharUnlockSelect(i),
                    hover_action: Some(UiAction::CharUnlockSelect(i)),
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }

        // Clean centered `< PAG X / Y >` pager inside bottom of sheet for GENERAL unlocks!
        if is_general_tab && num_pages > 1 {
            let py = o.y + 165.0;
            let pcx = o.x + 298.0;
            let la = Rect::from_center_size(Pos2::new(pcx - 42.0, py), Vec2::splat(13.0));
            let ra = Rect::from_center_size(Pos2::new(pcx + 42.0, py), Vec2::splat(13.0));
            c.blit_world(
                SpriteRef::SecretsComponents,
                Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
                la,
                4.0,
                GAME_INK,
                false,
                0.0,
            );
            c.blit_world(
                SpriteRef::SecretsComponents,
                Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
                ra,
                4.0,
                GAME_INK,
                false,
                0.0,
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(pcx, py),
                4.0,
                Align2::CENTER_CENTER,
                &format!("PAG {} / {}", page + 1, num_pages),
                0.60,
                INK_SOFT,
                0.0,
                Some(66.0),
            );
            if interactive {
                hits.push(Hitbox {
                    world_rect: la.expand(5.0),
                    wz: 4.2,
                    action: UiAction::CharUnlockPageDelta(-1),
                    hover_action: None,
                    tooltip: None,
                    secondary_path: None,
                });
                hits.push(Hitbox {
                    world_rect: ra.expand(5.0),
                    wz: 4.2,
                    action: UiAction::CharUnlockPageDelta(1),
                    hover_action: None,
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }
    } else {
        // TAINTED CHARACTER: Spacious 1-column × 7-row checklist cleanly inside `y = 42..168`!
        let row_h = 18.0_f32;
        let start_x = o.x + 150.0;
        let start_y = o.y + 42.0;
        let row_w = 298.0_f32;

        for (i, u) in visible.iter().enumerate() {
            let ry = start_y + i as f32 * row_h;
            let row_r = Rect::from_min_size(Pos2::new(start_x, ry), Vec2::new(row_w, row_h - 1.5));
            let is_sel = i == sel_idx;

            if is_sel {
                c.draw_rect_filled_world(
                    row_r.expand2(Vec2::new(2.0, 0.5)),
                    2.0,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 32),
                );
                c.blit_world(
                    SpriteRef::StatsMenu,
                    Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                    Rect::from_center_size(Pos2::new(start_x + 2.0, row_r.center().y), Vec2::splat(9.0)),
                    3.8,
                    BLOOD_RED,
                    false,
                    0.0,
                );
            }

            paint_unlock_mini_icon(
                c,
                Pos2::new(start_x + 14.0, row_r.center().y),
                3.0,
                u.icon,
                u.unlocked,
                u.difficulty,
            );

            // Boss / Cluster column (e.g. `4 JEFES 2/4`, `RUSH+HUSH 1/2`, `THE BEAST`)
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + 24.0, row_r.center().y),
                3.0,
                Align2::LEFT_CENTER,
                &u.short_boss,
                0.60,
                if u.unlocked { INK_MUTED } else { INK_SOFT },
                0.0,
                Some(86.0),
            );

            // Reward name
            let name_col = if u.unlocked {
                Color32::from_rgba_unmultiplied(55, 43, 45, 135)
            } else {
                GAME_INK
            };
            let upper_name = u.reward_name.to_uppercase();
            let drawn_r = c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + 114.0, row_r.center().y),
                3.0,
                Align2::LEFT_CENTER,
                &upper_name,
                0.64,
                name_col,
                0.0,
                Some(148.0),
            );
            if u.unlocked {
                c.draw_line_world(
                    Pos2::new(start_x + 113.0, row_r.center().y),
                    Pos2::new((drawn_r.right() + 2.0).min(start_x + 262.0), row_r.center().y),
                    3.4,
                    0.9,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 145),
                );
            }

            let (tag_txt, tag_col) = unlock_tag_style(u);
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + row_w - 2.0, row_r.center().y),
                3.0,
                Align2::RIGHT_CENTER,
                tag_txt,
                0.56,
                tag_col,
                0.0,
                Some(36.0),
            );

            if interactive {
                hits.push(Hitbox {
                    world_rect: row_r,
                    wz: 3.5,
                    action: UiAction::CharUnlockSelect(i),
                    hover_action: Some(UiAction::CharUnlockSelect(i)),
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }
    }

    // =========================================================================
    // RIGHT BOTTOM (`x = 136..464, y = 193..256`): Official Tan Detail Banner (`collectionmenu.png`)!
    // Native aspect `354 / 68 = 5.206` -> `328 x 63` (`5.206`, exact 1:1!)
    // =========================================================================
    let banner_r = Rect::from_min_size(Pos2::new(o.x + 136.0, o.y + 193.0), Vec2::new(328.0, 63.0));
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(8.0, 185.0, 354.0, 68.0)),
        banner_r,
        2.0,
        paper_tint,
        false,
        0.0,
    );

    if let Some(sel_u) = visible.get(sel_idx) {
        // Measured worst-case safe cream interior of `banner_r` (`193..256`) is `y = 206.0 .. 237.5` (center = `221.5`)!
        let art_box = Rect::from_min_size(Pos2::new(o.x + 150.0, o.y + 206.0), Vec2::new(48.0, 31.0));
        let art_fit = fit_rect_aspect(art_box, 263.0 / 176.0);
        let art_tint = if sel_u.unlocked {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(150, 136, 132, 210)
        };
        c.blit_world(
            SpriteRef::Achievement(sel_u.ach_id),
            None,
            art_fit,
            3.5,
            art_tint,
            false,
            0.0,
        );

        // Centered vertically (`211.5 / 222.0 / 231.5` inside `206..237.5`) AND horizontally inside right cream interior!
        let text_cx = o.x + 325.0;
        let max_tw = 236.0;
        let title_str = format!("{}  (#{})", sel_u.reward_name.to_uppercase(), sel_u.ach_id);
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(text_cx, o.y + 211.5),
            3.5,
            Align2::CENTER_CENTER,
            &title_str,
            0.46,
            if sel_u.unlocked { GAME_INK } else { BLOOD_RED },
            0.0,
            Some(max_tw),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(text_cx, o.y + 222.0),
            3.5,
            Align2::CENTER_CENTER,
            &sel_u.requirement,
            0.50,
            GAME_INK,
            0.0,
            Some(max_tw),
        );
        let status_line = if sel_u.unlocked {
            format!("DESBLOQUEADO - {}", sel_u.progress_note)
        } else {
            format!("{} - {}", sel_u.difficulty.detail_label(), sel_u.progress_note)
        };
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(text_cx, o.y + 231.5),
            3.5,
            Align2::CENTER_CENTER,
            &status_line,
            0.46,
            if sel_u.unlocked { GAME_INK } else { INK_SOFT },
            0.0,
            Some(max_tw),
        );
    }

    // Subtle bottom-right margin utility cues (strictly below banner at y=263!)
    let cue_col = if tainted { TAINTED_MUTED } else { INK_SOFT };
    let mut rx = o.x + 472.0;
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        &format!("[F] {}", st.char_unlock_filter.label()),
        cue_col,
        interactive,
        UiAction::CharUnlockFilterCycle,
        None,
        hits,
    );
    if s.edition.is_rep_or_plus() {
        paint_margin_cue(
            c,
            rx,
            o.y + 263.0,
            if tainted { "[E] NORMAL" } else { "[E] TAINTED" },
            if tainted { BLOOD_BRIGHT } else { cue_col },
            interactive,
            UiAction::ToggleTainted,
            None,
            hits,
        );
    }

    paint_back_cue(c, o, tainted, interactive, hits);
}

fn unlock_tag_style(u: &ResolvedCharUnlock) -> (&'static str, Color32) {
    if u.unlocked {
        return ("OK", GAME_INK);
    }
    match u.difficulty {
        UnlockDifficulty::HardOnly => ("HARD", BLOOD_RED),
        UnlockDifficulty::Greedier => ("GRD+", BLOOD_RED),
        UnlockDifficulty::Greed => ("GREE", GOLD_WAX),
        UnlockDifficulty::SpecialHome => ("HOME", PURPLE_INK),
        UnlockDifficulty::NormalOrHard => ("NORM", INK_SOFT),
        UnlockDifficulty::General => ("GRAL", GOLD_WAX),
    }
}

fn paint_unlock_mini_icon<C: IsaacCanvas>(
    c: &mut C,
    center: Pos2,
    wz: f32,
    icon: UnlockIcon,
    unlocked: bool,
    diff: UnlockDifficulty,
) {
    let crop_x = match icon {
        UnlockIcon::Mark(MarkKind::MomsHeart) => Some(64.0),
        UnlockIcon::Mark(MarkKind::Isaac) => Some(32.0),
        UnlockIcon::Mark(MarkKind::Satan) => Some(48.0),
        UnlockIcon::Mark(MarkKind::BossRush) => Some(80.0),
        UnlockIcon::Mark(MarkKind::BlueBaby) => Some(0.0),
        UnlockIcon::Mark(MarkKind::Lamb) => Some(16.0),
        UnlockIcon::Mark(MarkKind::MegaSatan) => Some(112.0),
        UnlockIcon::Mark(MarkKind::Greed) => Some(144.0),
        UnlockIcon::Mark(MarkKind::Hush) => Some(128.0),
        UnlockIcon::Mark(MarkKind::Mother) => Some(160.0),
        UnlockIcon::Mark(MarkKind::Beast) => Some(176.0),
        UnlockIcon::BigFour => Some(32.0),
        UnlockIcon::RushAndHush => Some(80.0),
        UnlockIcon::Mark(MarkKind::Delirium)
        | UnlockIcon::AllHard
        | UnlockIcon::TaintedCloset
        | UnlockIcon::General => None,
    };

    if let Some(cx) = crop_x {
        let use_red = matches!(diff, UnlockDifficulty::HardOnly | UnlockDifficulty::Greedier);
        let cy = if use_red { 96.0 } else { 112.0 };
        let tint = if unlocked {
            Color32::from_rgba_unmultiplied(255, 255, 255, 145)
        } else {
            Color32::WHITE
        };
        c.blit_world(
            SpriteRef::CompletionWidget,
            Some(PxRect::new(cx, cy, 16.0, 16.0)),
            Rect::from_center_size(center, Vec2::splat(11.0)),
            wz,
            tint,
            false,
            0.0,
        );
    } else {
        let (glyph, col) = match icon {
            UnlockIcon::Mark(MarkKind::Delirium) => ("D", if unlocked { INK_MUTED } else { GAME_INK }),
            UnlockIcon::AllHard => ("*", if unlocked { GAME_INK } else { BLOOD_RED }),
            UnlockIcon::TaintedCloset => ("K", if unlocked { INK_MUTED } else { PURPLE_INK }),
            UnlockIcon::General => ("+", if unlocked { GAME_INK } else { GOLD_WAX }),
            _ => ("?", INK_SOFT),
        };
        c.draw_text_world(
            FontKind::HandSmall,
            center,
            wz,
            Align2::CENTER_CENTER,
            glyph,
            0.66,
            col,
            0.0,
            None,
        );
    }
}

fn paint_world_postit_clickable<C: IsaacCanvas>(
    c: &mut C,
    rect: Rect,
    wz: f32,
    ch: &CharacterMarks,
    visible_unlocks: &[&ResolvedCharUnlock],
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let placed = fit_rect_aspect(rect, 1.0);
    let del_lvl = ch
        .marks
        .iter()
        .find(|(m, _)| m.kind == MarkKind::Delirium)
        .map(|(_, l)| *l)
        .unwrap_or(0);
    let paper_x = if ch.tainted { 96.0 } else { 0.0 };
    let paper_y = match del_lvl {
        2 => 224.0,
        1 => 128.0,
        _ => 0.0,
    };
    c.blit_world(
        SpriteRef::CompletionWidget,
        Some(PxRect::new(paper_x, paper_y, 96.0, 96.0)),
        placed,
        wz,
        Color32::WHITE,
        false,
        0.0,
    );

    let sc = placed.width() / 96.0;
    for &(kind, x_crop, px, py) in REAL_POSTIT_MARKS {
        let Some(&(_, lvl)) = ch.marks.iter().find(|(m, _)| m.kind == kind) else {
            continue;
        };
        let dest = Rect::from_min_size(
            Pos2::new(placed.left() + px * sc, placed.top() + py * sc),
            Vec2::splat(16.0 * sc),
        );
        let (y_crop, tint) = match lvl {
            0 => (112.0, Color32::from_rgba_unmultiplied(110, 92, 88, 36)),
            1 => (112.0, Color32::WHITE),
            _ => (96.0, Color32::WHITE),
        };
        c.blit_world(
            SpriteRef::CompletionWidget,
            Some(PxRect::new(x_crop, y_crop, 16.0, 16.0)),
            dest,
            wz + 0.5,
            tint,
            false,
            0.0,
        );
        if interactive {
            if let Some(idx) = visible_unlocks.iter().position(|u| u.related_mark == Some(kind)) {
                hits.push(Hitbox {
                    world_rect: dest,
                    wz: wz + 0.8,
                    action: UiAction::CharUnlockSelect(idx),
                    hover_action: Some(UiAction::CharUnlockSelect(idx)),
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }
    }
}

/// Exact page count of the filtered Stuff I Found 20x6 collection grid (120 items/page).
pub fn collection_page_count(
    s: &SaveData,
    metadata: &GameMetadata,
    filter: ItemFilter,
    search: &str,
) -> usize {
    let q = search.trim().to_lowercase();
    let mut count = 0usize;
    for (&id, name) in &metadata.collectibles {
        if id > s.total_collectible_slots {
            continue;
        }
        let col = s.collected_items.contains(&id);
        match filter {
            ItemFilter::All => {}
            ItemFilter::Collected if !col => continue,
            ItemFilter::Missing if col => continue,
            _ => {}
        }
        if !q.is_empty() && !format!("{id} {name}").to_lowercase().contains(&q) {
            continue;
        }
        count += 1;
    }
    ((count + 119) / 120).max(1)
}

// =============================================================================
// 5. STUFF I FOUND `(960, 540)` — Exact 1:1 `collectionmenu.anm2` 20x6 Ink Grid!
// =============================================================================
fn render_collection_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::StuffIFound.origin();
    let Some(s) = st.save else {
        paint_back_cue(c, o, false, interactive, hits);
        return;
    };

    // Filter collectibles
    let q = st.items_search.trim().to_lowercase();
    let mut items: Vec<(usize, String, bool)> = Vec::new();
    for (&id, name) in &st.metadata.collectibles {
        if id > s.total_collectible_slots {
            continue;
        }
        let col = s.collected_items.contains(&id);
        match st.items_filter {
            ItemFilter::All => {}
            ItemFilter::Collected if !col => continue,
            ItemFilter::Missing if col => continue,
            _ => {}
        }
        if !q.is_empty() && !format!("{id} {name}").to_lowercase().contains(&q) {
            continue;
        }
        items.push((id, name.clone(), col));
    }

    // Official `collectionmenu.anm2`: 20 columns x 6 rows = 120 items per page!
    let cols = 20usize;
    let rows_n = 6usize;
    let per_page = cols * rows_n;
    let num_pages = ((items.len() + per_page - 1) / per_page).max(1);
    let page = st.items_page.min(num_pages - 1);

    // Exact `collectionmenu.anm2` Layer 1 (Paper): `pos=(84-20, 22) piv=(16,16)` -> `(48, 6)`, `390x185`
    let paper = Rect::from_min_size(Pos2::new(o.x + 48.0, o.y + 6.0), Vec2::new(390.0, 185.0));
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(0.0, 0.0, 390.0, 185.0)),
        paper,
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Exact `collectionmenu.anm2` Layer 5 (`Item` = `death items.png`): 20x6 hand-drawn 16x16 ink sketches!
    // Official `collectionmenu.anm2`: `(96-20-8, 78-8) = (68, 70)` -> `(68, 66)` `16x16` sits 100% clear of title & bottom edge!
    let grid_origin = Pos2::new(
        o.x + 68.0 + st.items_page_slide * 0.35,
        o.y + 66.0,
    );
    let cw = 16.0_f32;
    let ch = 16.0_f32;
    let start = page * per_page;
    let slice = &items[start..(start + per_page).min(items.len())];
    let active_id = st.selected_item_id.or_else(|| slice.first().map(|x| x.0));
    let qmark_crop = PxRect::new(304.0, 432.0, 16.0, 16.0);

    for (i, &(id, ref name, collected)) in slice.iter().enumerate() {
        let col_i = i % cols;
        let row_i = i / cols;
        let cell = Rect::from_min_size(
            Pos2::new(grid_origin.x + col_i as f32 * cw, grid_origin.y + row_i as f32 * ch),
            Vec2::new(cw, ch),
        );
        let is_sel = active_id == Some(id);
        let pulse = if is_sel {
            1.28 + (st.time as f32 * 5.2).sin() * 0.08
        } else {
            1.0
        };
        let sp_sz = 16.0 * pulse;
        let bob_y = if is_sel {
            -1.4 + (st.time as f32 * 5.2).cos() * 0.8
        } else {
            0.0
        };
        let sp_r = Rect::from_center_size(cell.center() + Vec2::new(0.0, bob_y), Vec2::splat(sp_sz));

        let crop = if collected {
            st.anm2
                .death_sprites
                .items
                .get(id.saturating_sub(1))
                .copied()
                .filter(|r| r.w > 0.0 && r.h > 0.0)
                .unwrap_or(qmark_crop)
        } else {
            qmark_crop
        };
        let tint = if is_sel {
            Color32::WHITE
        } else if collected {
            Color32::from_rgba_unmultiplied(255, 255, 255, 238)
        } else {
            Color32::from_rgba_unmultiplied(150, 134, 130, 185)
        };
        c.blit_world(
            SpriteRef::DeathItems,
            Some(crop),
            sp_r,
            if is_sel { 5.0 } else { 2.0 },
            tint,
            false,
            0.0,
        );

        if interactive {
            hits.push(Hitbox {
                world_rect: cell,
                wz: 2.0,
                action: UiAction::ItemSelect(id),
                hover_action: Some(UiAction::ItemSelect(id)),
                tooltip: Some(format!("#{id} {name}")),
                secondary_path: None,
            });
        }
    }

    // Exact official `PreviousPage` & `NextPage` arrows + vertical `PageBullets` (`X = 404`!)
    let nav_x = o.x + 412.0;
    let prev_r = Rect::from_center_size(Pos2::new(nav_x, o.y + 56.0), Vec2::new(14.0, 22.0));
    let next_r = Rect::from_center_size(Pos2::new(nav_x, o.y + 166.0), Vec2::new(14.0, 22.0));
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(432.0, 32.0, 16.0, 32.0)),
        prev_r,
        3.0,
        if page > 0 {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 115)
        },
        false,
        -std::f32::consts::FRAC_PI_2,
    );
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(432.0, 32.0, 16.0, 32.0)),
        next_r,
        3.0,
        if page + 1 < num_pages {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 115)
        },
        false,
        std::f32::consts::FRAC_PI_2,
    );
    if interactive {
        if page > 0 {
            hits.push(Hitbox {
                world_rect: prev_r.expand(5.0),
                wz: 3.0,
                action: UiAction::ItemPageDelta(-1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
        if page + 1 < num_pages {
            hits.push(Hitbox {
                world_rect: next_r.expand(5.0),
                wz: 3.0,
                action: UiAction::ItemPageDelta(1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    let shown_bullets = num_pages.min(9);
    let b_top = o.y + 76.0;
    let b_bot = o.y + 148.0;
    let b_step = if shown_bullets > 1 {
        ((b_bot - b_top) / (shown_bullets - 1) as f32).min(11.0)
    } else {
        0.0
    };
    let b_start = (b_top + b_bot) * 0.5 - (shown_bullets.saturating_sub(1) as f32) * b_step * 0.5;
    let win_start = if num_pages <= shown_bullets {
        0
    } else {
        page.saturating_sub(shown_bullets / 2)
            .min(num_pages - shown_bullets)
    };
    for bi in 0..shown_bullets {
        let p_idx = win_start + bi;
        let br = Rect::from_center_size(
            Pos2::new(nav_x, b_start + bi as f32 * b_step),
            Vec2::splat(10.0),
        );
        let crop = if p_idx == page {
            PxRect::new(432.0, 80.0, 16.0, 16.0)
        } else {
            PxRect::new(432.0, 96.0, 16.0, 16.0)
        };
        c.blit_world(
            SpriteRef::CollectionMenu,
            Some(crop),
            br,
            3.0,
            Color32::WHITE,
            false,
            0.0,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: br.expand(2.0),
                wz: 3.0,
                action: UiAction::ItemPageSet(p_idx),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // Exact `collectionmenu.anm2` Layer 2 (`ItemNote`): `pos=(96-20-16, 205-16) = (60, 189)`, `354x65`!
    let banner = Rect::from_min_size(Pos2::new(o.x + 63.0, o.y + 190.0), Vec2::new(354.0, 65.0));
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(8.0, 185.0, 354.0, 68.0)),
        banner,
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );

    if let Some(bid) = active_id {
        let b_col = s.collected_items.contains(&bid);
        let b_name = st
            .metadata
            .collectibles
            .get(&bid)
            .cloned()
            .unwrap_or_else(|| format!("Item #{bid}"));
        let b_desc = st
            .metadata
            .collectible_descs
            .get(&bid)
            .map(|d| d.as_str())
            .unwrap_or("");

        // Exact `collectionmenu.anm2` `BigItemIcon` on left of `ItemNote` (true interior center Y = `top + 29`!)
        let big_r = Rect::from_center_size(
            Pos2::new(banner.left() + 36.0, banner.top() + 29.0),
            Vec2::splat(34.0),
        );
        c.blit_world(
            if b_col {
                SpriteRef::Collectible(bid)
            } else {
                SpriteRef::QuestionMark
            },
            None,
            big_r,
            5.0,
            Color32::WHITE,
            false,
            0.0,
        );

        if b_col {
            let title_str = b_name.to_uppercase();
            let sub_str = if b_desc.is_empty() {
                format!("#{bid} - ENCONTRADO")
            } else {
                format!("{}  (#{bid})", b_desc.to_uppercase())
            };
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(banner.center().x + 12.0, banner.top() + 20.0),
                5.0,
                Align2::CENTER_CENTER,
                &title_str,
                0.82,
                GAME_INK,
                0.0,
                Some(266.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(banner.center().x + 12.0, banner.top() + 38.0),
                5.0,
                Align2::CENTER_CENTER,
                &sub_str,
                0.76,
                GAME_INK,
                0.0,
                Some(266.0),
            );
        } else {
            // Missing item: show name + exact unlock/discovery method cleanly inside `ItemNote`!
            let (status_line, how_line) = item_how_to_get(bid, s, st.metadata);
            let tx = banner.left() + 62.0;
            let max_tw = 274.0;
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(tx, banner.top() + 15.0),
                5.0,
                Align2::LEFT_CENTER,
                &format!("{}  (#{bid})", b_name.to_uppercase()),
                0.60,
                GAME_INK,
                0.0,
                Some(max_tw),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(tx, banner.top() + 29.0),
                5.0,
                Align2::LEFT_CENTER,
                &status_line,
                0.56,
                BLOOD_RED,
                0.0,
                Some(max_tw),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(tx, banner.top() + 42.0),
                5.0,
                Align2::LEFT_CENTER,
                &how_line,
                0.56,
                INK_SOFT,
                0.0,
                Some(max_tw),
            );
        }
    }

    // Subtle margin cues cleanly below `ItemNote` (zero shadow overlap!)
    let total_ed = edition_collectible_total(st.metadata, s);
    let mut rx = o.x + 472.0;
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        "[/] BUSCAR",
        if st.search_open { BLOOD_RED } else { INK_SOFT },
        interactive,
        UiAction::ToggleSearch,
        Some("Buscar objeto (/)"),
        hits,
    );
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        &format!("[F] {}", st.items_filter.label()),
        if st.items_filter != ItemFilter::All {
            BLOOD_RED
        } else {
            INK_SOFT
        },
        interactive,
        UiAction::ItemFilterCycle,
        Some("Cambiar filtro: ALL / FOUND / MISSING (F)"),
        hits,
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(rx, o.y + 263.0),
        4.0,
        Align2::RIGHT_CENTER,
        &format!("{}/{}", s.collected_items.len(), total_ed),
        0.72,
        GAME_INK,
        0.0,
        None,
    );

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 7. SECRETS `(960, 810)` — Exact 1:1 Official Achievement Paper + Icon Ribbon!
// =============================================================================
fn render_secrets_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::Secrets.origin();
    let Some(s) = st.save else {
        paint_back_cue(c, o, false, interactive, hits);
        return;
    };

    // Build filtered secrets list
    let q = st.achs_search.trim().to_lowercase();
    let mut rows: Vec<(usize, String, String, bool)> = Vec::new();
    for id in 1..=s.total_achievements {
        let unlocked = s.unlocked_achievements.contains(&id);
        match st.achs_filter {
            AchFilter::All => {}
            AchFilter::Unlocked if !unlocked => continue,
            AchFilter::Locked if unlocked => continue,
            AchFilter::RepPlus if id < 638 => continue,
            _ => {}
        }
        let (name, desc) = if let Some(m) = st.metadata.achievements.get(&id) {
            (m.name.clone(), m.desc.clone())
        } else {
            (format!("Secret #{id}"), String::new())
        };
        if !q.is_empty() && !format!("{id} {name} {desc}").to_lowercase().contains(&q) {
            continue;
        }
        rows.push((id, name, desc, unlocked));
    }

    if rows.is_empty() {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(o.x + 240.0, o.y + 135.0),
            3.0,
            Align2::CENTER_CENTER,
            "NO HAY SECRETS",
            0.88,
            INK_SOFT,
            0.0,
            None,
        );
    } else {
        let pos = st.secret_pos.min(rows.len() - 1);
        let (cur_id, ref cur_name, ref cur_desc, cur_unlocked) = rows[pos];

        // --- CENTER HERO: Official Full-Size 1:1 `paper.png` (`263x176`) + `achievement_*.png`! ---
        // ZERO side filter clutter, ZERO invented middle tan banner!
        let card_base =
            Rect::from_center_size(Pos2::new(o.x + 240.0, o.y + 98.0), Vec2::new(263.0, 176.0));
        let pop_r = Rect::from_center_size(card_base.center(), card_base.size() * st.secret_card_pop);
        let paper_sp = if cur_id >= 638 {
            SpriteRef::AchievementPaperPlus
        } else {
            SpriteRef::AchievementPaper
        };
        let paper_tint = if cur_unlocked {
            Color32::WHITE
        } else {
            Color32::from_rgb(156, 146, 142)
        };
        c.blit_world(paper_sp, None, pop_r, 8.0, paper_tint, false, 0.0);
        if cur_unlocked {
            c.blit_world(
                SpriteRef::Achievement(cur_id),
                None,
                pop_r,
                8.5,
                Color32::WHITE,
                false,
                0.0,
            );
        } else {
            let how_txt = achievement_how_to_unlock(cur_id, st.metadata);
            let variant = (cur_id % 3) as f32;
            c.blit_world(
                SpriteRef::SecretsComponents,
                Some(PxRect::new(variant * 32.0, 32.0, 32.0, 32.0)),
                Rect::from_center_size(pop_r.center() - Vec2::new(0.0, 44.0), Vec2::splat(34.0)),
                9.0,
                Color32::WHITE,
                false,
                0.0,
            );
            c.draw_text_world(
                FontKind::HandMenu,
                pop_r.center() - Vec2::new(0.0, 14.0),
                9.0,
                Align2::CENTER_CENTER,
                &format!("SECRET #{cur_id}"),
                0.70,
                GAME_INK,
                0.0,
                Some(204.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                pop_r.center() + Vec2::new(0.0, 4.0),
                9.0,
                Align2::CENTER_CENTER,
                "COMO CONSEGUIRLO:",
                0.68,
                BLOOD_RED,
                0.0,
                Some(204.0),
            );
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_center_size(
                    pop_r.center() + Vec2::new(0.0, 36.0),
                    Vec2::new(196.0, 48.0),
                ),
                9.0,
                &how_txt,
                0.68,
                GAME_INK,
                true,
            );
        }

        // Clean single-line handwritten caption directly below the achievement card
        let cap = if cur_unlocked {
            if cur_desc.is_empty() || cur_desc == "???" {
                format!("#{cur_id} - {}", cur_name.to_uppercase())
            } else {
                format!(
                    "#{cur_id} - {} ({})",
                    cur_name.to_uppercase(),
                    cur_desc.to_uppercase()
                )
            }
        } else {
            format!("#{cur_id} - {}  (BLOQUEADO)", cur_name.to_uppercase())
        };
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(o.x + 240.0, o.y + 196.0),
            4.0,
            Align2::CENTER_CENTER,
            &cap,
            0.76,
            if cur_unlocked { GAME_INK } else { BLOOD_RED },
            0.0,
            Some(424.0),
        );

        // --- BOTTOM: Exact Official Secrets Horizontal Scrolling Strip (`secretsmenucomponents.png`) ---
        let ribbon_y = o.y + 228.0;
        let la = Rect::from_center_size(Pos2::new(o.x + 68.0, ribbon_y), Vec2::splat(26.0));
        let ra = Rect::from_center_size(Pos2::new(o.x + 412.0, ribbon_y), Vec2::splat(26.0));
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
            la,
            3.0,
            if pos > 0 { GAME_INK } else { INK_MUTED },
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
            ra,
            3.0,
            if pos + 1 < rows.len() {
                GAME_INK
            } else {
                INK_MUTED
            },
            false,
            0.0,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: la.expand(6.0),
                wz: 3.0,
                action: UiAction::SecretDelta(-1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            hits.push(Hitbox {
                world_rect: ra.expand(6.0),
                wz: 3.0,
                action: UiAction::SecretDelta(1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }

        let start_i = pos.saturating_sub(4);
        let end_i = (pos + 4).min(rows.len() - 1);
        let spacing = 36.0;
        for idx in start_i..=end_i {
            let rel = idx as f32 - st.secret_anim;
            if rel.abs() > 4.2 {
                continue;
            }
            let (id, _, _, unl) = rows[idx];
            let is_cur = idx == pos;
            let focus = (1.0 - rel.abs() * 0.20).clamp(0.48, 1.0);
            let sz = if is_cur { 32.0 } else { 24.0 * focus };
            let lift = if is_cur { -3.0 } else { 1.0 };
            let alpha = ((1.0 - (rel.abs() / 4.4).powi(2)).clamp(0.24, 1.0) * 255.0) as u8;
            let icon_r = Rect::from_center_size(
                Pos2::new(o.x + 240.0 + rel * spacing, ribbon_y + lift),
                Vec2::splat(sz),
            );
            let variant = (id % 3) as f32;
            c.blit_world(
                SpriteRef::SecretsComponents,
                Some(PxRect::new(variant * 32.0, if unl { 0.0 } else { 32.0 }, 32.0, 32.0)),
                icon_r,
                if is_cur { 5.0 } else { 2.0 },
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                false,
                0.0,
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(icon_r.center().x, icon_r.bottom() + 6.0),
                3.0,
                Align2::CENTER_CENTER,
                &format!("{id}"),
                if is_cur { 0.80 } else { 0.62 },
                if is_cur { BLOOD_RED } else { INK_SOFT },
                0.0,
                None,
            );
            if interactive && !is_cur {
                hits.push(Hitbox {
                    world_rect: icon_r.expand(3.0),
                    wz: 2.0,
                    action: UiAction::SecretSelect(idx),
                    hover_action: None,
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }
    }

    // Subtle margin cues at bottom-right
    let mut rx = o.x + 472.0;
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 259.0,
        "[/] BUSCAR",
        if st.search_open { BLOOD_RED } else { INK_SOFT },
        interactive,
        UiAction::ToggleSearch,
        Some("Buscar secret (/)"),
        hits,
    );
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 259.0,
        &format!("[F] {}", st.achs_filter.label()),
        if st.achs_filter != AchFilter::All {
            BLOOD_RED
        } else {
            INK_SOFT
        },
        interactive,
        UiAction::SecretFilterCycle,
        Some("Cambiar filtro: ALL / UNLOCKED / LOCKED (F)"),
        hits,
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(rx, o.y + 259.0),
        4.0,
        Align2::RIGHT_CENTER,
        &format!("{}/{}", s.unlocked_achievements.len(), s.total_achievements),
        0.72,
        GAME_INK,
        0.0,
        None,
    );

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 8. CHALLENGES `(0, 810)` — Exact 1:1 `challengemenu.anm2` Continuous Scrolling "TO DO LIST"!
// =============================================================================
fn render_challenges_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::Challenges.origin();
    let cell_rect = Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H));

    // Strictly clip the tall continuous vertical scroll (`y = 0..1150`) inside the Challenges cell!
    c.set_clip_world(Some(cell_rect));

    let scroll_o = Pos2::new(o.x, o.y - st.challenge_scroll_y);
    let ch_anm = &st.anm2.challenges;

    // 1. ALL Official Static Layers from `challengemenu.anm2` (Stains, Sketches, Paper1..7, Doodles, Tears, Numbers1..4)!
    for (lname, sheet, fr) in &ch_anm.static_layers {
        let Some(sp) = sheet_name_to_sprite(sheet) else {
            continue;
        };
        let wz = if lname.starts_with("Stain") {
            -6.0
        } else if lname.starts_with("Sketch") {
            -4.0
        } else if lname.starts_with("Paper") {
            0.0
        } else {
            1.5
        };
        blit_anm_frame(c, sp, fr, scroll_o, wz, 1.0);
    }

    let Some(s) = st.save else {
        c.set_clip_world(None);
        paint_back_cue(c, o, false, interactive, hits);
        return;
    };

    // 2. ALL Official Handwritten Challenge Titles printed on `Paper1..Paper7` (1..=44; last entry is #44 RED REDEMPTION!)
    let q = st.challenges_search.trim().to_lowercase();
    let count = s.total_challenges.min(44).min(ch_anm.titles.len());
    let sel = st.challenge_sel.min(count.saturating_sub(1));

    for i in 0..count {
        let id = i + 1;
        let done = s.completed_challenges.contains(&id);
        let name = st
            .metadata
            .challenges
            .get(&id)
            .map(String::as_str)
            .unwrap_or("");
        let matches_filter = match st.challenges_filter {
            ChallengeFilter::All => true,
            ChallengeFilter::Done => done,
            ChallengeFilter::Todo => !done,
        };
        let matches_search =
            q.is_empty() || format!("{id} {name}").to_lowercase().contains(&q);
        let alpha_mul = if matches_filter && matches_search {
            1.0
        } else {
            0.22
        };

        let row_y = if let Some(fr) = ch_anm.titles.get(i) {
            blit_anm_frame(c, SpriteRef::ChallengePh, fr, scroll_o, 2.0, alpha_mul);
            fr.y
        } else {
            73.0 + i as f32 * 20.0
        };

        // Official color-matched hand-drawn Strikeout when challenge is completed!
        if done {
            if let Some(st_fr) = ch_anm.strikeouts.get(i) {
                blit_anm_frame(c, SpriteRef::ChallengePh, st_fr, scroll_o, 3.0, alpha_mul);
            }
        }

        // Official color-matched triangle Cursor pointing at the selected challenge!
        if i == sel {
            if let Some(cur_fr) = ch_anm.cursors.get(i) {
                let mut anim_cur = *cur_fr;
                anim_cur.x += st.cursor_bob * 0.55;
                blit_anm_frame(c, SpriteRef::ChallengePh, &anim_cur, scroll_o, 4.0, 1.0);
            }
        }

        // Clickable row hitbox (only if within visible Challenges screen cell!)
        let world_y = scroll_o.y + row_y;
        if interactive && world_y >= o.y + 16.0 && world_y <= o.y + CELL_H - 12.0 {
            hits.push(Hitbox {
                world_rect: Rect::from_min_size(
                    Pos2::new(o.x + 144.0, world_y - 10.0),
                    Vec2::new(220.0, 20.0),
                ),
                wz: 2.0,
                action: UiAction::ChallengeSelect(i),
                hover_action: Some(UiAction::ChallengeSelect(i)),
                tooltip: Some(format!(
                    "#{id} {} — {}",
                    name,
                    if done { "Completado" } else { "Pendiente" }
                )),
                secondary_path: None,
            });
        }
    }

    // Release scroll clip before painting pinned top-left `CustomPaper` widget & margin cues!
    c.set_clip_world(None);

    // Exact Official `challengemenu.anm2` Layer 26 (`CustomPaper` = `SeedWidget.png` top-left)!
    let slip_r = Rect::from_min_size(Pos2::new(o.x + 3.0, o.y + 4.0), Vec2::new(132.0, 76.0));
    c.blit_world(
        SpriteRef::SeedWidget,
        Some(PxRect::new(0.0, 2.0, 143.0, 82.0)),
        slip_r,
        4.0,
        Color32::WHITE,
        false,
        0.0,
    );
    let slip_rot = 0.195_f32;
    let completed_on_sheet = s
        .completed_challenges
        .iter()
        .filter(|&&id| id >= 1 && id <= count)
        .count();
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(slip_r.left() + 62.0, slip_r.top() + 23.0),
        5.0,
        Align2::CENTER_CENTER,
        &format!("{} / {}", completed_on_sheet, count),
        0.74,
        GAME_INK,
        slip_rot,
        Some(88.0),
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(slip_r.left() + 62.0, slip_r.top() + 40.0),
        5.0,
        Align2::CENTER_CENTER,
        &format!("[F] {}", st.challenges_filter.label()),
        0.74,
        if st.challenges_filter != ChallengeFilter::All {
            BLOOD_RED
        } else {
            GAME_INK
        },
        slip_rot,
        Some(88.0),
    );
    if interactive {
        hits.push(Hitbox {
            world_rect: slip_r,
            wz: 5.0,
            action: UiAction::ChallengeFilterCycle,
            hover_action: None,
            tooltip: Some("Cambiar filtro: ALL / DONE / TODO (F)".into()),
            secondary_path: None,
        });
    }

    // Pinned right-side official note (`bestiarymenu.png` Paper2 at 1:1 aspect `108x108`) showing
    // how to unlock (if locked), boss goal, and reward for the hovered/selected challenge!
    let sel_id = sel + 1;
    let sel_done = s.completed_challenges.contains(&sel_id);
    let guide = challenge_guide(sel_id, s, st.metadata);
    let note_r = Rect::from_min_size(Pos2::new(o.x + 368.0, o.y + 66.0), Vec2::new(108.0, 108.0));
    c.blit_world(
        SpriteRef::BestiaryMenu,
        Some(PxRect::new(240.0, 0.0, 230.0, 230.0)),
        note_r,
        3.5,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::CharacterMenuBg,
        Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
        Rect::from_center_size(Pos2::new(note_r.center().x - 2.0, note_r.top() + 3.0), Vec2::splat(16.0)),
        4.5,
        Color32::WHITE,
        false,
        0.0,
    );
    let n_cx = note_r.left() + 51.0;
    let status_lbl = if sel_done {
        "COMPLETADO"
    } else if guide.is_locked {
        "BLOQUEADO"
    } else {
        "PENDIENTE"
    };
    let status_col = if sel_done {
        GAME_INK
    } else if guide.is_locked {
        BLOOD_RED
    } else {
        GAME_INK
    };
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(n_cx, note_r.top() + 18.0),
        4.0,
        Align2::CENTER_CENTER,
        &format!("#{sel_id} - {status_lbl}"),
        0.54,
        status_col,
        0.0,
        Some(88.0),
    );
    if guide.is_locked && !sel_done {
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(n_cx, note_r.top() + 31.0),
            4.0,
            Align2::CENTER_CENTER,
            "DESBLOQUEAR:",
            0.48,
            BLOOD_RED,
            0.0,
            Some(88.0),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(note_r.left() + 8.0, note_r.top() + 38.0), Vec2::new(86.0, 34.0)),
            4.0,
            &guide.missing_unlock_text,
            0.46,
            GAME_INK,
            true,
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(n_cx, note_r.top() + 78.0),
            4.0,
            Align2::CENTER_CENTER,
            &format!("META: {}", guide.goal_boss),
            0.46,
            INK_SOFT,
            0.0,
            Some(88.0),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(n_cx, note_r.top() + 90.0),
            4.0,
            Align2::CENTER_CENTER,
            &format!("PREMIO: {}", guide.reward_name),
            0.46,
            GAME_INK,
            0.0,
            Some(88.0),
        );
    } else {
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(n_cx, note_r.top() + 34.0),
            4.0,
            Align2::CENTER_CENTER,
            "META:",
            0.50,
            INK_SOFT,
            0.0,
            Some(88.0),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(note_r.left() + 8.0, note_r.top() + 42.0), Vec2::new(86.0, 22.0)),
            4.0,
            &guide.goal_boss,
            0.54,
            GAME_INK,
            true,
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(n_cx, note_r.top() + 68.0),
            4.0,
            Align2::CENTER_CENTER,
            "PREMIO:",
            0.50,
            INK_SOFT,
            0.0,
            Some(88.0),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(note_r.left() + 8.0, note_r.top() + 76.0), Vec2::new(86.0, 22.0)),
            4.0,
            &guide.reward_name,
            0.52,
            if sel_done { GAME_INK } else { BLOOD_RED },
            true,
        );
    }

    // Subtle bottom-right search cue
    paint_margin_cue(
        c,
        o.x + 472.0,
        o.y + 259.0,
        "[/] BUSCAR",
        if st.search_open { BLOOD_RED } else { INK_SOFT },
        interactive,
        UiAction::ToggleSearch,
        Some("Buscar challenge (/)"),
        hits,
    );

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 9. BESTIARY `(480, 1080)` — Exact 1:1 Official 2-Page Open Book (`bestiarymenu.anm2`)!
// Left Page (`Paper1`): Official 4x4 Grid (16/page, MONSTERS pages then BOSSES pages) + `<` `>` arrows
// Right Page (`Paper2`): Selected Monster/Boss Name + Large Portrait + Official 5 Stats (HP, Enc, Kills, Hits, Deaths)
// =============================================================================

#[derive(Debug, Clone)]
pub struct BestiaryRow {
    pub entity_type: u32,
    pub variant: u32,
    pub name: String,
    pub is_boss: bool,
    pub portrait: Option<usize>,
    pub base_hp: f32,
    pub stage_hp: f32,
    pub encountered: u32,
    pub kills: u32,
    pub hits: u32,
    pub deaths: u32,
    pub seen: bool,
}

#[derive(Debug, Clone)]
pub struct BestiaryBookPage {
    pub is_boss_page: bool,
    pub entries: Vec<BestiaryRow>,
}

/// Build the exact paginated Bestiary book matching official Repentance+ order
/// (`MONSTERS` 4x4 pages first, followed sequentially by `BOSSES` 4x4 pages!).
pub fn build_bestiary_book(
    save: &SaveData,
    metadata: &GameMetadata,
    mode: BestiarySort,
    search: &str,
) -> (Vec<BestiaryBookPage>, usize) {
    let q = search.trim().to_lowercase();
    let stats_map: std::collections::HashMap<(u32, u32), &crate::parser::BestiaryEntry> = save
        .bestiary
        .iter()
        .map(|b| ((b.entity_type, b.variant), b))
        .collect();

    let make_row = |ent: &crate::metadata::BestiaryCatalogEntry| -> BestiaryRow {
        let st = stats_map
            .get(&(ent.entity_type, ent.variant))
            .copied();
        let (enc, kills, hits, deaths) = st
            .map(|b| (b.encountered, b.kills, b.hits, b.deaths))
            .unwrap_or((0, 0, 0, 0));
        let seen = enc > 0 || kills > 0 || hits > 0 || deaths > 0;
        BestiaryRow {
            entity_type: ent.entity_type,
            variant: ent.variant,
            name: ent.name.clone(),
            is_boss: ent.is_boss,
            portrait: ent.portrait,
            base_hp: ent.base_hp,
            stage_hp: ent.stage_hp,
            encountered: enc,
            kills,
            hits,
            deaths,
            seen,
        }
    };

    let mut monsters: Vec<BestiaryRow> = metadata
        .bestiary_monsters
        .iter()
        .map(&make_row)
        .filter(|r| {
            let ok_q = q.is_empty() || r.name.to_lowercase().contains(&q);
            let ok_m = match mode {
                BestiarySort::Book => true,
                BestiarySort::Missing => !r.seen,
                BestiarySort::Seen | BestiarySort::Deaths | BestiarySort::Kills => r.seen,
            };
            ok_q && ok_m
        })
        .collect();

    let mut bosses: Vec<BestiaryRow> = metadata
        .bestiary_bosses
        .iter()
        .map(&make_row)
        .filter(|r| {
            let ok_q = q.is_empty() || r.name.to_lowercase().contains(&q);
            let ok_m = match mode {
                BestiarySort::Book => true,
                BestiarySort::Missing => !r.seen,
                BestiarySort::Seen | BestiarySort::Deaths | BestiarySort::Kills => r.seen,
            };
            ok_q && ok_m
        })
        .collect();

    // Fallback if `entities2.xml` wasn't found locally
    if metadata.bestiary_monsters.is_empty() && metadata.bestiary_bosses.is_empty() {
        for b in &save.bestiary {
            let meta = metadata.lookup_entity(b.entity_type, b.variant);
            let name = meta
                .map(|m| m.name.clone())
                .or_else(|| metadata.entities.get(&b.entity_type).cloned())
                .unwrap_or_else(|| format!("Entity #{}", b.entity_type));
            if !q.is_empty() && !name.to_lowercase().contains(&q) {
                continue;
            }
            let row = BestiaryRow {
                entity_type: b.entity_type,
                variant: b.variant,
                name,
                is_boss: meta.map(|m| m.is_boss).unwrap_or(false),
                portrait: meta.and_then(|m| m.portrait),
                base_hp: meta.map(|m| m.base_hp).unwrap_or(0.0),
                stage_hp: meta.map(|m| m.stage_hp).unwrap_or(0.0),
                encountered: b.encountered,
                kills: b.kills,
                hits: b.hits,
                deaths: b.deaths,
                seen: true,
            };
            if row.is_boss {
                bosses.push(row);
            } else {
                monsters.push(row);
            }
        }
    }

    if matches!(mode, BestiarySort::Deaths | BestiarySort::Kills) {
        let cmp = |a: &BestiaryRow, b: &BestiaryRow| match mode {
            BestiarySort::Deaths => b.deaths.cmp(&a.deaths).then_with(|| b.kills.cmp(&a.kills)),
            BestiarySort::Kills => b.kills.cmp(&a.kills).then_with(|| b.encountered.cmp(&a.encountered)),
            _ => std::cmp::Ordering::Equal,
        };
        monsters.sort_by(cmp);
        bosses.sort_by(cmp);
    }

    let mut pages = Vec::new();
    for chunk in monsters.chunks(16) {
        pages.push(BestiaryBookPage {
            is_boss_page: false,
            entries: chunk.to_vec(),
        });
    }
    let first_boss_page = pages.len();
    for chunk in bosses.chunks(16) {
        pages.push(BestiaryBookPage {
            is_boss_page: true,
            entries: chunk.to_vec(),
        });
    }

    (pages, first_boss_page)
}

fn fmt_hp(base: f32, stage: f32) -> String {
    if base <= 0.0 && stage <= 0.0 {
        return "-".into();
    }
    let b = if (base - base.round()).abs() < 0.05 {
        format!("{}", base.round() as i32)
    } else {
        format!("{:.1}", base)
    };
    if stage > 0.05 {
        let s = if (stage - stage.round()).abs() < 0.05 {
            format!("{}", stage.round() as i32)
        } else {
            format!("{:.1}", stage)
        };
        format!("{b} (+{s}/F)")
    } else {
        b
    }
}

fn resolve_bestiary_portrait(
    anm2: &OfficialAnm2Data,
    is_boss: bool,
    portrait: Option<usize>,
) -> (SpriteRef, PxRect) {
    if let Some(pid) = portrait {
        if is_boss {
            if let Some(&crop) = anm2.death_sprites.bosses.get(pid) {
                return (SpriteRef::DeathBosses, crop);
            }
        } else if let Some(&crop) = anm2.death_sprites.enemies.get(pid) {
            return (SpriteRef::DeathEnemies, crop);
        }
    }
    (SpriteRef::DeathEnemies, PxRect::new(448.0, 384.0, 64.0, 48.0))
}

fn render_bestiary_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::Bestiary.origin();

    // Exact `bestiarymenu.anm2` Layer 6, 5, 3 Background Sketches!
    c.blit_world(
        SpriteRef::Sketches,
        Some(PxRect::new(80.0, 0.0, 50.0, 80.0)),
        Rect::from_min_size(Pos2::new(o.x + 228.0, o.y + 101.0), Vec2::new(50.0, 80.0)),
        -4.0,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::Sketches,
        Some(PxRect::new(70.0, 80.0, 110.0, 70.0)),
        Rect::from_min_size(Pos2::new(o.x + 14.0, o.y + 1.0), Vec2::new(110.0, 70.0)),
        -4.0,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::Sketches,
        Some(PxRect::new(0.0, 150.0, 120.0, 100.0)),
        Rect::from_center_size(Pos2::new(o.x + 429.0, o.y + 66.0), Vec2::new(120.0, 100.0)),
        -4.0,
        Color32::WHITE,
        false,
        -std::f32::consts::FRAC_PI_2,
    );

    // Exact `bestiarymenu.anm2` Layer 1 (`Paper1`) & Layer 2 (`Paper2`)!
    let left_p = Rect::from_min_size(Pos2::new(o.x + 7.0, o.y + 36.0), Vec2::new(240.0, 224.0));
    let right_p = Rect::from_min_size(Pos2::new(o.x + 248.0, o.y + 36.0), Vec2::new(230.0, 224.0));
    c.blit_world(
        SpriteRef::BestiaryMenu,
        Some(PxRect::new(0.0, 0.0, 240.0, 230.0)),
        left_p,
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::BestiaryMenu,
        Some(PxRect::new(240.0, 0.0, 230.0, 230.0)),
        right_p,
        0.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Exact `bestiarymenu.anm2` Layer 4 (`Title` `"BESTIARY"` rotated `-90 deg`)!
    c.blit_world(
        SpriteRef::BestiaryMenu,
        Some(PxRect::new(470.0, 0.0, 40.0, 100.0)),
        Rect::from_center_size(Pos2::new(o.x + 240.0, o.y + 18.0), Vec2::new(36.0, 96.0)),
        4.0,
        Color32::WHITE,
        false,
        -std::f32::consts::FRAC_PI_2,
    );

    let Some(s) = st.save else {
        paint_back_cue(c, o, false, interactive, hits);
        return;
    };

    if s.bestiary.is_empty() && !s.edition.has_bestiary() {
        c.draw_wrapped_world(
            FontKind::HandMenu,
            left_p.shrink(24.0),
            2.0,
            &format!(
                "EL BESTIARIO NO EXISTE EN {} (ANADIDO EN AFTERBIRTH+).",
                s.edition.label().to_uppercase()
            ),
            0.52,
            GAME_INK,
            true,
        );
        paint_back_cue(c, o, false, interactive, hits);
        return;
    }

    let (pages, _first_boss_page) =
        build_bestiary_book(s, st.metadata, st.bestiary_sort, st.bestiary_search);

    if pages.is_empty() {
        c.draw_text_world(
            FontKind::HandMenu,
            left_p.center(),
            2.0,
            Align2::CENTER_CENTER,
            "SIN ENEMIGOS",
            0.78,
            INK_SOFT,
            0.0,
            None,
        );
    } else {
        let num_pages = pages.len();
        let page_idx = st.bestiary_page.min(num_pages - 1);
        let page = &pages[page_idx];
        let slot_sel = st.bestiary_idx.min(page.entries.len().saturating_sub(1));

        // --- LEFT PAGE (`Paper1`): Official 4x4 Grid of 16 Enemies / Bosses + Page Arrows! ---
        let left_cx = o.x + 122.0;

        // Top Header inside Paper 1 (`MONSTERS` or `BOSSES`, clickable to jump section!)
        let sec_label = if page.is_boss_page { "BOSSES" } else { "MONSTERS" };
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(left_cx, o.y + 57.0),
            3.0,
            Align2::CENTER_CENTER,
            sec_label,
            0.68,
            if page.is_boss_page { BLOOD_RED } else { GAME_INK },
            0.0,
            Some(164.0),
        );

        // Exact `bestiarymenu.anm2` `Cursor1` & `Cursor2` flanking Paper 1 for page turning!
        let arrow_y = o.y + 148.0;
        let la = Rect::from_center_size(
            Pos2::new(o.x + 26.0 - st.cursor_bob * 0.55, arrow_y),
            Vec2::splat(22.0),
        );
        let ra = Rect::from_center_size(
            Pos2::new(o.x + 218.0 + st.cursor_bob * 0.55, arrow_y),
            Vec2::splat(22.0),
        );
        c.blit_world(
            SpriteRef::BestiaryMenu,
            Some(PxRect::new(480.0, 110.0, 30.0, 30.0)),
            la,
            4.0,
            Color32::WHITE,
            false,
            0.0,
        );
        c.blit_world(
            SpriteRef::BestiaryMenu,
            Some(PxRect::new(480.0, 110.0, 30.0, 30.0)),
            ra,
            4.0,
            Color32::WHITE,
            true,
            0.0,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: la.expand(6.0),
                wz: 4.5,
                action: UiAction::BestiaryPageDelta(-1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            hits.push(Hitbox {
                world_rect: ra.expand(6.0),
                wz: 4.5,
                action: UiAction::BestiaryPageDelta(1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }

        // 4×4 Grid strictly inside `x = 42..202` (160px), `y = 70..222` (152px)!
        let cell_w = 40.0_f32;
        let cell_h = 38.0_f32;
        let grid_x0 = left_cx - cell_w * 2.0;
        let grid_y0 = o.y + 70.0;

        for (slot, entry) in page.entries.iter().enumerate() {
            let col = slot % 4;
            let row = slot / 4;
            let cell_r = Rect::from_min_size(
                Pos2::new(grid_x0 + col as f32 * cell_w, grid_y0 + row as f32 * cell_h),
                Vec2::new(cell_w, cell_h),
            );
            let is_sel = slot == slot_sel;

            // Crisp hand-drawn selection bracket frame for the active entry!
            if is_sel {
                let frame_r = cell_r.shrink(2.0);
                c.draw_rect_filled_world(
                    frame_r,
                    1.5,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 24),
                );
                let br_col = if entry.is_boss { BLOOD_RED } else { GAME_INK };
                let tick = 6.0_f32;
                // 4 hand-inked corner brackets (authentic Isaac sketchbook selector!)
                c.draw_line_world(frame_r.left_top(), frame_r.left_top() + Vec2::new(tick, 0.0), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.left_top(), frame_r.left_top() + Vec2::new(0.0, tick), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.right_top(), frame_r.right_top() + Vec2::new(-tick, 0.0), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.right_top(), frame_r.right_top() + Vec2::new(0.0, tick), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.left_bottom(), frame_r.left_bottom() + Vec2::new(tick, 0.0), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.left_bottom(), frame_r.left_bottom() + Vec2::new(0.0, -tick), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.right_bottom(), frame_r.right_bottom() + Vec2::new(-tick, 0.0), 3.5, 1.4, br_col);
                c.draw_line_world(frame_r.right_bottom(), frame_r.right_bottom() + Vec2::new(0.0, -tick), 3.5, 1.4, br_col);
            }

            let (sp, crop) = resolve_bestiary_portrait(st.anm2, entry.is_boss, entry.portrait);
            let sc_pop = if is_sel { 1.08 } else { 0.96 };
            let icon_r = Rect::from_center_size(
                cell_r.center(),
                Vec2::new(36.0 * sc_pop, 27.0 * sc_pop),
            );
            if entry.seen {
                c.blit_world(
                    sp,
                    Some(crop),
                    icon_r,
                    2.5,
                    if is_sel {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 225)
                    },
                    false,
                    0.0,
                );
            } else {
                // Unencountered monster/boss: faded dark-ink silhouette so missing enemies ARE visible + subtle `?` tag!
                c.blit_world(
                    sp,
                    Some(crop),
                    icon_r,
                    2.4,
                    Color32::from_rgba_unmultiplied(85, 68, 66, if is_sel { 128 } else { 88 }),
                    false,
                    0.0,
                );
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(cell_r.right() - 5.5, cell_r.top() + 6.5),
                    2.8,
                    Align2::CENTER_CENTER,
                    "?",
                    0.62,
                    BLOOD_RED,
                    0.0,
                    None,
                );
            }

            if interactive {
                hits.push(Hitbox {
                    world_rect: cell_r,
                    wz: 3.0,
                    action: UiAction::BestiarySelect(slot),
                    hover_action: Some(UiAction::BestiarySelect(slot)),
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }

        // Clean page indicator at bottom of Paper 1 (clear of bottom tear notch!)
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(left_cx, o.y + 232.0),
            3.0,
            Align2::CENTER_CENTER,
            &format!("PAGE {} / {}", page_idx + 1, num_pages),
            0.72,
            INK_SOFT,
            0.0,
            Some(160.0),
        );

        // --- RIGHT PAGE (`Paper2`): Selected Monster/Boss Name + Illustration + 5 Official Stats! ---
        if let Some(sel) = page.entries.get(slot_sel) {
            let right_cx = o.x + 358.0;

            // Monster Name at top of Paper 2 (official bold proportion!)
            let disp_name = sel.name.to_uppercase();
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(right_cx, o.y + 59.0),
                3.0,
                Align2::CENTER_CENTER,
                &disp_name,
                0.80,
                if sel.is_boss { BLOOD_RED } else { GAME_INK },
                0.0,
                Some(174.0),
            );

            // Large Centered Portrait (`96x72`) when seen, OR faded silhouette + HOW TO FIND when unknown!
            let p_bob = (st.time as f32 * 2.4).sin() * 1.4;
            let (sp, crop) = resolve_bestiary_portrait(st.anm2, sel.is_boss, sel.portrait);
            if sel.seen {
                let hero_r = Rect::from_center_size(
                    Pos2::new(right_cx, o.y + 109.0 + p_bob),
                    Vec2::new(96.0, 72.0),
                );
                c.blit_world(sp, Some(crop), hero_r, 3.0, Color32::WHITE, false, 0.0);
            } else {
                let where_txt =
                    bestiary_how_to_find(sel.entity_type, sel.variant, sel.is_boss, &sel.name);
                let sil_r = Rect::from_center_size(
                    Pos2::new(right_cx, o.y + 92.0 + p_bob * 0.6),
                    Vec2::new(64.0, 48.0),
                );
                c.blit_world(
                    sp,
                    Some(crop),
                    sil_r,
                    2.8,
                    Color32::from_rgba_unmultiplied(85, 68, 66, 130),
                    false,
                    0.0,
                );
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(right_cx, o.y + 120.0),
                    3.0,
                    Align2::CENTER_CENTER,
                    "FALTA DESCUBRIR:",
                    0.56,
                    BLOOD_RED,
                    0.0,
                    Some(170.0),
                );
                c.draw_wrapped_world(
                    FontKind::HandSmall,
                    Rect::from_min_size(Pos2::new(o.x + 272.0, o.y + 126.0), Vec2::new(172.0, 24.0)),
                    3.0,
                    &where_txt,
                    0.52,
                    GAME_INK,
                    true,
                );
            }

            // Thin hand-inked horizontal divider separating portrait from stats
            c.draw_line_world(
                Pos2::new(o.x + 272.0, o.y + 150.0),
                Pos2::new(o.x + 444.0, o.y + 150.0),
                2.5,
                1.0,
                Color32::from_rgba_unmultiplied(55, 43, 45, 95),
            );

            // Exact 5 Official Bestiary Metrics from `stringtable.sta` (`HP`, `ENCOUNTERS`, `KILLS`, `HITS`, `DEATHS`)!
            let r_left = o.x + 272.0;
            let r_right = o.x + 444.0;
            let hp_str = if sel.seen {
                fmt_hp(sel.base_hp, sel.stage_hp)
            } else {
                "?".into()
            };
            let metrics: [(&str, String, Color32); 5] = [
                ("HP", hp_str, GAME_INK),
                ("ENCOUNTERS", fmt_num(sel.encountered as i64), GAME_INK),
                ("KILLS", fmt_num(sel.kills as i64), GAME_INK),
                ("HITS", fmt_num(sel.hits as i64), GAME_INK),
                (
                    "DEATHS",
                    fmt_num(sel.deaths as i64),
                    if sel.deaths > 0 { BLOOD_RED } else { GAME_INK },
                ),
            ];
            for (i, (lbl, val, col)) in metrics.iter().enumerate() {
                let cy = o.y + 162.0 + i as f32 * 16.5;
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(r_left, cy),
                    2.5,
                    Align2::LEFT_CENTER,
                    lbl,
                    0.82,
                    GAME_INK,
                    0.0,
                    None,
                );
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(r_right, cy),
                    2.5,
                    Align2::RIGHT_CENTER,
                    val,
                    0.84,
                    *col,
                    0.0,
                    Some(88.0),
                );
            }
        }
    }

    // Subtle margin cues at bottom-right
    let mut rx = o.x + 472.0;
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        "[/] BUSCAR",
        if st.search_open { BLOOD_RED } else { INK_SOFT },
        interactive,
        UiAction::ToggleSearch,
        None,
        hits,
    );
    rx = paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        &format!("[F] {}", st.bestiary_sort.label()),
        INK_SOFT,
        interactive,
        UiAction::BestiarySortCycle,
        None,
        hits,
    );
    let on_boss_page = pages
        .get(st.bestiary_page.min(pages.len().saturating_sub(1)))
        .map(|p| p.is_boss_page)
        .unwrap_or(false);
    paint_margin_cue(
        c,
        rx,
        o.y + 263.0,
        if on_boss_page { "[TAB] MONSTERS" } else { "[TAB] BOSSES" },
        INK_SOFT,
        interactive,
        UiAction::BestiaryToggleBosses,
        None,
        hits,
    );

    paint_back_cue(c, o, false, interactive, hits);
}


// =============================================================================
// 10. ROOM SCANNER `(960, 0)` — Live Character + Room Items (EID + Character Verdict)!
// =============================================================================
fn sanitize_hand_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'á' | 'Á' | 'à' | 'À' => out.push('A'),
            'é' | 'É' | 'è' | 'È' => out.push('E'),
            'í' | 'Í' | 'ì' | 'Ì' => out.push('I'),
            'ó' | 'Ó' | 'ò' | 'Ò' => out.push('O'),
            'ú' | 'Ú' | 'ù' | 'Ù' | 'ü' | 'Ü' => out.push('U'),
            'ñ' | 'Ñ' => out.push('N'),
            ';' => out.push(','),
            '|' => out.push('-'),
            '"' | '“' | '”' => out.push('\''),
            '—' | '–' => out.push('-'),
            '~' => {}
            '¡' | '¿' => {}
            _ => {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
            }
        }
    }
    out
}

fn short_model_label(model: &str) -> String {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        return "AUTO".into();
    }
    trimmed.to_uppercase()
}

fn paint_scanned_item_icon<C: IsaacCanvas>(
    c: &mut C,
    it: &ScannedItem,
    center: Pos2,
    wz: f32,
    large: bool,
) {
    if let Some(cid) = it.collectible_id {
        let sz = if large { 26.0 } else { 15.0 };
        c.blit_world(
            SpriteRef::Collectible(cid),
            None,
            Rect::from_center_size(center, Vec2::splat(sz)),
            wz,
            Color32::WHITE,
            false,
            0.0,
        );
    } else {
        let sz = if large { 22.0 } else { 12.0 };
        c.blit_world(
            SpriteRef::QuestionMark,
            None,
            Rect::from_center_size(center, Vec2::splat(sz)),
            wz,
            GOLD_WAX,
            false,
            0.0,
        );
    }
}

fn paint_active_char_portrait<C: IsaacCanvas>(
    c: &mut C,
    ch: &ActiveCharacter,
    center: Pos2,
    size: f32,
    wz: f32,
) {
    let sp = if ch.tainted {
        SpriteRef::CharacterMenuAlt
    } else {
        SpriteRef::CharacterMenu
    };
    c.blit_world(
        sp,
        Some(character_portrait_crop(ch.char_id)),
        Rect::from_center_size(center, Vec2::splat(size)),
        wz,
        Color32::WHITE,
        false,
        0.0,
    );
}

fn verdict_style(v: ItemVerdict) -> (&'static str, Color32) {
    match v {
        ItemVerdict::Take => ("TOMAR", GAME_INK),
        ItemVerdict::Situational => ("SITUACIONAL", GOLD_WAX),
        ItemVerdict::Avoid => ("EVITAR", BLOOD_RED),
    }
}

/// Shared EID + Character Verdict renderer used inside both full-screen `RoomScanner` & `Overlay`.
fn paint_eid_and_verdict_body<C: IsaacCanvas>(
    c: &mut C,
    it: &ScannedItem,
    char_opt: Option<&ActiveCharacter>,
    time: f64,
    area: Rect,
    wz: f32,
) {
    let char_name = char_opt
        .map(|ch| ch.name.to_uppercase())
        .unwrap_or_else(|| "TU PERSONAJE".into());

    // 1. Top Header inside detail panel: Icon + Item Name + Stats/ID
    let icon_c = Pos2::new(area.left() + 14.0, area.top() + 14.0);
    paint_scanned_item_icon(c, it, icon_c, wz + 0.4, true);

    let tx_l = area.left() + 33.0;
    let tx_r = area.right();
    let tx_w = (tx_r - tx_l).max(80.0);

    let stats_clean = sanitize_hand_text(&it.stats_line);
    let stats_w = if stats_clean.is_empty() {
        0.0
    } else {
        c.measure_text(FontKind::HandSmall, &stats_clean, 0.42).x.min(92.0) + 6.0
    };
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(tx_l, area.top() + 8.0),
        wz + 0.3,
        Align2::LEFT_CENTER,
        &sanitize_hand_text(&it.name),
        0.48,
        GAME_INK,
        0.0,
        Some((tx_w - stats_w).max(90.0)),
    );
    if !stats_clean.is_empty() {
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(tx_r, area.top() + 8.0),
            wz + 0.3,
            Align2::RIGHT_CENTER,
            &stats_clean,
            0.42,
            GOLD_WAX,
            0.0,
            Some(92.0),
        );
    }

    let mut sub_parts = Vec::new();
    if !it.location.is_empty() {
        sub_parts.push(sanitize_hand_text(&it.location));
    }
    if let Some(ref b) = it.save_badge {
        sub_parts.push(b.clone());
    }
    let sub_line = sub_parts.join("  -  ");
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(tx_l, area.top() + 19.5),
        wz + 0.3,
        Align2::LEFT_CENTER,
        &sub_line,
        0.40,
        if it.save_badge_urgent { BLOOD_RED } else { INK_SOFT },
        0.0,
        Some(tx_w),
    );

    c.draw_line_world(
        Pos2::new(area.left(), area.top() + 28.0),
        Pos2::new(area.right(), area.top() + 28.0),
        wz + 0.2,
        0.9,
        Color32::from_rgba_unmultiplied(55, 43, 45, 100),
    );

    // 2. External Item Descriptions (EID) Bullet List (one crisp bullet per line, just like EID!)
    let eid_top = area.top() + 31.0;
    let verdict_h = 43.0_f32;
    let eid_bottom = (area.bottom() - verdict_h - 3.0).max(eid_top + 16.0);
    if it.eid_bullets.is_empty() {
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_max(Pos2::new(area.left(), eid_top), Pos2::new(area.right(), eid_bottom)),
            wz + 0.3,
            "SIN DESCRIPCION LOCAL - HAZ CLIC PARA CONSULTAR EFECTOS CON OLLAMA.",
            0.42,
            INK_SOFT,
            false,
        );
    } else {
        let mut cy = eid_top;
        let line_h = 8.4_f32;
        for b in it.eid_bullets.iter().take(5) {
            if cy + 6.0 > eid_bottom {
                break;
            }
            let bullet_line = format!("- {}", sanitize_hand_text(b));
            let remaining_h = (eid_bottom - cy).max(line_h);
            let avail_w = area.width();
            let meas_w = c.measure_text(FontKind::HandSmall, &bullet_line, 0.41).x;
            let est_lines = ((meas_w / avail_w.max(20.0)).ceil() as usize).clamp(1, 2);
            let used_h = (est_lines as f32 * line_h).min(remaining_h);
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(avail_w, used_h + 1.0)),
                wz + 0.3,
                &bullet_line,
                0.41,
                GAME_INK,
                false,
            );
            cy += used_h + 1.2;
        }
    }

    // 3. Character Verdict & Reasoning Box at bottom (warm cream card, ZERO green text!)
    let v_rect = Rect::from_min_max(
        Pos2::new(area.left(), area.bottom() - verdict_h),
        Pos2::new(area.right(), area.bottom()),
    );
    let border_col = match it.advice.as_ref().map(|a| a.verdict) {
        Some(ItemVerdict::Avoid) => BLOOD_RED,
        Some(ItemVerdict::Situational) => GOLD_WAX,
        _ => Color32::from_rgba_unmultiplied(55, 43, 45, 185),
    };
    c.draw_rect_filled_world(v_rect, wz + 0.1, Color32::from_rgb(236, 226, 208));
    c.draw_rect_stroke_world(v_rect, wz + 0.3, 1.1, border_col);

    let pad_l = v_rect.left() + 6.0;
    let pad_w = (v_rect.width() - 12.0).max(60.0);

    if it.evaluating {
        let dots = match ((time * 2.5) as usize) % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(pad_l, v_rect.top() + 10.0),
            wz + 0.4,
            Align2::LEFT_CENTER,
            &format!("EVALUANDO PARA {char_name}{dots}"),
            0.42,
            BLOOD_RED,
            0.0,
            Some(pad_w),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(pad_l, v_rect.top() + 25.0),
            wz + 0.4,
            Align2::LEFT_CENTER,
            "ANALIZANDO SINERGIAS Y MECANICAS DEL PERSONAJE CON OLLAMA...",
            0.40,
            INK_SOFT,
            0.0,
            Some(pad_w),
        );
    } else if let Some(ref adv) = it.advice {
        let (v_lbl, v_col) = verdict_style(adv.verdict);
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(pad_l, v_rect.top() + 8.5),
            wz + 0.4,
            Align2::LEFT_CENTER,
            &format!("PARA {char_name}: {v_lbl}"),
            0.43,
            v_col,
            0.0,
            Some(pad_w),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(pad_l, v_rect.top() + 15.0), Vec2::new(pad_w, 26.0)),
            wz + 0.4,
            &sanitize_hand_text(&adv.reasoning),
            0.40,
            GAME_INK,
            false,
        );
    } else {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(pad_l, v_rect.top() + 11.0),
            wz + 0.4,
            Align2::LEFT_CENTER,
            &format!("EVALUAR PARA {char_name}"),
            0.42,
            GAME_INK,
            0.0,
            Some(pad_w),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(pad_l, v_rect.top() + 26.0),
            wz + 0.4,
            Align2::LEFT_CENTER,
            "HAZ CLIC EN ESTE ITEM (O PULSA ENTER) PARA VER SI CONVIENE TOMARLO.",
            0.40,
            INK_SOFT,
            0.0,
            Some(pad_w),
        );
    }
}

fn render_room_scanner_screen<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let o = WorldScreen::RoomScanner.origin();

    c.blit_world(
        SpriteRef::Splashes,
        Some(PxRect::new(192.0, 368.0, 176.0, 160.0)),
        Rect::from_min_size(Pos2::new(o.x + 8.0, o.y + 110.0), Vec2::new(160.0, 146.0)),
        -4.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 130),
        false,
        0.0,
    );

    // =========================================================================
    // LEFT COLUMN (`x = 10..166`): Screenshot Frame + Active Character Card + Controls
    // =========================================================================
    let frame_r = Rect::from_min_size(Pos2::new(o.x + 10.0, o.y + 12.0), Vec2::new(156.0, 94.0));
    c.draw_rect_filled_world(frame_r, 1.5, Color32::from_rgb(236, 226, 214));
    c.draw_rect_stroke_world(frame_r, 2.0, 1.4, GAME_INK);
    c.blit_world(
        SpriteRef::CharacterMenuBg,
        Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
        Rect::from_center_size(Pos2::new(frame_r.center().x, frame_r.top() + 1.0), Vec2::splat(20.0)),
        5.0,
        Color32::WHITE,
        false,
        0.0,
    );

    let thumb_r = Rect::from_min_size(Pos2::new(o.x + 14.0, o.y + 17.0), Vec2::new(148.0, 84.0));
    if st.scan_has_image {
        c.blit_world(SpriteRef::ScanPreview, None, thumb_r, 2.5, Color32::WHITE, false, 0.0);
        c.draw_rect_stroke_world(thumb_r, 3.0, 0.8, Color32::from_rgba_unmultiplied(55, 43, 45, 190));
    } else {
        c.draw_rect_filled_world(thumb_r, 2.2, Color32::from_rgb(46, 36, 36));
        #[cfg(not(target_arch = "wasm32"))]
        let (ph_top, ph_bot) = ("PULSA F8 O F9", "PARA ESCANEAR ITEMS");
        #[cfg(target_arch = "wasm32")]
        let (ph_top, ph_bot) = ("SUBE LOG O PNG", "O ARRASTRA AQUI");
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(thumb_r.center().x, thumb_r.center().y - 10.0),
            3.0,
            Align2::CENTER_CENTER,
            ph_top,
            0.58,
            Color32::from_rgb(235, 222, 208),
            0.0,
            Some(136.0),
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(thumb_r.center().x, thumb_r.center().y + 10.0),
            3.0,
            Align2::CENTER_CENTER,
            ph_bot,
            0.46,
            Color32::from_rgb(196, 174, 162),
            0.0,
            Some(136.0),
        );
    }

    match st.scan_status {
        ScanStatus::Capturing => {
            c.draw_rect_filled_world(thumb_r, 3.5, Color32::from_rgba_unmultiplied(24, 18, 18, 175));
            c.draw_text_world(
                FontKind::HandMenu,
                thumb_r.center(),
                4.0,
                Align2::CENTER_CENTER,
                "CAPTURANDO...",
                0.56,
                Color32::from_rgb(245, 232, 212),
                0.0,
                Some(138.0),
            );
        }
        ScanStatus::Analyzing { model, started_at } => {
            let dots = match ((st.time * 2.5) as usize) % 4 {
                0 => "",
                1 => ".",
                2 => "..",
                _ => "...",
            };
            c.draw_rect_filled_world(thumb_r, 3.5, Color32::from_rgba_unmultiplied(24, 18, 18, 165));
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(thumb_r.center().x, thumb_r.center().y - 8.0),
                4.0,
                Align2::CENTER_CENTER,
                &format!("LEYENDO{dots}"),
                0.54,
                Color32::from_rgb(245, 232, 212),
                0.0,
                Some(138.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(thumb_r.center().x, thumb_r.center().y + 10.0),
                4.0,
                Align2::CENTER_CENTER,
                &format!("{} ({}S)", short_model_label(model), started_at.elapsed().as_secs()),
                0.44,
                Color32::from_rgb(220, 188, 148),
                0.0,
                Some(138.0),
            );
        }
        _ => {}
    }

    if interactive {
        hits.push(Hitbox {
            world_rect: frame_r,
            wz: 4.2,
            action: UiAction::ScanCapture,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // Active Character + Stage Card (`x = 10..166, y = 112..196`)
    let note_r = Rect::from_min_size(Pos2::new(o.x + 10.0, o.y + 112.0), Vec2::new(156.0, 84.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        note_r,
        1.5,
        Color32::WHITE,
        false,
        0.0,
    );

    if let ScanStatus::Error { message, hint } = st.scan_status {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(note_r.center().x, note_r.top() + 16.0),
            3.0,
            Align2::CENTER_CENTER,
            "AVISO OLLAMA",
            0.50,
            BLOOD_RED,
            0.0,
            Some(138.0),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(note_r.left() + 10.0, note_r.top() + 28.0), Vec2::new(136.0, 48.0)),
            3.0,
            &sanitize_hand_text(&format!("{message}. {hint}")),
            0.42,
            GAME_INK,
            false,
        );
    } else if let Some(res) = st.scan_result {
        if let Some(ref ch) = res.character {
            paint_active_char_portrait(c, ch, Pos2::new(note_r.left() + 27.0, note_r.top() + 29.0), 34.0, 3.4);
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(note_r.left() + 48.0, note_r.top() + 17.0),
                3.0,
                Align2::LEFT_CENTER,
                "PERSONAJE:",
                0.40,
                INK_SOFT,
                0.0,
                Some(104.0),
            );
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(note_r.left() + 48.0, note_r.top() + 29.0),
                3.0,
                Align2::LEFT_CENTER,
                &sanitize_hand_text(&ch.name),
                0.52,
                BLOOD_RED,
                0.0,
                Some(104.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(note_r.left() + 48.0, note_r.top() + 41.0),
                3.0,
                Align2::LEFT_CENTER,
                &sanitize_hand_text(&format!("{} - {}", res.stage, res.room_type)),
                0.38,
                GAME_INK,
                0.0,
                Some(104.0),
            );
            c.draw_line_world(
                Pos2::new(note_r.left() + 10.0, note_r.top() + 46.0),
                Pos2::new(note_r.right() - 10.0, note_r.top() + 46.0),
                2.5,
                0.9,
                Color32::from_rgba_unmultiplied(55, 43, 45, 95),
            );
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_min_size(Pos2::new(note_r.left() + 10.0, note_r.top() + 49.0), Vec2::new(136.0, 24.0)),
                3.0,
                &sanitize_hand_text(&ch.traits),
                0.38,
                INK_SOFT,
                false,
            );
        } else {
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(note_r.center().x, note_r.top() + 18.0),
                3.0,
                Align2::CENTER_CENTER,
                &sanitize_hand_text(&res.stage),
                0.50,
                BLOOD_RED,
                0.0,
                Some(138.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(note_r.center().x, note_r.top() + 33.0),
                3.0,
                Align2::CENTER_CENTER,
                &sanitize_hand_text(&res.room_type),
                0.44,
                GAME_INK,
                0.0,
                Some(138.0),
            );
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_min_size(Pos2::new(note_r.left() + 10.0, note_r.top() + 46.0), Vec2::new(136.0, 30.0)),
                3.0,
                "INICIA UNA RUN EN ISAAC PARA DETECTAR TU PERSONAJE AUTOMATICAMENTE.",
                0.40,
                INK_SOFT,
                true,
            );
        }
    } else {
        c.draw_text_world(
            FontKind::HandMenu,
            Pos2::new(note_r.center().x, note_r.top() + 18.0),
            3.0,
            Align2::CENTER_CENTER,
            "ASESOR DE ITEMS",
            0.50,
            GAME_INK,
            0.0,
            Some(138.0),
        );
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(note_r.left() + 10.0, note_r.top() + 32.0), Vec2::new(136.0, 44.0)),
            3.0,
            "DETECTA TU PERSONAJE Y LOS ITEMS DE LA SALA. HAZ CLIC EN UN ITEM PARA VER EFECTOS EID Y SI CONVIENE TOMARLO.",
            0.41,
            INK_SOFT,
            false,
        );
    }

    // Quick Controls (`y = 201..248`)
    let cap_r = Rect::from_min_size(Pos2::new(o.x + 10.0, o.y + 201.0), Vec2::new(76.0, 16.0));
    let open_r = Rect::from_min_size(Pos2::new(o.x + 90.0, o.y + 201.0), Vec2::new(76.0, 16.0));
    let mod_r = Rect::from_min_size(Pos2::new(o.x + 10.0, o.y + 220.0), Vec2::new(156.0, 16.0));

    let busy = matches!(st.scan_status, ScanStatus::Capturing | ScanStatus::Analyzing { .. });
    let draw_cue_pill = |c: &mut C, r: Rect, label: &str, col: Color32| {
        c.draw_rect_filled_world(r, 2.0, Color32::from_rgba_unmultiplied(236, 226, 214, 210));
        c.draw_rect_stroke_world(r, 2.5, 1.0, Color32::from_rgba_unmultiplied(55, 43, 45, 165));
        c.draw_text_world(
            FontKind::HandSmall,
            r.center(),
            3.0,
            Align2::CENTER_CENTER,
            label,
            0.45,
            col,
            0.0,
            Some(r.width() - 6.0),
        );
    };

    #[cfg(not(target_arch = "wasm32"))]
    let cap_lbl = if busy { "OCUPADO..." } else { "[F9] CAPTURAR" };
    #[cfg(target_arch = "wasm32")]
    let cap_lbl = if busy { "OCUPADO..." } else { "[F9] SUBIR LOG" };

    #[cfg(not(target_arch = "wasm32"))]
    let open_lbl = "[A] ABRIR IMG";
    #[cfg(target_arch = "wasm32")]
    let open_lbl = "[A] SUBIR PNG";

    draw_cue_pill(
        c,
        cap_r,
        cap_lbl,
        if busy { INK_SOFT } else { BLOOD_RED },
    );
    draw_cue_pill(c, open_r, open_lbl, GAME_INK);
    let model_btn_txt = match st.install_status {
        ModelInstallStatus::StartingServer => "INICIANDO OLLAMA...".into(),
        ModelInstallStatus::Pulling { completed, total, .. } => {
            if *total > 0 {
                let pct = ((*completed as f64 / *total as f64) * 100.0).clamp(0.0, 100.0) as u32;
                format!("DESCARGANDO MODELO {pct}%...")
            } else {
                "DESCARGANDO MODELO...".into()
            }
        }
        _ if st.scan_ollama_online && !st.scan_model.is_empty() => {
            format!("[M] MODELO: {}", short_model_label(st.scan_model))
        }
        #[cfg(not(target_arch = "wasm32"))]
        _ => "[I] INSTALAR MODELO VISION".into(),
        #[cfg(target_arch = "wasm32")]
        _ => "[R] CONECTAR OLLAMA LOCAL".into(),
    };
    draw_cue_pill(
        c,
        mod_r,
        &model_btn_txt,
        if st.scan_ollama_online && !st.scan_model.is_empty() {
            GAME_INK
        } else {
            BLOOD_RED
        },
    );

    if interactive {
        hits.push(Hitbox {
            world_rect: cap_r,
            wz: 3.5,
            action: UiAction::ScanCapture,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
        hits.push(Hitbox {
            world_rect: open_r,
            wz: 3.5,
            action: UiAction::ScanOpenImage,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
        hits.push(Hitbox {
            world_rect: mod_r,
            wz: 3.5,
            action: if st.scan_ollama_online && !st.scan_model.is_empty() {
                UiAction::ScanCycleModel
            } else {
                UiAction::OnboardingOpen
            },
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    let hk_txt = if st.scan_global_hotkey {
        "GLOBAL X11: F9 FULL / F8 OVERLAY"
    } else {
        "ATAJOS: F9 FULL / F8 OVERLAY"
    };
    #[cfg(target_arch = "wasm32")]
    let hk_txt = "ARRASTRA LOG.TXT O PNG AQUI";
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(o.x + 88.0, o.y + 244.0),
        3.0,
        Align2::CENTER_CENTER,
        hk_txt,
        0.41,
        if st.scan_global_hotkey { GAME_INK } else { INK_SOFT },
        0.0,
        Some(156.0),
    );

    // =========================================================================
    // RIGHT TOP (`x = 172..470, y = 6..118`): Room Items List (Click any item to evaluate!)
    // =========================================================================
    let top_sheet = Rect::from_min_size(Pos2::new(o.x + 172.0, o.y + 6.0), Vec2::new(298.0, 112.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        top_sheet,
        1.0,
        Color32::WHITE,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::CharacterMenuBg,
        Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
        Rect::from_center_size(Pos2::new(top_sheet.center().x, top_sheet.top() + 2.0), Vec2::splat(20.0)),
        5.0,
        Color32::WHITE,
        false,
        0.0,
    );

    let all_items: &[ScannedItem] = st
        .scan_result
        .map(|r| r.items.as_slice())
        .unwrap_or(&[]);
    let per_page = 4usize;
    let num_pages = ((all_items.len() + per_page - 1) / per_page).max(1);
    let page = st.scan_page.min(num_pages - 1);
    let p_start = page * per_page;
    let visible = if all_items.is_empty() {
        &[][..]
    } else {
        &all_items[p_start..(p_start + per_page).min(all_items.len())]
    };
    let sel_idx = if visible.is_empty() {
        0
    } else {
        st.scan_selected.min(visible.len() - 1)
    };

    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(o.x + 184.0, o.y + 21.0),
        3.0,
        Align2::LEFT_CENTER,
        &format!("ITEMS EN SALA ({})", all_items.len()),
        0.48,
        GAME_INK,
        0.0,
        Some(138.0),
    );

    if num_pages > 1 {
        let px = o.x + 432.0;
        let prev_r = Rect::from_center_size(Pos2::new(px - 20.0, o.y + 21.0), Vec2::splat(11.0));
        let next_r = Rect::from_center_size(Pos2::new(px + 20.0, o.y + 21.0), Vec2::splat(11.0));
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
            prev_r,
            3.5,
            GAME_INK,
            false,
            0.0,
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(px, o.y + 21.0),
            3.5,
            Align2::CENTER_CENTER,
            &format!("{}/{}", page + 1, num_pages),
            0.44,
            INK_SOFT,
            0.0,
            None,
        );
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
            next_r,
            3.5,
            GAME_INK,
            false,
            0.0,
        );
        if interactive {
            hits.push(Hitbox {
                world_rect: prev_r.expand(4.0),
                wz: 4.0,
                action: UiAction::ScanPageDelta(-1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            hits.push(Hitbox {
                world_rect: next_r.expand(4.0),
                wz: 4.0,
                action: UiAction::ScanPageDelta(1),
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
    } else {
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(o.x + 458.0, o.y + 21.0),
            3.0,
            Align2::RIGHT_CENTER,
            "CLIC PARA EVALUAR",
            0.42,
            INK_SOFT,
            0.0,
            Some(124.0),
        );
    }

    c.draw_line_world(
        Pos2::new(o.x + 184.0, o.y + 30.0),
        Pos2::new(o.x + 458.0, o.y + 30.0),
        2.5,
        0.9,
        Color32::from_rgba_unmultiplied(55, 43, 45, 110),
    );

    if visible.is_empty() {
        let msg = if st.scan_result.is_some() {
            "NO HAY ITEMS NI TRINKETS SIN RECOGER EN ESTA SALA."
        } else {
            "PULSA F8 (OVERLAY) O F9 (COMPLETA) EN UNA SALA CON ITEMS."
        };
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(o.x + 194.0, o.y + 52.0), Vec2::new(254.0, 38.0)),
            3.0,
            msg,
            0.46,
            INK_SOFT,
            true,
        );
    } else {
        let row_h = 18.0_f32;
        let start_x = o.x + 184.0;
        let start_y = o.y + 34.0;
        let row_w = 274.0_f32;

        for (i, it) in visible.iter().enumerate() {
            let ry = start_y + i as f32 * row_h;
            let row_r = Rect::from_min_size(Pos2::new(start_x, ry), Vec2::new(row_w, row_h - 1.5));
            let is_sel = i == sel_idx;

            if is_sel {
                c.draw_rect_filled_world(
                    row_r.expand2(Vec2::new(2.0, 0.5)),
                    2.0,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 30),
                );
                c.blit_world(
                    SpriteRef::StatsMenu,
                    Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                    Rect::from_center_size(Pos2::new(start_x + 3.0, row_r.center().y), Vec2::splat(8.0)),
                    3.8,
                    GAME_INK,
                    false,
                    0.0,
                );
            }

            paint_scanned_item_icon(c, it, Pos2::new(start_x + 17.0, row_r.center().y), 3.2, false);

            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + 30.0, row_r.center().y),
                3.0,
                Align2::LEFT_CENTER,
                &sanitize_hand_text(&it.name),
                0.54,
                GAME_INK,
                0.0,
                Some(130.0),
            );

            if let Some(ref badge) = it.save_badge {
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(start_x + 214.0, row_r.center().y),
                    3.0,
                    Align2::RIGHT_CENTER,
                    badge,
                    0.44,
                    if it.save_badge_urgent { BLOOD_RED } else { INK_SOFT },
                    0.0,
                    Some(46.0),
                );
            }

            // Right-most tag: Verdict if evaluated, or `...`, or item kind (`PASIVO`/`ACTIVO`/`TRINKET`)
            let (r_txt, r_col) = if it.evaluating {
                ("...", BLOOD_RED)
            } else if let Some(ref adv) = it.advice {
                let (_, col) = verdict_style(adv.verdict);
                (adv.verdict.short_tag(), col)
            } else {
                (it.kind_tag.as_str(), GOLD_WAX)
            };
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + row_w - 2.0, row_r.center().y),
                3.0,
                Align2::RIGHT_CENTER,
                r_txt,
                0.46,
                r_col,
                0.0,
                Some(52.0),
            );

            if interactive {
                hits.push(Hitbox {
                    world_rect: row_r,
                    wz: 3.5,
                    action: UiAction::ScanClickItem(i),
                    hover_action: Some(UiAction::ScanSelect(i)),
                    tooltip: None,
                    secondary_path: None,
                });
            }
        }
    }

    // =========================================================================
    // RIGHT BOTTOM (`x = 172..470, y = 122..262`): EID Details + Character Verdict Card!
    // =========================================================================
    let det_sheet = Rect::from_min_size(Pos2::new(o.x + 172.0, o.y + 122.0), Vec2::new(298.0, 140.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        det_sheet,
        1.5,
        Color32::WHITE,
        false,
        0.0,
    );

    if let Some(it) = visible.get(sel_idx) {
        let inner = Rect::from_min_max(
            Pos2::new(det_sheet.left() + 12.0, det_sheet.top() + 10.0),
            Pos2::new(det_sheet.right() - 12.0, det_sheet.bottom() - 13.0),
        );
        let ch = st.scan_result.and_then(|r| r.character.as_ref());
        paint_eid_and_verdict_body(c, it, ch, st.time, inner, 3.0);
    } else {
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(o.x + 192.0, o.y + 172.0), Vec2::new(258.0, 40.0)),
            3.0,
            "AQUI VERAS LA DESCRIPCION COMPLETA ESTILO EXTERNAL ITEM DESCRIPTIONS Y SI CONVIENE TOMAR EL ITEM CON TU PERSONAJE.",
            0.44,
            INK_SOFT,
            true,
        );
    }

    paint_back_cue(c, o, false, interactive, hits);
}

// =============================================================================
// 10b. QUICK ITEM ADVISOR OVERLAY (Floats cleanly over ANY screen; ESC to close)
// =============================================================================
fn render_room_scanner_overlay<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    hits: &mut Vec<Hitbox>,
) {
    let o = st.active_screen.origin();
    let full_cell = Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H));

    c.draw_rect_filled_world(
        full_cell,
        16.0,
        Color32::from_rgba_unmultiplied(20, 14, 15, 145),
    );
    hits.push(Hitbox {
        world_rect: full_cell,
        wz: 16.5,
        action: UiAction::ScanCloseOverlay,
        hover_action: None,
        tooltip: None,
        secondary_path: None,
    });

    let card_r = Rect::from_min_size(Pos2::new(o.x + 28.0, o.y + 12.0), Vec2::new(424.0, 246.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        card_r,
        18.0,
        Color32::WHITE,
        false,
        0.0,
    );
    hits.push(Hitbox {
        world_rect: card_r,
        wz: 18.2,
        action: UiAction::ScanSelect(st.scan_selected),
        hover_action: None,
        tooltip: None,
        secondary_path: None,
    });

    for px in [o.x + 122.0, o.x + 358.0] {
        c.blit_world(
            SpriteRef::CharacterMenuBg,
            Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
            Rect::from_center_size(Pos2::new(px, card_r.top() + 3.0), Vec2::splat(20.0)),
            21.0,
            Color32::WHITE,
            false,
            0.0,
        );
    }

    // --- TOP BAR: Mini Screenshot + Active Character Portrait + Title + `[F9] COMPLETA` / `[ESC] CERRAR` ---
    let thumb_r = Rect::from_min_size(Pos2::new(o.x + 42.0, o.y + 23.0), Vec2::new(56.0, 32.0));
    c.draw_rect_filled_world(thumb_r.expand(1.2), 18.8, Color32::from_rgb(236, 226, 214));
    c.draw_rect_stroke_world(thumb_r.expand(1.2), 19.2, 1.0, GAME_INK);
    if st.scan_has_image {
        c.blit_world(SpriteRef::ScanPreview, None, thumb_r, 19.0, Color32::WHITE, false, 0.0);
    } else {
        c.draw_rect_filled_world(thumb_r, 19.0, Color32::from_rgb(46, 36, 36));
        c.draw_text_world(
            FontKind::HandSmall,
            thumb_r.center(),
            19.5,
            Align2::CENTER_CENTER,
            "F8",
            0.46,
            Color32::from_rgb(235, 222, 208),
            0.0,
            None,
        );
    }
    hits.push(Hitbox {
        world_rect: thumb_r.expand(2.0),
        wz: 20.5,
        action: UiAction::ScanCapture,
        hover_action: None,
        tooltip: None,
        secondary_path: None,
    });

    let char_opt = st.scan_result.and_then(|r| r.character.as_ref());
    let mut hdr_x = o.x + 106.0;
    if let Some(ch) = char_opt {
        paint_active_char_portrait(c, ch, Pos2::new(o.x + 118.0, o.y + 39.0), 30.0, 19.6);
        hdr_x = o.x + 136.0;
    }

    let (hdr_txt, sub_txt, hdr_col) = match st.scan_status {
        ScanStatus::Capturing => (
            "CAPTURANDO SALA...".into(),
            "LEYENDO PERSONAJE E ITEMS DE LA SALA ACTUAL...".into(),
            GOLD_WAX,
        ),
        ScanStatus::Analyzing { model, .. } => (
            format!("CONSULTANDO {}...", short_model_label(model)),
            "IDENTIFICANDO ITEMS DE LA CAPTURA...".into(),
            GOLD_WAX,
        ),
        ScanStatus::Error { message, hint } => (
            sanitize_hand_text(message),
            sanitize_hand_text(hint),
            BLOOD_RED,
        ),
        _ => {
            if let Some(res) = st.scan_result {
                let ch_lbl = res
                    .character
                    .as_ref()
                    .map(|ch| ch.name.clone())
                    .unwrap_or_else(|| "ISAAC".into());
                (
                    sanitize_hand_text(&format!("{ch_lbl} - {}", res.stage)),
                    sanitize_hand_text(&format!(
                        "{} - HAZ CLIC EN UN ITEM PARA EVALUAR",
                        res.room_type
                    )),
                    BLOOD_RED,
                )
            } else {
                (
                    "ASESOR RAPIDO DE ITEMS".into(),
                    "PULSA F8 PARA DETECTAR TU PERSONAJE Y LOS ITEMS DE LA SALA.".into(),
                    GAME_INK,
                )
            }
        }
    };

    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(hdr_x, o.y + 31.0),
        19.5,
        Align2::LEFT_CENTER,
        &hdr_txt,
        0.50,
        hdr_col,
        0.0,
        Some((o.x + 362.0 - hdr_x).max(120.0)),
    );
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(hdr_x, o.y + 46.0),
        19.5,
        Align2::LEFT_CENTER,
        &sub_txt,
        0.41,
        INK_SOFT,
        0.0,
        Some((o.x + 362.0 - hdr_x).max(120.0)),
    );

    let full_btn = Rect::from_min_size(Pos2::new(o.x + 368.0, o.y + 22.0), Vec2::new(70.0, 15.0));
    let close_btn = Rect::from_min_size(Pos2::new(o.x + 368.0, o.y + 40.0), Vec2::new(70.0, 15.0));
    for (r, lbl, col, act) in [
        (full_btn, "[F9] COMPLETA", GAME_INK, UiAction::ScanExpandFull),
        (close_btn, "[ESC] CERRAR", BLOOD_RED, UiAction::ScanCloseOverlay),
    ] {
        c.draw_rect_filled_world(r, 19.2, Color32::from_rgba_unmultiplied(238, 228, 214, 225));
        c.draw_rect_stroke_world(r, 19.5, 1.0, Color32::from_rgba_unmultiplied(55, 43, 45, 175));
        c.draw_text_world(
            FontKind::HandSmall,
            r.center(),
            19.8,
            Align2::CENTER_CENTER,
            lbl,
            0.41,
            col,
            0.0,
            Some(r.width() - 4.0),
        );
        hits.push(Hitbox {
            world_rect: r,
            wz: 20.5,
            action: act,
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    // --- ITEMS HEADER (`y = 63`) + Pager + `[F8] RE-SCAN` ---
    let all_items: &[ScannedItem] = st
        .scan_result
        .map(|r| r.items.as_slice())
        .unwrap_or(&[]);
    let per_page = 3usize;
    let num_pages = ((all_items.len() + per_page - 1) / per_page).max(1);
    let page = st.scan_page.min(num_pages - 1);
    let p_start = page * per_page;
    let visible = if all_items.is_empty() {
        &[][..]
    } else {
        &all_items[p_start..(p_start + per_page).min(all_items.len())]
    };
    let sel_idx = if visible.is_empty() {
        0
    } else {
        st.scan_selected.min(visible.len() - 1)
    };

    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(o.x + 42.0, o.y + 64.0),
        19.6,
        Align2::LEFT_CENTER,
        &format!("ITEMS EN SALA ({})", all_items.len()),
        0.46,
        GAME_INK,
        0.0,
        Some(150.0),
    );

    if num_pages > 1 {
        let px = o.x + 322.0;
        let prev_r = Rect::from_center_size(Pos2::new(px - 22.0, o.y + 64.0), Vec2::splat(11.0));
        let next_r = Rect::from_center_size(Pos2::new(px + 22.0, o.y + 64.0), Vec2::splat(11.0));
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(0.0, 64.0, 32.0, 32.0)),
            prev_r,
            19.8,
            GAME_INK,
            false,
            0.0,
        );
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(px, o.y + 64.0),
            19.6,
            Align2::CENTER_CENTER,
            &format!("{}/{}", page + 1, num_pages),
            0.46,
            INK_SOFT,
            0.0,
            None,
        );
        c.blit_world(
            SpriteRef::SecretsComponents,
            Some(PxRect::new(32.0, 64.0, 32.0, 32.0)),
            next_r,
            19.8,
            GAME_INK,
            false,
            0.0,
        );
        hits.push(Hitbox {
            world_rect: prev_r.expand(4.0),
            wz: 20.5,
            action: UiAction::ScanPageDelta(-1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
        hits.push(Hitbox {
            world_rect: next_r.expand(4.0),
            wz: 20.5,
            action: UiAction::ScanPageDelta(1),
            hover_action: None,
            tooltip: None,
            secondary_path: None,
        });
    }

    let rescan_r = Rect::from_min_size(Pos2::new(o.x + 368.0, o.y + 57.0), Vec2::new(70.0, 13.0));
    c.draw_text_world(
        FontKind::HandSmall,
        Pos2::new(o.x + 438.0, o.y + 64.0),
        19.6,
        Align2::RIGHT_CENTER,
        "[F8] RE-SCAN",
        0.43,
        TEAR_BLUE,
        0.0,
        Some(70.0),
    );
    hits.push(Hitbox {
        world_rect: rescan_r,
        wz: 20.5,
        action: UiAction::ScanCapture,
        hover_action: None,
        tooltip: None,
        secondary_path: None,
    });

    c.draw_line_world(
        Pos2::new(o.x + 42.0, o.y + 72.0),
        Pos2::new(o.x + 438.0, o.y + 72.0),
        19.4,
        1.0,
        Color32::from_rgba_unmultiplied(55, 43, 45, 110),
    );

    // --- ITEMS LIST (`y = 76..126`, 3 rows x 16.5px) ---
    if visible.is_empty() {
        let msg = if st.scan_result.is_some() {
            "NO SE DETECTARON ITEMS SIN RECOGER EN ESTA SALA."
        } else {
            "PULSA F8 EN UNA SALA CON ITEMS PARA VER SUS EFECTOS EID Y VEREDICTO."
        };
        c.draw_wrapped_world(
            FontKind::HandSmall,
            Rect::from_min_size(Pos2::new(o.x + 56.0, o.y + 92.0), Vec2::new(368.0, 28.0)),
            19.6,
            msg,
            0.46,
            INK_SOFT,
            true,
        );
    } else {
        let row_h = 16.5_f32;
        let start_x = o.x + 44.0;
        let start_y = o.y + 75.0;
        let row_w = 392.0_f32;

        for (i, it) in visible.iter().enumerate() {
            let ry = start_y + i as f32 * row_h;
            let row_r = Rect::from_min_size(Pos2::new(start_x, ry), Vec2::new(row_w, row_h - 1.4));
            let is_sel = i == sel_idx;

            if is_sel {
                c.draw_rect_filled_world(
                    row_r.expand2(Vec2::new(2.0, 0.5)),
                    19.1,
                    Color32::from_rgba_unmultiplied(55, 43, 45, 30),
                );
                c.blit_world(
                    SpriteRef::StatsMenu,
                    Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                    Rect::from_center_size(Pos2::new(start_x + 3.0, row_r.center().y), Vec2::splat(7.5)),
                    19.9,
                    GAME_INK,
                    false,
                    0.0,
                );
            }

            paint_scanned_item_icon(c, it, Pos2::new(start_x + 17.0, row_r.center().y), 19.6, false);

            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + 30.0, row_r.center().y),
                19.6,
                Align2::LEFT_CENTER,
                &sanitize_hand_text(&it.name),
                0.52,
                GAME_INK,
                0.0,
                Some(142.0),
            );

            if !it.location.is_empty() {
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(start_x + 178.0, row_r.center().y),
                    19.6,
                    Align2::LEFT_CENTER,
                    &sanitize_hand_text(&it.location),
                    0.43,
                    INK_SOFT,
                    0.0,
                    Some(96.0),
                );
            }

            if let Some(ref badge) = it.save_badge {
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(start_x + 328.0, row_r.center().y),
                    19.6,
                    Align2::RIGHT_CENTER,
                    badge,
                    0.43,
                    if it.save_badge_urgent { BLOOD_RED } else { INK_SOFT },
                    0.0,
                    Some(46.0),
                );
            }

            let (r_txt, r_col) = if it.evaluating {
                ("...", BLOOD_RED)
            } else if let Some(ref adv) = it.advice {
                let (_, col) = verdict_style(adv.verdict);
                (adv.verdict.short_tag(), col)
            } else {
                (it.kind_tag.as_str(), GOLD_WAX)
            };
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(start_x + row_w - 2.0, row_r.center().y),
                19.6,
                Align2::RIGHT_CENTER,
                r_txt,
                0.45,
                r_col,
                0.0,
                Some(52.0),
            );

            hits.push(Hitbox {
                world_rect: row_r,
                wz: 20.5,
                action: UiAction::ScanClickItem(i),
                hover_action: Some(UiAction::ScanSelect(i)),
                tooltip: None,
                secondary_path: None,
            });
        }
    }

    // --- BOTTOM EID + CHARACTER VERDICT PANEL (`x = 42..438, y = 130..244`) ---
    let det_area = Rect::from_min_max(Pos2::new(o.x + 42.0, o.y + 130.0), Pos2::new(o.x + 438.0, o.y + 244.0));
    if let Some(it) = visible.get(sel_idx) {
        paint_eid_and_verdict_body(c, it, char_opt, st.time, det_area, 19.4);
    } else {
        c.draw_rect_filled_world(det_area, 19.2, Color32::from_rgb(235, 224, 206));
        c.draw_rect_stroke_world(det_area, 19.5, 1.0, Color32::from_rgba_unmultiplied(55, 43, 45, 160));
        c.draw_text_world(
            FontKind::HandSmall,
            det_area.center(),
            19.8,
            Align2::CENTER_CENTER,
            "SELECCIONA UN ITEM PARA VER SU FICHA EID Y VEREDICTO PARA TU PERSONAJE",
            0.44,
            INK_SOFT,
            0.0,
            Some(372.0),
        );
    }
}

// =============================================================================
// 10c. FIRST-RUN ONBOARDING MODAL (Auto-Install & Configure Ollama Vision Model!)
// =============================================================================
fn render_onboarding_modal<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    hits: &mut Vec<Hitbox>,
) {
    let o = st.active_screen.origin();
    let full_cell = Rect::from_min_size(o, Vec2::new(CELL_W, CELL_H));

    // Dim backdrop
    c.draw_rect_filled_world(
        full_cell,
        22.0,
        Color32::from_rgba_unmultiplied(18, 12, 13, 172),
    );

    // Centered official parchment (`368 x 218`, aspect `1.69` vs `1.74` native)
    let card_r = Rect::from_min_size(Pos2::new(o.x + 56.0, o.y + 24.0), Vec2::new(368.0, 222.0));
    c.blit_world(
        SpriteRef::EndingsPaper,
        Some(PxRect::new(4.0, 4.0, 404.0, 232.0)),
        card_r,
        24.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Two thumbtack pins
    for px in [o.x + 136.0, o.x + 344.0] {
        c.blit_world(
            SpriteRef::CharacterMenuBg,
            Some(PxRect::new(480.0, 0.0, 32.0, 32.0)),
            Rect::from_center_size(Pos2::new(px, card_r.top() + 3.0), Vec2::splat(20.0)),
            27.0,
            Color32::WHITE,
            false,
            0.0,
        );
    }

    let cx = card_r.center().x;

    // Header
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(cx, o.y + 44.0),
        25.5,
        Align2::CENTER_CENTER,
        "ESCANER DE SALA EN VIVO (100% LOCAL)",
        0.54,
        BLOOD_RED,
        0.0,
        Some(334.0),
    );
    c.draw_wrapped_world(
        FontKind::HandSmall,
        Rect::from_min_size(Pos2::new(o.x + 76.0, o.y + 55.0), Vec2::new(328.0, 24.0)),
        25.5,
        "QUIERES INSTALAR Y CONFIGURAR UN MODELO DE VISION LOCAL EN OLLAMA PARA ANALIZAR TUS SALAS CON F8 (OVERLAY) O F9?",
        0.44,
        GAME_INK,
        true,
    );
    c.draw_line_world(
        Pos2::new(o.x + 74.0, o.y + 82.0),
        Pos2::new(o.x + 406.0, o.y + 82.0),
        25.2,
        1.0,
        Color32::from_rgba_unmultiplied(55, 43, 45, 110),
    );

    let draw_btn = |c: &mut C, r: Rect, label: &str, col: Color32, accent: bool| {
        let fill = if accent {
            Color32::from_rgb(242, 232, 214)
        } else {
            Color32::from_rgb(232, 224, 214)
        };
        let border = if accent {
            BLOOD_RED
        } else {
            Color32::from_rgba_unmultiplied(55, 43, 45, 175)
        };
        c.draw_rect_filled_world(r, 25.2, fill);
        c.draw_rect_stroke_world(r, 25.5, if accent { 1.4 } else { 1.0 }, border);
        c.draw_text_world(
            FontKind::HandSmall,
            r.center(),
            26.0,
            Align2::CENTER_CENTER,
            label,
            0.48,
            col,
            0.0,
            Some(r.width() - 8.0),
        );
    };

    match st.install_status {
        ModelInstallStatus::StartingServer | ModelInstallStatus::Pulling { .. } => {
            let (model_name, status_txt, completed, total) = match st.install_status {
                ModelInstallStatus::StartingServer => (
                    RECOMMENDED_VISION_MODELS
                        .get(st.onboarding_model_idx)
                        .unwrap_or(&RECOMMENDED_VISION_MODELS[0])
                        .0,
                    "INICIANDO SERVIDOR LOCAL OLLAMA...".to_string(),
                    0u64,
                    0u64,
                ),
                ModelInstallStatus::Pulling {
                    model,
                    status_text,
                    completed,
                    total,
                } => (model.as_str(), sanitize_hand_text(status_text), *completed, *total),
                _ => ("", String::new(), 0, 0),
            };

            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(cx, o.y + 96.0),
                25.5,
                Align2::CENTER_CENTER,
                &format!("DESCARGANDO {}", model_name.to_uppercase()),
                0.56,
                GAME_INK,
                0.0,
                Some(326.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(cx, o.y + 111.0),
                25.5,
                Align2::CENTER_CENTER,
                &status_txt,
                0.45,
                INK_SOFT,
                0.0,
                Some(326.0),
            );

            // Pixel-art hand-inked progress bar (`x = 84..396, y = 123..143`)
            let bar_r = Rect::from_min_size(Pos2::new(o.x + 84.0, o.y + 123.0), Vec2::new(312.0, 20.0));
            c.draw_rect_filled_world(bar_r, 25.0, Color32::from_rgb(236, 226, 210));
            c.draw_rect_stroke_world(bar_r, 25.6, 1.4, GAME_INK);

            let inner = bar_r.shrink(2.5);
            let progress_lbl = if total > 0 {
                let frac = (completed as f32 / total as f32).clamp(0.0, 1.0);
                let fill_r = Rect::from_min_size(inner.min, Vec2::new(inner.width() * frac, inner.height()));
                c.draw_rect_filled_world(fill_r, 25.3, BLOOD_RED);
                let pct = (frac * 100.0).round() as u32;
                let mb_done = completed / (1024 * 1024);
                let mb_tot = total / (1024 * 1024);
                format!("{pct}%  ({mb_done} / {mb_tot} MB)")
            } else {
                let phase = ((st.time as f32 * 0.65) % 1.0).clamp(0.0, 1.0);
                let seg_w = inner.width() * 0.28;
                let seg_x = inner.left() + (inner.width() - seg_w) * phase;
                let fill_r = Rect::from_min_size(Pos2::new(seg_x, inner.top()), Vec2::new(seg_w, inner.height()));
                c.draw_rect_filled_world(fill_r, 25.3, GOLD_WAX);
                "PREPARANDO DESCARGA...".to_string()
            };
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(cx, o.y + 153.0),
                25.5,
                Align2::CENTER_CENTER,
                &progress_lbl,
                0.48,
                GAME_INK,
                0.0,
                Some(312.0),
            );

            let bg_btn = Rect::from_center_size(Pos2::new(cx, o.y + 183.0), Vec2::new(210.0, 22.0));
            draw_btn(c, bg_btn, "[ESC] CONTINUAR EN 2DO PLANO", GAME_INK, false);
            hits.push(Hitbox {
                world_rect: bg_btn,
                wz: 27.0,
                action: UiAction::OnboardingDismiss,
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(cx, o.y + 206.0),
                25.5,
                Align2::CENTER_CENTER,
                "SE GUARDARA AUTOMATICAMENTE EN CONFIG AL TERMINAR.",
                0.41,
                INK_SOFT,
                0.0,
                Some(312.0),
            );
        }
        ModelInstallStatus::Done { model } => {
            c.draw_text_world(
                FontKind::HandMenu,
                Pos2::new(cx, o.y + 106.0),
                25.5,
                Align2::CENTER_CENTER,
                "MODELO INSTALADO Y CONFIGURADO!",
                0.56,
                BLOOD_RED,
                0.0,
                Some(326.0),
            );
            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(cx, o.y + 126.0),
                25.5,
                Align2::CENTER_CENTER,
                &format!("ACTIVO EN OLLAMA: {}", model.to_uppercase()),
                0.50,
                GAME_INK,
                0.0,
                Some(326.0),
            );
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_min_size(Pos2::new(o.x + 80.0, o.y + 142.0), Vec2::new(320.0, 28.0)),
                25.5,
                "YA PUEDES PULSAR F8 (OVERLAY RAPIDO) O F9 (PANTALLA COMPLETA) EN CUALQUIER SALA DE ISAAC.",
                0.45,
                INK_SOFT,
                true,
            );
            let ok_btn = Rect::from_center_size(Pos2::new(cx, o.y + 190.0), Vec2::new(196.0, 24.0));
            draw_btn(c, ok_btn, "[ENTER] EMPEZAR A JUGAR", BLOOD_RED, true);
            hits.push(Hitbox {
                world_rect: ok_btn,
                wz: 27.0,
                action: UiAction::OnboardingDismiss,
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
        }
        ModelInstallStatus::Idle | ModelInstallStatus::Failed { .. } => {
            // Model radio cards
            for (idx, &(m_name, m_desc)) in RECOMMENDED_VISION_MODELS.iter().enumerate() {
                let row_y = o.y + 92.0 + idx as f32 * 26.0;
                let row_r = Rect::from_min_size(Pos2::new(o.x + 78.0, row_y), Vec2::new(324.0, 22.0));
                let sel = idx == st.onboarding_model_idx;
                c.draw_rect_filled_world(
                    row_r,
                    25.0,
                    if sel {
                        Color32::from_rgba_unmultiplied(55, 43, 45, 28)
                    } else {
                        Color32::from_rgba_unmultiplied(235, 226, 212, 120)
                    },
                );
                c.draw_rect_stroke_world(
                    row_r,
                    25.2,
                    if sel { 1.2 } else { 0.8 },
                    if sel {
                        BLOOD_RED
                    } else {
                        Color32::from_rgba_unmultiplied(55, 43, 45, 95)
                    },
                );
                if sel {
                    c.blit_world(
                        SpriteRef::StatsMenu,
                        Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
                        Rect::from_center_size(Pos2::new(row_r.left() + 10.0, row_r.center().y), Vec2::splat(8.5)),
                        25.8,
                        BLOOD_RED,
                        false,
                        0.0,
                    );
                }
                c.draw_text_world(
                    FontKind::HandMenu,
                    Pos2::new(row_r.left() + 20.0, row_r.center().y),
                    25.6,
                    Align2::LEFT_CENTER,
                    &m_name.to_uppercase(),
                    0.48,
                    if sel { BLOOD_RED } else { GAME_INK },
                    0.0,
                    Some(118.0),
                );
                c.draw_text_world(
                    FontKind::HandSmall,
                    Pos2::new(row_r.right() - 8.0, row_r.center().y),
                    25.6,
                    Align2::RIGHT_CENTER,
                    m_desc,
                    0.44,
                    INK_SOFT,
                    0.0,
                    Some(184.0),
                );
                hits.push(Hitbox {
                    world_rect: row_r,
                    wz: 27.0,
                    action: UiAction::OnboardingSelectModel(idx),
                    hover_action: None,
                    tooltip: None,
                    secondary_path: None,
                });
            }

            // Status / Error line
            let (status_line, status_col) = if let ModelInstallStatus::Failed { message } = st.install_status {
                (sanitize_hand_text(message), BLOOD_RED)
            } else if st.scan_ollama_online {
                (
                    "OLLAMA ACTIVO: SE DESCARGARA Y CONFIGURARA AUTOMATICAMENTE.".into(),
                    GAME_INK,
                )
            } else if st.scan_ollama_installed {
                (
                    "OLLAMA INSTALADO: ARRANCAREMOS EL SERVIDOR Y DESCARGAREMOS EL MODELO.".into(),
                    GOLD_WAX,
                )
            } else {
                (
                    "NO SE DETECTO 'ollama'. INSTALALO PRIMERO (pacman -S ollama-rocm).".into(),
                    BLOOD_RED,
                )
            };
            c.draw_wrapped_world(
                FontKind::HandSmall,
                Rect::from_min_size(Pos2::new(o.x + 78.0, o.y + 146.0), Vec2::new(324.0, 24.0)),
                25.5,
                &status_line,
                0.44,
                status_col,
                true,
            );

            // Primary / Secondary Action Buttons
            let inst_btn = Rect::from_min_size(Pos2::new(o.x + 78.0, o.y + 174.0), Vec2::new(194.0, 24.0));
            let skip_btn = Rect::from_min_size(Pos2::new(o.x + 280.0, o.y + 174.0), Vec2::new(122.0, 24.0));
            draw_btn(c, inst_btn, "[ENTER] INSTALAR Y CONFIGURAR", BLOOD_RED, true);
            draw_btn(c, skip_btn, "[ESC] AHORA NO", GAME_INK, false);

            hits.push(Hitbox {
                world_rect: inst_btn,
                wz: 27.0,
                action: UiAction::OnboardingStartInstall,
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });
            hits.push(Hitbox {
                world_rect: skip_btn,
                wz: 27.0,
                action: UiAction::OnboardingDismiss,
                hover_action: None,
                tooltip: None,
                secondary_path: None,
            });

            c.draw_text_world(
                FontKind::HandSmall,
                Pos2::new(cx, o.y + 209.0),
                25.5,
                Align2::CENTER_CENTER,
                "SI ELIGES 'AHORA NO', SIEMPRE PODRAS INSTALARLO DESDE EL ESCANER [I].",
                0.41,
                INK_SOFT,
                0.0,
                Some(312.0),
            );
        }
    }
}

// =============================================================================
// SHARED WORLD-SPACE OFFICIAL WIDGET HELPERS
// =============================================================================

/// Word-wrap a short uppercase guide into at most `max_lines` lines fitting `max_w` (for tilted slips).
fn wrap_short_lines<C: IsaacCanvas>(
    c: &C,
    font: FontKind,
    text: &str,
    scale: f32,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty() && c.measure_text(font, &candidate, scale).x > max_w {
            lines.push(cur);
            cur = word.to_string();
            if lines.len() + 1 >= max_lines {
                // Keep remaining words on the last line (draw_text_world will trim cleanly if needed)
            }
        } else {
            cur = candidate;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max_lines {
        let tail = lines[max_lines - 1..].join(" ");
        lines.truncate(max_lines - 1);
        lines.push(tail);
    }
    lines
}

/// Authentic hand-drawn ragged pale pink-grey paper strip matching `saveselectmenu.png`,
/// with the same hover lift, brightness, subtle tilt, bobbing Isaac cursor, and click dip!
fn paint_save_paper_strip<C: IsaacCanvas>(
    c: &mut C,
    rect: Rect,
    wz: f32,
    label: &str,
    active: bool,
    hover: f32,
    press: f32,
    cursor_bob: f32,
) {
    let y_off = -3.5 * hover + 2.5 * press;
    let draw_r = rect.translate(Vec2::new(0.0, y_off));
    let rot = -0.015 * hover + 0.01 * press;

    // Brighten smoothly on hover just like the 3 Save Cards (`0.84 -> 1.00`)!
    let bright = (0.84 + 0.16 * hover - 0.08 * press).clamp(0.72, 1.0);
    let (base_r, base_g, base_b) = if active {
        (252.0, 212.0, 206.0)
    } else {
        (246.0, 238.0, 240.0)
    };
    let strip_tint = Color32::from_rgb(
        (base_r * bright) as u8,
        (base_g * bright) as u8,
        (base_b * bright) as u8,
    );

    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(8.0, 185.0, 354.0, 68.0)),
        draw_r,
        wz,
        strip_tint,
        false,
        rot,
    );

    let text_center = Pos2::new(
        draw_r.center().x + 3.0 * hover,
        draw_r.top() + draw_r.height() * 0.44,
    );
    let label_col = if active || hover > 0.45 {
        BLOOD_RED
    } else {
        GAME_INK
    };

    if hover > 0.15 {
        let cur_a = (hover * 255.0).clamp(0.0, 255.0) as u8;
        let cur_r = Rect::from_center_size(
            Pos2::new(draw_r.left() + 13.0 + cursor_bob * 0.45, text_center.y),
            Vec2::splat(9.5),
        );
        c.blit_world(
            SpriteRef::StatsMenu,
            Some(PxRect::new(234.0, 24.0, 19.0, 21.0)),
            cur_r,
            wz + 0.6,
            Color32::from_rgba_unmultiplied(BLOOD_RED.r(), BLOOD_RED.g(), BLOOD_RED.b(), cur_a),
            false,
            rot,
        );
    }

    c.draw_text_world(
        FontKind::HandSmall,
        text_center,
        wz + 0.5,
        Align2::CENTER_CENTER,
        label,
        0.74,
        label_col,
        rot,
        Some(draw_r.width() - 22.0),
    );
}

/// Official handwritten `0..9` counter digits from `statsmenu.png` (`statsmenu.anm2` Layer 7)!
#[allow(dead_code)]
fn paint_stats_counter_digits<C: IsaacCanvas>(
    c: &mut C,
    right_center: Pos2,
    wz: f32,
    value: u64,
) {
    let s = value.to_string();
    let adv = 9.5_f32;
    let total_w = (s.len().saturating_sub(1) as f32) * adv + 16.0;
    let mut x = right_center.x - total_w;
    for ch in s.chars() {
        let d = ch.to_digit(10).unwrap_or(0) as usize;
        let (cx, cy) = match d {
            0 => (208.0, 64.0),
            1 => (224.0, 64.0),
            2 => (240.0, 64.0),
            3 => (208.0, 80.0),
            4 => (224.0, 80.0),
            5 => (240.0, 80.0),
            6 => (208.0, 96.0),
            7 => (224.0, 96.0),
            8 => (240.0, 96.0),
            _ => (208.0, 112.0),
        };
        c.blit_world(
            SpriteRef::StatsMenu,
            Some(PxRect::new(cx, cy, 16.0, 16.0)),
            Rect::from_min_size(Pos2::new(x, right_center.y - 8.0), Vec2::splat(16.0)),
            wz,
            Color32::WHITE,
            false,
            0.0,
        );
        x += adv;
    }
}

/// Exact 1:1 official `difficultywidget.anm2` (`Unlocked` animation) pixel coordinates!
fn paint_world_difficulty_widget<C: IsaacCanvas>(
    c: &mut C,
    origin: Pos2,
    wz: f32,
    ch: &CharacterMarks,
    tainted: bool,
    diff_idx: usize,
) {
    let tint = if tainted {
        Color32::from_rgb(205, 178, 174)
    } else {
        Color32::WHITE
    };
    let greed_done = ch
        .marks
        .iter()
        .find(|(m, _)| m.kind == MarkKind::Greed)
        .map(|(_, l)| *l)
        .unwrap_or(0);

    // Exact 1:1 `difficultywidget.anm2` (`Unlocked`) offsets relative to Paper top-left (`120x96`):
    // Paper `(128,0,120,96)` at `pos=(-10,0)` -> every layer offset = `layer_pos + (10, 0)`!
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(128.0, 0.0, 120.0, 96.0)),
        Rect::from_min_size(origin, Vec2::new(120.0, 96.0)),
        wz,
        tint,
        false,
        0.0,
    );
    // Text1: NORMAL `(0, 96, 80, 32)` at `pos=(17, 24)` -> `origin + (27, 24)`
    let norm_a = if diff_idx == 0 {
        255
    } else if ch.normal_done > 0 {
        200
    } else {
        130
    };
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(0.0, 96.0, 80.0, 32.0)),
        Rect::from_min_size(origin + Vec2::new(27.0, 24.0), Vec2::new(80.0, 32.0)),
        wz + 0.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, norm_a),
        false,
        0.0,
    );
    // Text2: HARD `(80, 96, 48, 32)` at `pos=(18, 40)` -> `origin + (28, 40)`
    let hard_a = if diff_idx == 1 { 255 } else { 175 };
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(80.0, 96.0, 48.0, 32.0)),
        Rect::from_min_size(origin + Vec2::new(28.0, 40.0), Vec2::new(48.0, 32.0)),
        wz + 0.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, hard_a),
        false,
        0.0,
    );
    // Pentagram `(112, 16, 16, 16)` at `pos=(68, 52)` -> `origin + (78, 52)`
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(112.0, 16.0, 16.0, 16.0)),
        Rect::from_min_size(origin + Vec2::new(78.0, 52.0), Vec2::splat(16.0)),
        wz + 0.5,
        if ch.hard_done > 0 {
            Color32::from_rgb(190, 36, 36)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 160)
        },
        false,
        0.0,
    );
    // Text3: GREED `(128, 96, 64, 32)` at `pos=(12, 60)` -> `origin + (22, 60)`
    let greed_a = if diff_idx == 2 || greed_done > 0 { 255 } else { 130 };
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(128.0, 96.0, 64.0, 32.0)),
        Rect::from_min_size(origin + Vec2::new(22.0, 60.0), Vec2::new(64.0, 32.0)),
        wz + 0.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, greed_a),
        false,
        0.0,
    );
    // Coin `(112, 32, 16, 16)` at `pos=(69, 68)` -> `origin + (79, 68)`
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(112.0, 32.0, 16.0, 16.0)),
        Rect::from_min_size(origin + Vec2::new(79.0, 68.0), Vec2::splat(16.0)),
        wz + 0.5,
        Color32::from_rgba_unmultiplied(255, 255, 255, greed_a),
        false,
        0.0,
    );
    // Exact 1:1 `difficultywidget.anm2` (`Unlocked`) Cursor `(112, 0, 16, 16)` positions!
    // Frame 0 (NORMAL): (7+10, 23) = (17, 23)
    // Frame 1 (HARD):   (5+10, 43) = (15, 43)
    // Frame 2 (GREED):  (1+10, 60) = (11, 60) -> completely clear of `G` in GREED!
    let (cur_x, cur_y) = match diff_idx {
        0 => (17.0, 23.0),
        2 => (11.0, 60.0),
        _ => (15.0, 43.0),
    };
    c.blit_world(
        SpriteRef::DifficultyWidget,
        Some(PxRect::new(112.0, 0.0, 16.0, 16.0)),
        Rect::from_min_size(origin + Vec2::new(cur_x, cur_y), Vec2::splat(16.0)),
        wz + 0.8,
        Color32::WHITE,
        false,
        0.0,
    );
}

/// Authentic pixel-art Search Banner rendered on top of the active screen using official
/// `collectionmenu.png` tan paper `(8, 185, 354, 68)` at exact 1:1 aspect ratio + `HandSmall` ink!
fn render_world_search_bar<C: IsaacCanvas>(
    c: &mut C,
    st: &WorldSnapshot<'_>,
    hits: &mut Vec<Hitbox>,
) {
    let o = st.active_screen.origin();
    let (query, hint) = match st.active_screen {
        WorldScreen::StuffIFound => (st.items_search, "BUSCAR OBJETO..."),
        WorldScreen::Secrets => (st.achs_search, "BUSCAR SECRET..."),
        WorldScreen::Challenges => (st.challenges_search, "BUSCAR DESAFIO..."),
        _ => (st.bestiary_search, "BUSCAR ENEMIGO..."),
    };

    // Exact native 354:68 aspect ratio (`186 x 35.7`), clearing top thumbtacks & first item row cleanly!
    let bar_y = match st.active_screen {
        WorldScreen::StuffIFound => o.y + 42.0,
        _ => o.y + 243.0,
    };
    let bar_r = Rect::from_center_size(Pos2::new(o.x + 240.0, bar_y), Vec2::new(186.0, 35.7));
    c.blit_world(
        SpriteRef::CollectionMenu,
        Some(PxRect::new(8.0, 185.0, 354.0, 68.0)),
        bar_r,
        12.0,
        Color32::WHITE,
        false,
        0.0,
    );

    // Cream interior sits strictly inside `top + 6 .. bottom - 9` (`center_y = top + 15.5`)!
    let text_y = bar_r.top() + 15.5;
    let text_x = bar_r.left() + 14.0;
    let blink_on = ((st.time * 2.2) as u64) % 2 == 0;
    let caret_x = if query.is_empty() {
        c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(text_x + 4.0, text_y),
            12.5,
            Align2::LEFT_CENTER,
            hint,
            0.64,
            INK_MUTED,
            0.0,
            Some(138.0),
        );
        text_x
    } else {
        let up = query.to_uppercase();
        let drawn = c.draw_text_world(
            FontKind::HandSmall,
            Pos2::new(text_x, text_y),
            12.5,
            Align2::LEFT_CENTER,
            &up,
            0.68,
            GAME_INK,
            0.0,
            Some(140.0),
        );
        (drawn.right() + 2.0).min(bar_r.right() - 26.0)
    };
    if blink_on {
        c.draw_line_world(
            Pos2::new(caret_x, text_y - 5.0),
            Pos2::new(caret_x, text_y + 5.0),
            12.8,
            1.35,
            GAME_INK,
        );
    }

    // Crisp hand-inked `X` close button inside right end of banner
    let close_r = Rect::from_center_size(Pos2::new(bar_r.right() - 15.0, text_y), Vec2::splat(16.0));
    c.draw_text_world(
        FontKind::HandSmall,
        close_r.center(),
        12.5,
        Align2::CENTER_CENTER,
        "X",
        0.68,
        BLOOD_RED,
        0.0,
        None,
    );
    hits.push(Hitbox {
        world_rect: close_r.expand(4.0),
        wz: 13.0,
        action: UiAction::ToggleSearch,
        hover_action: None,
        tooltip: None,
        secondary_path: None,
    });
}

fn paint_world_postit<C: IsaacCanvas>(
    c: &mut C,
    rect: Rect,
    wz: f32,
    ch: &CharacterMarks,
    edition: Edition,
    interactive: bool,
    hits: &mut Vec<Hitbox>,
) {
    let placed = fit_rect_aspect(rect, 1.0);
    let del_lvl = ch
        .marks
        .iter()
        .find(|(m, _)| m.kind == MarkKind::Delirium)
        .map(|(_, l)| *l)
        .unwrap_or(0);
    let paper_x = if ch.tainted { 96.0 } else { 0.0 };
    let paper_y = match del_lvl {
        2 => 224.0,
        1 => 128.0,
        _ => 0.0,
    };
    c.blit_world(
        SpriteRef::CompletionWidget,
        Some(PxRect::new(paper_x, paper_y, 96.0, 96.0)),
        placed,
        wz,
        Color32::WHITE,
        false,
        0.0,
    );

    let sc = placed.width() / 96.0;
    for &(kind, x_crop, px, py) in REAL_POSTIT_MARKS {
        let Some(&(mdef, lvl)) = ch.marks.iter().find(|(m, _)| m.kind == kind) else {
            continue;
        };
        let dest = Rect::from_min_size(
            Pos2::new(placed.left() + px * sc, placed.top() + py * sc),
            Vec2::splat(16.0 * sc),
        );
        let (y_crop, tint) = match lvl {
            0 => (112.0, Color32::from_rgba_unmultiplied(110, 92, 88, 36)),
            1 => (112.0, Color32::WHITE),
            _ => (96.0, Color32::WHITE),
        };
        c.blit_world(
            SpriteRef::CompletionWidget,
            Some(PxRect::new(x_crop, y_crop, 16.0, 16.0)),
            dest,
            wz + 0.5,
            tint,
            false,
            0.0,
        );
        if interactive {
            let lvl_str = match lvl {
                2 => "Hard (Borde Rojo)",
                1 => "Normal (Tinta Negra)",
                _ => "Pendiente",
            };
            let del_note = if edition.mark_count() >= 10 {
                match del_lvl {
                    2 => "\nDelirium: Hard (Sangre)",
                    1 => "\nDelirium: Normal (Arrugado)",
                    _ => "\nDelirium: Pendiente",
                }
            } else {
                ""
            };
            hits.push(Hitbox {
                world_rect: dest,
                wz: wz + 0.5,
                action: UiAction::CharWheelDelta(0),
                hover_action: None,
                tooltip: Some(format!("{} — {}: {}{}", ch.name, mdef.name, lvl_str, del_note)),
                secondary_path: None,
            });
        }
    }
}

fn paint_world_pageswap<C: IsaacCanvas>(c: &mut C, rect: Rect, wz: f32, tainted: bool) {
    let placed = fit_rect_aspect(rect, 64.0 / 48.0);
    let tint = if tainted {
        Color32::from_rgb(235, 168, 168)
    } else {
        Color32::WHITE
    };
    c.blit_world(
        SpriteRef::PageSwapWidget,
        Some(PxRect::new(0.0, 0.0, 64.0, 48.0)),
        placed,
        wz,
        tint,
        false,
        0.0,
    );
    // Exact 1:1 `pageswapwidget.anm2` coordinates & native `24x24` pixel size (zero downscale distortion!):
    // Button `[E]` at `(32 + (-12 - 12), 24 + (-1 - 12)) = (8, 11)` size `24x24`
    // Icon (Closet/Chest) at `(32 + (9 - 12), 24 + (-5 - 12)) = (29, 7)` size `24x24`
    let s = placed.height() / 48.0;
    let key_r = Rect::from_min_size(
        Pos2::new(placed.left() + 8.0 * s, placed.top() + 11.0 * s),
        Vec2::splat(24.0 * s),
    );
    let icon_r = Rect::from_min_size(
        Pos2::new(placed.left() + 29.0 * s, placed.top() + 7.0 * s),
        Vec2::splat(24.0 * s),
    );
    let icon_crop = if tainted {
        PxRect::new(64.0, 24.0, 24.0, 24.0)
    } else {
        PxRect::new(88.0, 0.0, 24.0, 24.0)
    };
    c.blit_world(
        SpriteRef::PageSwapWidget,
        Some(PxRect::new(88.0, 24.0, 24.0, 24.0)),
        key_r,
        wz + 0.5,
        tint,
        false,
        0.0,
    );
    c.blit_world(
        SpriteRef::PageSwapWidget,
        Some(icon_crop),
        icon_r,
        wz + 0.5,
        tint,
        false,
        0.0,
    );
}

/// Exact official `winstreakwidget.anm2` (number left-center + happy/poop icon right, tilted `-0.12 rad`)!
fn paint_world_winstreak<C: IsaacCanvas>(c: &mut C, rect: Rect, wz: f32, streak: i32) {
    let placed = fit_rect_aspect(rect, 114.0 / 82.0);
    c.blit_world(
        SpriteRef::WinStreakWidget,
        Some(PxRect::new(0.0, 0.0, 114.0, 82.0)),
        placed,
        wz,
        Color32::WHITE,
        false,
        0.0,
    );
    let s = placed.width() / 114.0;
    // Official happy face (streak > 0) or poop doodle (streak < 0) on right side matching `winstreakwidget.anm2`!
    if streak != 0 {
        let icon_crop = if streak > 0 {
            PxRect::new(64.0, 96.0, 32.0, 32.0)
        } else {
            PxRect::new(96.0, 96.0, 32.0, 32.0)
        };
        let icon_r = Rect::from_min_size(
            Pos2::new(placed.left() + 68.0 * s, placed.top() + 30.0 * s),
            Vec2::splat(26.0 * s),
        );
        c.blit_world(
            SpriteRef::WinStreakWidget,
            Some(icon_crop),
            icon_r,
            wz + 0.5,
            Color32::WHITE,
            false,
            0.0,
        );
    }

    let num_x = if streak != 0 { 44.0 } else { 56.0 };
    c.draw_text_world(
        FontKind::HandMenu,
        Pos2::new(placed.left() + num_x * s, placed.top() + 47.0 * s),
        wz + 0.5,
        Align2::CENTER_CENTER,
        &streak.to_string(),
        (1.12 * s).clamp(0.70, 1.45),
        GAME_INK,
        -0.12,
        None,
    );
}
