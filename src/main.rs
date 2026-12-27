#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
//! Isaac Save Viewer — Authentic The Binding of Isaac: Repentance+ native Rust UI.
//!
//! Features a true 3D continuous sketchbook canvas (480x270 virtual coordinates per cell)
//! with damped-spring camera panning, multi-plane depth parallax, exact `.anm2` menu layouts,
//! custom Nano Banana Title Screen logo, and a built-in `--render-previews <dir>` exact verifier.

mod anm2;
mod bmfont;
mod camera3d;
mod canvas_draw;
mod character_unlocks;
mod discovery;
mod game_assets;
mod hand_font;
mod isaac_theme;
mod marks_draw;
mod metadata;
mod parser;
mod room_scanner;
mod unlock_guides;
mod watcher;
#[cfg(target_arch = "wasm32")]
mod web_bridge;
mod world_render;

use camera3d::{Camera3D, WorldScreen};
use canvas_draw::EguiCanvas;
#[cfg(not(target_arch = "wasm32"))]
use canvas_draw::{CpuAssets, CpuCanvas};
use character_unlocks::{
    build_character_unlocks, build_general_unlocks, matches_unlock_filter, CharUnlockFilter,
};
#[cfg(not(target_arch = "wasm32"))]
use chrono::Local;
use discovery::{discover_saves, load_config, save_config, AppConfig, DiscoveredSave};
use eframe::egui::{self, Color32, Key, Pos2, Rect, Vec2};
use game_assets::GameAssets;
use isaac_theme::{apply_sketchbook_visuals, configure_fonts_and_style};
#[cfg(not(target_arch = "wasm32"))]
use marks_draw::make_window_icon;
use metadata::{load_game_metadata, GameMetadata};
#[cfg(not(target_arch = "wasm32"))]
use parser::{diff_saves, export_rep09r_bytes, parse_save_file};
use parser::{LiveEvent, SaveData};
#[cfg(not(target_arch = "wasm32"))]
use room_scanner::{sample_preview_scan, ScanStatus};
use room_scanner::{ModelInstallStatus, RoomScannerState, ScanTriggerMode, RECOMMENDED_VISION_MODELS};
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::process::Command;
use std::time::Duration;
use watcher::LiveWatcher;
use web_time::Instant;
use world_render::{
    build_bestiary_book, challenge_target_scroll, collection_page_count, render_world,
    roster_indices, shortest_wrap_delta, AchFilter, BestiarySort, ChallengeFilter, Hitbox,
    ItemFilter, UiAction, WorldSnapshot, MAIN_MENU_ITEMS,
};

#[cfg(target_arch = "wasm32")]
enum WebUploadKind {
    SaveDat(Vec<(String, Vec<u8>)>),
    ScannerFile {
        files: Vec<(String, Vec<u8>)>,
        overlay_mode: bool,
    },
}

struct IsaacApp {
    config: AppConfig,
    metadata: GameMetadata,
    assets: GameAssets,
    anm2: anm2::OfficialAnm2Data,
    ach_names: BTreeMap<usize, String>,
    saves: Vec<DiscoveredSave>,
    active_path: Option<PathBuf>,
    save: Option<SaveData>,
    watcher: LiveWatcher,

    // 3D World Camera & Navigation Stack
    camera: Camera3D,
    screen: WorldScreen,
    nav_stack: Vec<WorldScreen>,

    // FILE SELECT state
    file_selected: usize,
    file_page: usize,
    file_lifts: [f32; 3],
    file_bright: [f32; 3],
    file_strip_hover: [f32; 2],
    file_strip_press: [f32; 2],
    file_strip_hovered_now: [bool; 2],
    file_strip_down_now: [bool; 2],

    // MAIN MENU state
    main_menu_idx: usize,

    // WHO AM I & CHARACTER UNLOCKS state
    tainted_roster: bool,
    tainted_blend: f32,
    char_wheel_idx: usize,
    char_wheel_anim: f32,
    char_diff_idx: usize,
    char_unlock_filter: CharUnlockFilter,
    char_unlock_sel: usize,
    char_unlock_page: usize,

    // SECRETS state
    achs_filter: AchFilter,
    achs_search: String,
    secret_pos: usize,
    secret_anim: f32,
    secret_card_pop: f32,

    // STUFF I FOUND state
    items_filter: ItemFilter,
    items_search: String,
    items_page: usize,
    items_page_slide: f32,
    selected_item_id: Option<usize>,

    // CHALLENGES state (continuous official `challengemenu.anm2` scroll!)
    challenges_filter: ChallengeFilter,
    challenges_search: String,
    challenge_sel: usize,
    challenge_scroll_y: f32,
    challenge_wheel_accum: f32,

    // BESTIARY state
    bestiary_sort: BestiarySort,
    bestiary_search: String,
    bestiary_idx: usize,
    bestiary_page: usize,

    // On-demand search overlay (rendered natively in pixel-art inside `render_world`!)
    search_open: bool,

    // Room Scanner (100% offline Ollama Vision + X11 Global Hotkey)
    scanner: RoomScannerState,
    scan_overlay_open: bool,
    onboarding_open: bool,
    onboarding_auto_checked: bool,

    // Runtime
    last_frame: Instant,
    live_feed: Vec<LiveEvent>,
    applied_initial_pin: bool,
    last_tainted_visual: bool,

    #[cfg(target_arch = "wasm32")]
    web_save_bytes: std::collections::HashMap<PathBuf, (i64, Vec<u8>)>,
    #[cfg(target_arch = "wasm32")]
    web_upload_inbox: std::rc::Rc<std::cell::RefCell<Vec<WebUploadKind>>>,
}

impl IsaacApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts_and_style(&cc.egui_ctx);

        let config = load_config();
        let metadata = load_game_metadata();
        let assets = GameAssets::load(&cc.egui_ctx);
        let anm2 = assets.anm2.clone();
        let ach_names = metadata
            .achievements
            .iter()
            .map(|(&id, m)| (id, m.name.clone()))
            .collect();

        let watcher = LiveWatcher::start(cc.egui_ctx.clone());
        let scanner = RoomScannerState::new(
            cc.egui_ctx.clone(),
            config.ollama_url.clone(),
            config.ollama_model.clone(),
        );

        let mut app = Self {
            config,
            metadata,
            assets,
            anm2,
            ach_names,
            saves: Vec::new(),
            active_path: None,
            save: None,
            watcher,
            camera: Camera3D::at_screen(WorldScreen::Title),
            screen: WorldScreen::Title,
            nav_stack: Vec::new(),
            file_selected: 0,
            file_page: 0,
            file_lifts: [-10.0, 0.0, 0.0],
            file_bright: [1.0, 0.65, 0.65],
            file_strip_hover: [0.0, 0.0],
            file_strip_press: [0.0, 0.0],
            file_strip_hovered_now: [false, false],
            file_strip_down_now: [false, false],
            main_menu_idx: 0,
            tainted_roster: false,
            tainted_blend: 0.0,
            char_wheel_idx: 0,
            char_wheel_anim: 0.0,
            char_diff_idx: 1,
            char_unlock_filter: CharUnlockFilter::All,
            char_unlock_sel: 0,
            char_unlock_page: 0,
            achs_filter: AchFilter::All,
            achs_search: String::new(),
            secret_pos: 0,
            secret_anim: 0.0,
            secret_card_pop: 1.0,
            items_filter: ItemFilter::All,
            items_search: String::new(),
            items_page: 0,
            items_page_slide: 0.0,
            selected_item_id: None,
            challenges_filter: ChallengeFilter::All,
            challenges_search: String::new(),
            challenge_sel: 0,
            challenge_scroll_y: 0.0,
            challenge_wheel_accum: 0.0,
            bestiary_sort: BestiarySort::Book,
            bestiary_search: String::new(),
            bestiary_idx: 0,
            bestiary_page: 0,
            search_open: false,
            scanner,
            scan_overlay_open: false,
            onboarding_open: false,
            onboarding_auto_checked: false,
            last_frame: Instant::now(),
            live_feed: Vec::new(),
            applied_initial_pin: false,
            last_tainted_visual: false,
            #[cfg(target_arch = "wasm32")]
            web_save_bytes: std::collections::HashMap::new(),
            #[cfg(target_arch = "wasm32")]
            web_upload_inbox: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
        };

        #[cfg(not(target_arch = "wasm32"))]
        app.rescan_saves(true);
        #[cfg(target_arch = "wasm32")]
        app.load_web_saved_slots();
        app
    }

    fn reset_screen_state(&mut self, screen: WorldScreen) {
        self.search_open = false;
        self.scan_overlay_open = false;
        match screen {
            WorldScreen::Title => {}
            WorldScreen::FileSelect => {
                self.file_selected = 0;
                self.file_page = 0;
                self.file_lifts = [-10.0, 0.0, 0.0];
                self.file_bright = [1.0, 0.65, 0.65];
                self.file_strip_hover = [0.0, 0.0];
                self.file_strip_press = [0.0, 0.0];
            }
            WorldScreen::MainMenu => {
                self.main_menu_idx = 0;
            }
            WorldScreen::WhoAmI => {
                self.tainted_roster = false;
                self.char_diff_idx = 1;
                self.pick_best_default_character();
            }
            WorldScreen::CharacterUnlocks => {
                self.char_unlock_filter = CharUnlockFilter::All;
                self.char_unlock_page = 0;
                self.pick_first_missing_unlock();
            }
            WorldScreen::StuffIFound => {
                self.items_filter = ItemFilter::All;
                self.items_search.clear();
                self.items_page = 0;
                self.items_page_slide = 0.0;
                self.selected_item_id = None;
            }
            WorldScreen::Secrets => {
                self.achs_filter = AchFilter::All;
                self.achs_search.clear();
                self.pick_default_secret();
                self.secret_card_pop = 0.88;
            }
            WorldScreen::Challenges => {
                self.challenges_filter = ChallengeFilter::All;
                self.challenges_search.clear();
                self.challenge_sel = 0;
                self.challenge_scroll_y = challenge_target_scroll(&self.anm2, 0);
                self.challenge_wheel_accum = 0.0;
            }
            WorldScreen::Bestiary => {
                self.bestiary_sort = BestiarySort::Book;
                self.bestiary_search.clear();
                self.bestiary_idx = 0;
                self.bestiary_page = 0;
            }
            WorldScreen::RoomScanner => {
                self.scanner.selected_idx = 0;
                self.scanner.page = 0;
            }
        }
    }

    fn navigate_to(&mut self, next: WorldScreen, push_history: bool) {
        if self.screen == next {
            return;
        }
        if push_history {
            self.nav_stack.push(self.screen);
            if self.nav_stack.len() > 24 {
                self.nav_stack.remove(0);
            }
        }
        self.screen = next;
        self.reset_screen_state(next);
        self.camera.focus(next);
    }

    fn navigate_back(&mut self) {
        let from = self.screen;
        let dest = self
            .nav_stack
            .pop()
            .or_else(|| self.screen.default_parent());
        if let Some(prev) = dest {
            self.screen = prev;
            if !(from == WorldScreen::CharacterUnlocks && prev == WorldScreen::WhoAmI) {
                self.reset_screen_state(prev);
            } else {
                self.search_open = false;
                self.scan_overlay_open = false;
            }
            self.camera.focus(prev);
        } else {
            self.search_open = false;
            self.scan_overlay_open = false;
        }
    }

    fn is_tainted_visual_active(&self) -> bool {
        matches!(self.screen, WorldScreen::WhoAmI | WorldScreen::CharacterUnlocks)
            && self.tainted_roster
            && self
                .save
                .as_ref()
                .map(|s| s.edition.is_rep_or_plus())
                .unwrap_or(false)
    }

    fn pick_first_missing_unlock(&mut self) {
        let Some(ref s) = self.save else {
            self.char_unlock_sel = 0;
            return;
        };
        let tainted = self.tainted_roster && s.edition.is_rep_or_plus();
        let roster = roster_indices(s, tainted);
        let Some(&ci) = roster.get(self.char_wheel_idx.min(roster.len().saturating_sub(1))) else {
            self.char_unlock_sel = 0;
            return;
        };
        let list = build_character_unlocks(&s.characters[ci], s, &self.metadata);
        let visible: Vec<_> = list
            .iter()
            .filter(|u| matches_unlock_filter(u, self.char_unlock_filter))
            .collect();
        self.char_unlock_sel = visible.iter().position(|u| !u.unlocked).unwrap_or(0);
    }

    fn pick_best_default_character(&mut self) {
        let Some(ref s) = self.save else { return };
        if !s.edition.is_rep_or_plus() {
            self.tainted_roster = false;
        }
        let roster = roster_indices(s, self.tainted_roster);
        if let Some((pos, _)) = roster
            .iter()
            .enumerate()
            .max_by_key(|(_, &ci)| (s.characters[ci].hard_done, s.characters[ci].normal_done))
        {
            self.char_wheel_idx = pos;
            self.char_wheel_anim = pos as f32;
        } else {
            self.char_wheel_idx = 0;
            self.char_wheel_anim = 0.0;
        }
    }

    fn pick_default_secret(&mut self) {
        let Some(ref s) = self.save else { return };
        if let Some(&last_unlocked) = s.unlocked_achievements.iter().next_back() {
            self.secret_pos = last_unlocked.saturating_sub(1);
            self.secret_anim = self.secret_pos as f32;
        } else {
            self.secret_pos = 0;
            self.secret_anim = 0.0;
        }
    }

    fn rescan_saves(&mut self, select_initial: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.saves = discover_saves(&self.config.custom_paths, self.config.show_backups);
            if select_initial {
                let saved = PathBuf::from(&self.config.selected_save);
                if !self.config.selected_save.is_empty() && saved.is_file() {
                    if let Some(pos) = self.saves.iter().position(|d| d.path == saved) {
                        self.file_page = pos / 3;
                        self.file_selected = pos % 3;
                    }
                    self.select_save(saved, false);
                } else if let Some(first) = self.saves.first().map(|s| s.path.clone()) {
                    self.file_page = 0;
                    self.file_selected = 0;
                    self.select_save(first, true);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = select_initial;
            let _ = discover_saves(&[], false);
        }
    }

    fn select_save(&mut self, path: PathBuf, persist: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        let parsed_res = parse_save_file(&path);
        #[cfg(target_arch = "wasm32")]
        let parsed_res = self
            .web_save_bytes
            .get(&path)
            .ok_or_else(|| "Save no encontrado en memoria".to_string())
            .and_then(|(mtime, bytes)| {
                parser::parse_save_bytes(bytes, &path.to_string_lossy(), *mtime)
            });

        if let Ok(parsed) = parsed_res {
            self.active_path = Some(path.clone());
            self.save = Some(parsed);
            self.watcher.watch(Some(path.clone()));
            self.live_feed.clear();
            self.pick_best_default_character();
            self.pick_default_secret();
            self.items_page = 0;
            self.selected_item_id = None;
            self.challenge_sel = 0;
            self.challenge_scroll_y = challenge_target_scroll(&self.anm2, 0);
            self.bestiary_idx = 0;
            self.bestiary_page = 0;
            if persist {
                self.config.selected_save = path.to_string_lossy().to_string();
                save_config(&self.config);
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn load_web_saved_slots(&mut self) {
        let stored = web_bridge::save_slots_load();
        for (filename, mtime, bytes) in stored {
            self.ingest_web_save_bytes(filename, mtime, bytes, false, false);
        }
        if !self.saves.is_empty() {
            let wanted = PathBuf::from(&self.config.selected_save);
            if let Some(pos) = self.saves.iter().position(|s| s.path == wanted) {
                self.file_page = pos / 3;
                self.file_selected = pos % 3;
                self.select_save(wanted, false);
            } else if let Some(first) = self.saves.first().map(|s| s.path.clone()) {
                self.file_page = 0;
                self.file_selected = 0;
                self.select_save(first, false);
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn persist_web_slots(&self) {
        let mut list = Vec::new();
        for sv in &self.saves {
            if let Some((mtime, bytes)) = self.web_save_bytes.get(&sv.path) {
                list.push((sv.filename.clone(), *mtime, bytes.clone()));
            }
        }
        web_bridge::save_slots_persist(&list);
    }

    #[cfg(target_arch = "wasm32")]
    fn ingest_web_save_bytes(
        &mut self,
        filename: String,
        mtime: i64,
        bytes: Vec<u8>,
        navigate_to_menu: bool,
        persist: bool,
    ) {
        let Ok(parsed) = parser::parse_save_bytes(&bytes, &filename, mtime) else {
            return;
        };
        let path = PathBuf::from(&filename);
        let disc = discovery::discovered_from_save(&parsed, path.clone(), "Subido (Web)");
        self.web_save_bytes.insert(path.clone(), (mtime, bytes));
        if let Some(existing) = self.saves.iter_mut().find(|s| s.path == path) {
            *existing = disc;
        } else {
            self.saves.push(disc);
        }
        let pos = self
            .saves
            .iter()
            .position(|s| s.path == path)
            .unwrap_or(0);
        self.file_page = pos / 3;
        self.file_selected = pos % 3;
        self.select_save(path, persist);
        if persist {
            self.persist_web_slots();
        }
        if navigate_to_menu {
            self.navigate_to(WorldScreen::MainMenu, true);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn clear_web_slots(&mut self) {
        self.saves.clear();
        self.web_save_bytes.clear();
        self.active_path = None;
        self.save = None;
        self.file_page = 0;
        self.file_selected = 0;
        self.config.selected_save.clear();
        save_config(&self.config);
        web_bridge::save_slots_clear();
    }

    fn poll_live_updates(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        while let Ok(sig) = self.watcher.rx.try_recv() {
            let Ok(new_save) = parse_save_file(&sig.path) else {
                continue;
            };
            let clock = Local::now().format("%H:%M:%S").to_string();
            let events = if let Some(ref old) = self.save {
                if old.sha1 == new_save.sha1 {
                    continue;
                }
                diff_saves(
                    old,
                    &new_save,
                    &self.ach_names,
                    &self.metadata.collectibles,
                    &self.metadata.challenges,
                    &clock,
                )
            } else {
                Vec::new()
            };

            self.save = Some(new_save);
            self.rescan_saves(false);

            for ev in events {
                self.live_feed.insert(0, ev);
            }
            if self.live_feed.len() > 80 {
                self.live_feed.truncate(80);
            }
        }
    }

    fn browse_custom_save(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            let mut dlg = rfd::FileDialog::new()
                .set_title("Seleccionar archivo de guardado de Isaac")
                .add_filter("Isaac Save", &["dat"]);
            if let Some(ref p) = self.active_path {
                if let Some(parent) = p.parent() {
                    dlg = dlg.set_directory(parent);
                }
            }
            if let Some(chosen) = dlg.pick_file() {
                let chosen_str = chosen.to_string_lossy().to_string();
                if !self.config.custom_paths.contains(&chosen_str) {
                    self.config.custom_paths.push(chosen_str);
                    save_config(&self.config);
                }
                self.select_save(chosen, true);
                self.rescan_saves(false);
                self.navigate_to(WorldScreen::MainMenu, true);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let inbox = self.web_upload_inbox.clone();
            let ctx_c = ctx.clone();
            web_bridge::open_file_picker(".dat", true, move |files| {
                if !files.is_empty() {
                    inbox.borrow_mut().push(WebUploadKind::SaveDat(files));
                    ctx_c.request_repaint();
                }
            });
        }
    }

    fn export_09r_copy(&mut self) {
        let Some(ref src) = self.active_path else { return };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dlg = rfd::FileDialog::new()
                .set_title("Exportar copia compatible con Repentance (09R)")
                .set_file_name("rep_persistentgamedata1.dat")
                .add_filter("Isaac Save", &["dat"]);
            if let Some(dl) = dirs::download_dir() {
                dlg = dlg.set_directory(dl);
            }
            if let Some(dst) = dlg.save_file() {
                let _ = export_rep09r_bytes(src).and_then(|bytes| {
                    fs::write(&dst, bytes).map_err(|e| format!("Error al escribir: {e}"))
                });
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some((_, raw)) = self.web_save_bytes.get(src) {
                if let Ok(converted) = parser::export_rep09r_from_bytes(raw) {
                    web_bridge::download_bytes("rep_persistentgamedata1.dat", &converted);
                }
            }
        }
    }

    fn apply_action(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::GoScreen(scr) => self.navigate_to(scr, true),
            UiAction::GoBack => self.navigate_back(),
            UiAction::ToggleSearch => {
                self.search_open = !self.search_open;
            }
            UiAction::SelectFileSlot(idx) => {
                if let Some(sv) = self.saves.get(idx).cloned() {
                    self.file_selected = idx % 3;
                    self.select_save(sv.path.clone(), true);
                    self.navigate_to(WorldScreen::MainMenu, true);
                }
            }
            UiAction::FilePageDelta(d) => {
                let num_pages = ((self.saves.len() + 2) / 3).max(1);
                if d < 0 && self.file_page > 0 {
                    self.file_page -= 1;
                } else if d > 0 && self.file_page + 1 < num_pages {
                    self.file_page += 1;
                }
            }
            UiAction::BrowseSave => self.browse_custom_save(ctx),
            UiAction::RescanSaves => {
                self.file_strip_press[0] = 1.0;
                self.rescan_saves(self.active_path.is_none());
            }
            UiAction::ToggleBackups => {
                self.file_strip_press[1] = 1.0;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.config.show_backups = !self.config.show_backups;
                    save_config(&self.config);
                    self.rescan_saves(false);
                    self.file_page = 0;
                }
                #[cfg(target_arch = "wasm32")]
                {
                    self.clear_web_slots();
                }
            }
            UiAction::TogglePin => {
                self.config.always_on_top = !self.config.always_on_top;
                save_config(&self.config);
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                    if self.config.always_on_top {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    },
                ));
            }
            UiAction::Export09R => self.export_09r_copy(),
            UiAction::MainMenuHover(idx) => {
                if idx < MAIN_MENU_ITEMS.len() {
                    self.main_menu_idx = idx;
                }
            }
            UiAction::MainMenuActivate(idx) => {
                if let Some(&(target, _)) = MAIN_MENU_ITEMS.get(idx) {
                    self.main_menu_idx = idx;
                    self.navigate_to(target, true);
                }
            }
            UiAction::CharWheelSelect(pos) => {
                self.char_wheel_idx = pos;
                self.pick_first_missing_unlock();
            }
            UiAction::CharWheelDelta(d) => {
                if d == 0 {
                    return;
                }
                let len = self
                    .save
                    .as_ref()
                    .map(|s| roster_indices(s, self.tainted_roster).len())
                    .unwrap_or(0);
                if len > 0 {
                    if d > 0 {
                        self.char_wheel_idx = (self.char_wheel_idx + 1) % len;
                    } else {
                        self.char_wheel_idx = (self.char_wheel_idx + len - 1) % len;
                    }
                    self.pick_first_missing_unlock();
                }
            }
            UiAction::CharDiffDelta(d) => {
                let n = 3i32;
                self.char_diff_idx = ((self.char_diff_idx as i32 + d).rem_euclid(n)) as usize;
            }
            UiAction::OpenCharUnlocks => {
                self.char_unlock_filter = CharUnlockFilter::All;
                self.char_unlock_page = 0;
                self.pick_first_missing_unlock();
                self.navigate_to(WorldScreen::CharacterUnlocks, true);
            }
            UiAction::CharUnlockSelect(idx) => {
                self.char_unlock_sel = idx;
            }
            UiAction::CharUnlockFilterSet(flt) => {
                self.char_unlock_filter = flt;
                self.char_unlock_page = 0;
                if flt == CharUnlockFilter::General {
                    self.char_unlock_sel = 0;
                } else {
                    self.pick_first_missing_unlock();
                }
            }
            UiAction::CharUnlockFilterCycle => {
                let next = self.char_unlock_filter.next();
                self.char_unlock_filter = next;
                self.char_unlock_page = 0;
                if next == CharUnlockFilter::General {
                    self.char_unlock_sel = 0;
                } else {
                    self.pick_first_missing_unlock();
                }
            }
            UiAction::CharUnlockPageDelta(d) => {
                if self.char_unlock_filter != CharUnlockFilter::General {
                    return;
                }
                let Some(ref s) = self.save else { return };
                let total = build_general_unlocks(s, &self.metadata).len();
                let num_pages = ((total + 13) / 14).max(1);
                if d < 0 {
                    self.char_unlock_page = (self.char_unlock_page + num_pages - 1) % num_pages;
                } else {
                    self.char_unlock_page = (self.char_unlock_page + 1) % num_pages;
                }
                self.char_unlock_sel = 0;
            }
            UiAction::ToggleTainted => {
                if self.save.as_ref().map(|s| s.edition.is_rep_or_plus()).unwrap_or(false) {
                    self.tainted_roster = !self.tainted_roster;
                    self.pick_best_default_character();
                    self.pick_first_missing_unlock();
                }
            }
            UiAction::SecretFilterCycle => {
                let rep_plus = self
                    .save
                    .as_ref()
                    .map(|s| s.edition == parser::Edition::RepentancePlus)
                    .unwrap_or(false);
                self.achs_filter = self.achs_filter.next(rep_plus);
                self.secret_pos = 0;
                self.secret_anim = 0.0;
                self.secret_card_pop = 0.88;
            }
            UiAction::SecretSelect(idx) => {
                if idx != self.secret_pos {
                    self.secret_pos = idx;
                    self.secret_card_pop = 0.88;
                }
            }
            UiAction::SecretDelta(d) => {
                let prev = self.secret_pos;
                let max_n = self.save.as_ref().map(|s| s.total_achievements).unwrap_or(1);
                if d < 0 {
                    self.secret_pos = self.secret_pos.saturating_sub((-d) as usize);
                } else {
                    self.secret_pos = (self.secret_pos + d as usize).min(max_n.saturating_sub(1));
                }
                if self.secret_pos != prev {
                    self.secret_card_pop = 0.88;
                }
            }
            UiAction::ItemFilterCycle => {
                self.items_filter = self.items_filter.next();
                self.items_page = 0;
                self.selected_item_id = None;
            }
            UiAction::ItemSelect(id) => {
                self.selected_item_id = Some(id);
            }
            UiAction::ItemPageSet(p) => {
                let num_pages = self
                    .save
                    .as_ref()
                    .map(|s| collection_page_count(s, &self.metadata, self.items_filter, &self.items_search))
                    .unwrap_or(1);
                let cur = self.items_page.min(num_pages - 1);
                let clamped = p.min(num_pages - 1);
                self.items_page = clamped;
                if clamped != cur {
                    self.items_page_slide = if clamped > cur { 90.0 } else { -90.0 };
                }
            }
            UiAction::ItemPageDelta(d) => {
                let num_pages = self
                    .save
                    .as_ref()
                    .map(|s| collection_page_count(s, &self.metadata, self.items_filter, &self.items_search))
                    .unwrap_or(1);
                let cur = self.items_page.min(num_pages - 1);
                self.items_page = cur;
                if d < 0 && cur > 0 {
                    self.items_page = cur - 1;
                    self.items_page_slide = -90.0;
                } else if d > 0 && cur + 1 < num_pages {
                    self.items_page = cur + 1;
                    self.items_page_slide = 90.0;
                }
            }
            UiAction::ChallengeFilterCycle => {
                self.challenges_filter = self.challenges_filter.next();
            }
            UiAction::ChallengeSelect(idx) => {
                let max_c = self.save.as_ref().map(|s| s.total_challenges.min(44)).unwrap_or(44);
                if max_c > 0 {
                    self.challenge_sel = idx.min(max_c - 1);
                }
            }
            UiAction::ChallengeDelta(d) => {
                let max_c = self.save.as_ref().map(|s| s.total_challenges.min(44)).unwrap_or(44);
                if max_c > 0 {
                    if d < 0 {
                        self.challenge_sel = self.challenge_sel.saturating_sub((-d) as usize);
                    } else {
                        self.challenge_sel = (self.challenge_sel + d as usize).min(max_c - 1);
                    }
                }
            }
            UiAction::BestiarySortCycle => {
                self.bestiary_sort = self.bestiary_sort.next();
                self.bestiary_idx = 0;
                self.bestiary_page = 0;
            }
            UiAction::BestiarySelect(slot) => {
                self.bestiary_idx = slot.min(15);
            }
            UiAction::BestiaryPageDelta(d) => {
                let Some(ref s) = self.save else { return };
                let (pages, _) =
                    build_bestiary_book(s, &self.metadata, self.bestiary_sort, &self.bestiary_search);
                if pages.is_empty() {
                    return;
                }
                let n = pages.len();
                let next_p = if d < 0 {
                    (self.bestiary_page + n - 1) % n
                } else {
                    (self.bestiary_page + 1) % n
                };
                self.bestiary_page = next_p;
                let max_slot = pages[next_p].entries.len().saturating_sub(1);
                self.bestiary_idx = self.bestiary_idx.min(max_slot);
            }
            UiAction::BestiaryGridMove(dx, dy) => {
                let Some(ref s) = self.save else { return };
                let (pages, _) =
                    build_bestiary_book(s, &self.metadata, self.bestiary_sort, &self.bestiary_search);
                if pages.is_empty() {
                    return;
                }
                let n = pages.len();
                let mut page = self.bestiary_page.min(n - 1);
                let cur_len = pages[page].entries.len().max(1);
                let mut slot = self.bestiary_idx.min(cur_len - 1) as i32;
                let col = slot % 4;
                let row = slot / 4;

                if dx != 0 {
                    let nc = col + dx;
                    if nc < 0 {
                        page = (page + n - 1) % n;
                        let plen = pages[page].entries.len().max(1) as i32;
                        slot = (row * 4 + 3).min(plen - 1);
                    } else if nc > 3 || (row * 4 + nc) >= cur_len as i32 {
                        page = (page + 1) % n;
                        let plen = pages[page].entries.len().max(1) as i32;
                        slot = (row * 4).min(plen - 1);
                    } else {
                        slot = row * 4 + nc;
                    }
                }
                if dy != 0 {
                    let nr = row + dy;
                    if nr >= 0 && nr < 4 {
                        let cand = nr * 4 + (slot % 4);
                        if cand < cur_len as i32 {
                            slot = cand;
                        }
                    }
                }
                self.bestiary_page = page;
                self.bestiary_idx = slot.max(0) as usize;
            }
            UiAction::BestiaryToggleBosses => {
                let Some(ref s) = self.save else { return };
                let (pages, first_boss) =
                    build_bestiary_book(s, &self.metadata, self.bestiary_sort, &self.bestiary_search);
                if pages.is_empty() {
                    return;
                }
                if first_boss < pages.len() && self.bestiary_page < first_boss {
                    self.bestiary_page = first_boss;
                } else {
                    self.bestiary_page = 0;
                }
                self.bestiary_idx = 0;
            }
            UiAction::ScanCapture => {
                let overlay_mode = self.scan_overlay_open && self.screen != WorldScreen::RoomScanner;
                #[cfg(not(target_arch = "wasm32"))]
                self.trigger_room_scan(ctx, None, overlay_mode);
                #[cfg(target_arch = "wasm32")]
                self.open_web_scanner_picker(ctx, ".txt,text/plain,.png,image/png", overlay_mode);
            }
            UiAction::ScanOpenImage => {
                let overlay_mode = self.scan_overlay_open && self.screen != WorldScreen::RoomScanner;
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Seleccionar captura de The Binding of Isaac")
                    .add_filter("Imagenes PNG", &["png", "PNG"])
                    .pick_file()
                {
                    self.trigger_room_scan(ctx, Some(path), overlay_mode);
                }
                #[cfg(target_arch = "wasm32")]
                self.open_web_scanner_picker(ctx, ".png,image/png,.txt,text/plain", overlay_mode);
            }
            UiAction::ScanSelect(idx) => {
                self.scanner.selected_idx = idx;
            }
            UiAction::ScanClickItem(idx) => {
                self.scanner.selected_idx = idx;
                let per_page = if self.scan_overlay_open && self.screen != WorldScreen::RoomScanner {
                    3
                } else {
                    4
                };
                let abs_idx = self.scanner.page * per_page + idx;
                self.scanner
                    .evaluate_item_at(abs_idx, ctx.clone(), self.config.ollama_url.clone());
            }
            UiAction::ScanPageDelta(d) => {
                let per_page = if self.scan_overlay_open && self.screen != WorldScreen::RoomScanner {
                    3
                } else {
                    4
                };
                let total = self.scanner.item_count();
                let num_pages = ((total + per_page - 1) / per_page).max(1);
                let cur = self.scanner.page.min(num_pages - 1);
                self.scanner.page = if d < 0 {
                    (cur + num_pages - 1) % num_pages
                } else {
                    (cur + 1) % num_pages
                };
                self.scanner.selected_idx = 0;
            }
            UiAction::ScanCycleModel => {
                if let Some(next_model) = self.scanner.cycle_model() {
                    self.config.ollama_model = next_model;
                    save_config(&self.config);
                }
            }
            UiAction::ScanRefreshOllama => {
                self.scanner
                    .refresh_models(ctx.clone(), self.config.ollama_url.clone());
            }
            UiAction::ScanOpenOverlay => {
                if self.screen == WorldScreen::RoomScanner {
                    self.navigate_back();
                }
                self.search_open = false;
                self.scan_overlay_open = true;
                self.scanner.page = 0;
                self.scanner.selected_idx = 0;
            }
            UiAction::ScanCloseOverlay => {
                self.scan_overlay_open = false;
            }
            UiAction::ScanExpandFull => {
                self.scan_overlay_open = false;
                self.navigate_to(WorldScreen::RoomScanner, true);
            }
            UiAction::OnboardingOpen => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.scan_overlay_open = false;
                    self.search_open = false;
                    self.onboarding_open = true;
                }
                #[cfg(target_arch = "wasm32")]
                {
                    self.scanner
                        .refresh_models(ctx.clone(), self.config.ollama_url.clone());
                }
            }
            UiAction::OnboardingSelectModel(idx) => {
                if !self.scanner.is_installing() {
                    self.scanner.onboarding_model_idx =
                        idx.min(RECOMMENDED_VISION_MODELS.len().saturating_sub(1));
                }
            }
            UiAction::OnboardingStartInstall => {
                let model = self.scanner.selected_onboarding_model().to_string();
                self.scanner
                    .start_model_install(ctx.clone(), self.config.ollama_url.clone(), model);
            }
            UiAction::OnboardingDismiss => {
                self.onboarding_open = false;
                if !self.config.onboarding_done {
                    self.config.onboarding_done = true;
                    save_config(&self.config);
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn trigger_room_scan(
        &mut self,
        ctx: &egui::Context,
        image_path: Option<PathBuf>,
        overlay_mode: bool,
    ) {
        if overlay_mode && self.screen != WorldScreen::RoomScanner {
            self.search_open = false;
            self.scan_overlay_open = true;
        } else {
            self.scan_overlay_open = false;
            self.navigate_to(WorldScreen::RoomScanner, true);
        }
        let preferred = if !self.scanner.active_model.is_empty() {
            self.scanner.active_model.clone()
        } else {
            self.config.ollama_model.clone()
        };
        self.scanner.start_scan(
            ctx.clone(),
            self.config.ollama_url.clone(),
            preferred,
            image_path,
            self.metadata.clone(),
            self.save.clone(),
        );
    }

    #[cfg(target_arch = "wasm32")]
    fn trigger_room_scan(
        &mut self,
        ctx: &egui::Context,
        _image_path: Option<PathBuf>,
        overlay_mode: bool,
    ) {
        if overlay_mode && self.screen != WorldScreen::RoomScanner {
            self.search_open = false;
            self.scan_overlay_open = true;
        } else {
            self.scan_overlay_open = false;
            self.navigate_to(WorldScreen::RoomScanner, true);
        }
        self.open_web_scanner_picker(ctx, ".txt,.png,image/png,text/plain", overlay_mode);
    }

    #[cfg(target_arch = "wasm32")]
    fn open_web_scanner_picker(&mut self, ctx: &egui::Context, accept: &str, overlay_mode: bool) {
        let inbox = self.web_upload_inbox.clone();
        let ctx_c = ctx.clone();
        web_bridge::open_file_picker(accept, false, move |files| {
            if !files.is_empty() {
                inbox.borrow_mut().push(WebUploadKind::ScannerFile {
                    files,
                    overlay_mode,
                });
                ctx_c.request_repaint();
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn handle_web_uploads_and_drops(&mut self, ctx: &egui::Context) {
        let queued: Vec<WebUploadKind> = {
            let mut guard = self.web_upload_inbox.borrow_mut();
            std::mem::take(&mut *guard)
        };
        let now_s = web_bridge::now_unix_secs();

        for item in queued {
            match item {
                WebUploadKind::SaveDat(files) => {
                    let should_nav = matches!(self.screen, WorldScreen::Title | WorldScreen::FileSelect);
                    for (name, bytes) in files {
                        self.ingest_web_save_bytes(name, now_s, bytes, should_nav, true);
                    }
                }
                WebUploadKind::ScannerFile { files, overlay_mode } => {
                    if let Some((name, bytes)) = files.into_iter().next() {
                        self.ingest_web_scanner_file(ctx, name, bytes, overlay_mode);
                    }
                }
            }
        }

        let dropped: Vec<(String, Vec<u8>)> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| {
                    let bytes = df.bytes.as_ref()?.to_vec();
                    let name = if !df.name.is_empty() {
                        df.name.clone()
                    } else {
                        "uploaded.dat".to_string()
                    };
                    Some((name, bytes))
                })
                .collect()
        });

        for (name, bytes) in dropped {
            let low = name.to_lowercase();
            if low.ends_with(".dat") || (bytes.len() >= 16 && &bytes[..11] == b"ISAACNGSAVE") {
                let should_nav = matches!(self.screen, WorldScreen::Title | WorldScreen::FileSelect);
                self.ingest_web_save_bytes(name, now_s, bytes, should_nav, true);
            } else if low.ends_with(".txt") || low.ends_with(".log") || low.ends_with(".png") {
                let overlay_mode = self.scan_overlay_open && self.screen != WorldScreen::RoomScanner;
                self.ingest_web_scanner_file(ctx, name, bytes, overlay_mode);
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn ingest_web_scanner_file(
        &mut self,
        ctx: &egui::Context,
        name: String,
        bytes: Vec<u8>,
        overlay_mode: bool,
    ) {
        if overlay_mode && self.screen != WorldScreen::RoomScanner {
            self.search_open = false;
            self.scan_overlay_open = true;
        } else {
            self.scan_overlay_open = false;
            self.navigate_to(WorldScreen::RoomScanner, true);
        }
        let low = name.to_lowercase();
        if low.ends_with(".txt") || low.ends_with(".log") {
            let txt = String::from_utf8_lossy(&bytes);
            self.scanner
                .scan_from_log_text(ctx.clone(), &txt, name, &self.metadata, self.save.as_ref());
        } else {
            self.scanner.scan_from_png_bytes(
                ctx.clone(),
                self.config.ollama_url.clone(),
                bytes,
                name,
                self.metadata.clone(),
                self.save.clone(),
            );
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        // When authentic pixel-art search bar is open, capture typed text directly!
        if self.search_open
            && matches!(
                self.screen,
                WorldScreen::StuffIFound
                    | WorldScreen::Secrets
                    | WorldScreen::Challenges
                    | WorldScreen::Bestiary
            )
        {
            if ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
                self.search_open = false;
                return;
            }
            let backspace = ctx.input(|i| i.key_pressed(Key::Backspace));
            let ctrl = ctx.input(|i| i.modifiers.ctrl);
            let typed_events: Vec<String> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|ev| match ev {
                        egui::Event::Text(s) => Some(s.clone()),
                        _ => None,
                    })
                    .collect()
            });

            let mut changed = false;
            {
                let search_ref = match self.screen {
                    WorldScreen::StuffIFound => &mut self.items_search,
                    WorldScreen::Secrets => &mut self.achs_search,
                    WorldScreen::Challenges => &mut self.challenges_search,
                    _ => &mut self.bestiary_search,
                };
                if backspace {
                    if ctrl {
                        if !search_ref.is_empty() {
                            search_ref.clear();
                            changed = true;
                        }
                    } else if search_ref.pop().is_some() {
                        changed = true;
                    }
                }
                for chunk in typed_events {
                    for ch in chunk.chars() {
                        if !ch.is_control() && search_ref.len() < 32 {
                            search_ref.push(ch);
                            changed = true;
                        }
                    }
                }
            }

            if changed {
                match self.screen {
                    WorldScreen::StuffIFound => self.items_page = 0,
                    WorldScreen::Secrets => self.secret_pos = 0,
                    WorldScreen::Challenges => {
                        let q = self.challenges_search.trim().to_lowercase();
                        if !q.is_empty() {
                            if let Some(found_idx) = (1..=44usize).position(|id| {
                                let nm = self
                                    .metadata
                                    .challenges
                                    .get(&id)
                                    .map(String::as_str)
                                    .unwrap_or("");
                                format!("{id} {nm}").to_lowercase().contains(&q)
                            }) {
                                self.challenge_sel = found_idx;
                            }
                        }
                    }
                    WorldScreen::Bestiary => {
                        self.bestiary_idx = 0;
                        self.bestiary_page = 0;
                    }
                    _ => {}
                }
            }
            return;
        }

        let enter = ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
        let back = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Backspace));
        let up = ctx.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::W));
        let down = ctx.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::S));
        let left = ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::A));
        let right = ctx.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::D));
        let pg_up = ctx.input(|i| i.key_pressed(Key::PageUp));
        let pg_dn = ctx.input(|i| i.key_pressed(Key::PageDown));
        let wheel = ctx.input(|i| i.smooth_scroll_delta.y);
        let shift = ctx.input(|i| i.modifiers.shift);
        let slash = ctx.input(|i| i.key_pressed(Key::Slash) || (i.modifiers.ctrl && i.key_pressed(Key::F)));
        let f_key = ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::F));
        // When first-run / installer onboarding modal is open, route keys exclusively to it!
        if self.onboarding_open {
            if back {
                self.apply_action(ctx, UiAction::OnboardingDismiss);
                return;
            }
            match self.scanner.install_status {
                ModelInstallStatus::Done { .. } => {
                    if enter {
                        self.apply_action(ctx, UiAction::OnboardingDismiss);
                    }
                }
                ModelInstallStatus::Idle | ModelInstallStatus::Failed { .. } => {
                    let n = RECOMMENDED_VISION_MODELS.len();
                    if up || left {
                        self.scanner.onboarding_model_idx =
                            (self.scanner.onboarding_model_idx + n - 1) % n;
                    } else if down || right {
                        self.scanner.onboarding_model_idx =
                            (self.scanner.onboarding_model_idx + 1) % n;
                    } else if enter {
                        self.apply_action(ctx, UiAction::OnboardingStartInstall);
                    }
                }
                _ => {}
            }
            return;
        }

        let scan_full_hotkey = ctx.input(|i| {
            i.key_pressed(Key::F9) || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(Key::X))
        });
        let scan_overlay_hotkey = ctx.input(|i| {
            i.key_pressed(Key::F8) || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(Key::O))
        });

        if scan_overlay_hotkey {
            self.trigger_room_scan(ctx, None, true);
            return;
        }
        if scan_full_hotkey {
            if self.scan_overlay_open && self.screen != WorldScreen::RoomScanner {
                self.apply_action(ctx, UiAction::ScanExpandFull);
            } else {
                self.trigger_room_scan(ctx, None, false);
            }
            return;
        }

        // When quick scanner overlay is open on top of another screen, route all keys to it!
        if self.scan_overlay_open && self.screen != WorldScreen::RoomScanner {
            if back {
                self.scan_overlay_open = false;
                return;
            }
            let total = self.scanner.item_count();
            let num_pages = ((total + 2) / 3).max(1);
            let page = self.scanner.page.min(num_pages - 1);
            let vis_len = total.saturating_sub(page * 3).min(3);

            if enter && vis_len > 0 {
                let idx = self.scanner.selected_idx.min(vis_len - 1);
                self.apply_action(ctx, UiAction::ScanClickItem(idx));
            } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::A)) {
                self.apply_action(ctx, UiAction::ScanOpenImage);
            } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::M)) {
                self.apply_action(ctx, UiAction::ScanCycleModel);
            } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::R)) {
                self.apply_action(ctx, UiAction::ScanRefreshOllama);
            } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::I)) {
                self.apply_action(ctx, UiAction::OnboardingOpen);
            } else if pg_dn || right {
                self.apply_action(ctx, UiAction::ScanPageDelta(1));
            } else if pg_up || left {
                self.apply_action(ctx, UiAction::ScanPageDelta(-1));
            } else if vis_len > 0 {
                if down || wheel < -25.0 {
                    self.scanner.selected_idx = (self.scanner.selected_idx + 1) % vis_len;
                } else if up || wheel > 25.0 {
                    self.scanner.selected_idx =
                        (self.scanner.selected_idx + vis_len - 1) % vis_len;
                }
            }
            return;
        }

        if back {
            if self.search_open {
                self.search_open = false;
                return;
            }
            if self.screen != WorldScreen::Title {
                self.navigate_back();
                return;
            }
        }

        if slash
            && matches!(
                self.screen,
                WorldScreen::StuffIFound
                    | WorldScreen::Secrets
                    | WorldScreen::Challenges
                    | WorldScreen::Bestiary
            )
        {
            self.search_open = true;
            return;
        }

        match self.screen {
            WorldScreen::Title => {
                if enter {
                    self.navigate_to(WorldScreen::FileSelect, true);
                }
            }
            WorldScreen::FileSelect => {
                if left {
                    self.file_selected = (self.file_selected + 2) % 3;
                } else if right {
                    self.file_selected = (self.file_selected + 1) % 3;
                } else if enter {
                    let abs_idx = self.file_page * 3 + self.file_selected;
                    if abs_idx < self.saves.len() {
                        self.apply_action(ctx, UiAction::SelectFileSlot(abs_idx));
                    } else {
                        self.browse_custom_save(ctx);
                    }
                }
            }
            WorldScreen::MainMenu => {
                let n = MAIN_MENU_ITEMS.len();
                if up {
                    self.main_menu_idx = (self.main_menu_idx + n - 1) % n;
                } else if down {
                    self.main_menu_idx = (self.main_menu_idx + 1) % n;
                } else if enter {
                    self.apply_action(ctx, UiAction::MainMenuActivate(self.main_menu_idx));
                } else if ctx.input(|i| i.key_pressed(Key::P)) {
                    self.apply_action(ctx, UiAction::TogglePin);
                }
            }
            WorldScreen::WhoAmI => {
                if right || wheel < -25.0 {
                    self.apply_action(ctx, UiAction::CharWheelDelta(1));
                } else if left || wheel > 25.0 {
                    self.apply_action(ctx, UiAction::CharWheelDelta(-1));
                } else if up {
                    self.apply_action(ctx, UiAction::CharDiffDelta(-1));
                } else if down {
                    self.apply_action(ctx, UiAction::CharDiffDelta(1));
                } else if enter {
                    self.apply_action(ctx, UiAction::OpenCharUnlocks);
                }
                if ctx.input(|i| i.key_pressed(Key::E)) {
                    self.apply_action(ctx, UiAction::ToggleTainted);
                }
            }
            WorldScreen::CharacterUnlocks => {
                let is_general = self.char_unlock_filter == CharUnlockFilter::General;
                let (vis_len, is_tainted) = if let Some(ref s) = self.save {
                    let t = self.tainted_roster && s.edition.is_rep_or_plus();
                    if is_general {
                        let all_g = build_general_unlocks(s, &self.metadata);
                        let num_pages = ((all_g.len() + 13) / 14).max(1);
                        let p = self.char_unlock_page.min(num_pages - 1);
                        let start = p * 14;
                        let len = all_g.len().saturating_sub(start).min(14);
                        (len, false)
                    } else {
                        let roster = roster_indices(s, t);
                        let len = roster
                            .get(self.char_wheel_idx.min(roster.len().saturating_sub(1)))
                            .map(|&ci| {
                                build_character_unlocks(&s.characters[ci], s, &self.metadata)
                                    .into_iter()
                                    .filter(|u| matches_unlock_filter(u, self.char_unlock_filter))
                                    .count()
                            })
                            .unwrap_or(0);
                        (len, t)
                    }
                } else {
                    (0, false)
                };

                if ctx.input(|i| i.key_pressed(Key::E)) {
                    self.apply_action(ctx, UiAction::ToggleTainted);
                } else if ctx.input(|i| i.key_pressed(Key::Q)) {
                    self.apply_action(ctx, UiAction::CharWheelDelta(-1));
                } else if f_key || ctx.input(|i| i.key_pressed(Key::Tab)) {
                    self.apply_action(ctx, UiAction::CharUnlockFilterCycle);
                } else if is_general && (pg_dn || wheel < -25.0) {
                    self.apply_action(ctx, UiAction::CharUnlockPageDelta(1));
                } else if is_general && (pg_up || wheel > 25.0) {
                    self.apply_action(ctx, UiAction::CharUnlockPageDelta(-1));
                } else if vis_len > 0 {
                    let rows_per_col = if is_general {
                        7
                    } else if is_tainted {
                        vis_len
                    } else {
                        (vis_len + 1) / 2
                    };
                    if down || (!is_general && wheel < -25.0) {
                        self.char_unlock_sel = (self.char_unlock_sel + 1) % vis_len;
                    } else if up || (!is_general && wheel > 25.0) {
                        self.char_unlock_sel = (self.char_unlock_sel + vis_len - 1) % vis_len;
                    } else if right {
                        if !is_tainted && self.char_unlock_sel + rows_per_col < vis_len {
                            self.char_unlock_sel += rows_per_col;
                        } else if is_general {
                            self.apply_action(ctx, UiAction::CharUnlockPageDelta(1));
                        } else {
                            self.apply_action(ctx, UiAction::CharWheelDelta(1));
                        }
                    } else if left {
                        if !is_tainted && self.char_unlock_sel >= rows_per_col {
                            self.char_unlock_sel -= rows_per_col;
                        } else if is_general {
                            self.apply_action(ctx, UiAction::CharUnlockPageDelta(-1));
                        } else {
                            self.apply_action(ctx, UiAction::CharWheelDelta(-1));
                        }
                    }
                } else if right {
                    self.apply_action(ctx, UiAction::CharWheelDelta(1));
                } else if left {
                    self.apply_action(ctx, UiAction::CharWheelDelta(-1));
                }
            }
            WorldScreen::Secrets => {
                let step = if shift { 10 } else { 1 };
                if f_key {
                    self.apply_action(ctx, UiAction::SecretFilterCycle);
                } else if right || wheel < -25.0 {
                    self.apply_action(ctx, UiAction::SecretDelta(step));
                } else if left || wheel > 25.0 {
                    self.apply_action(ctx, UiAction::SecretDelta(-step));
                } else if pg_dn {
                    self.apply_action(ctx, UiAction::SecretDelta(10));
                } else if pg_up {
                    self.apply_action(ctx, UiAction::SecretDelta(-10));
                }
            }
            WorldScreen::StuffIFound => {
                if f_key {
                    self.apply_action(ctx, UiAction::ItemFilterCycle);
                } else if right || pg_dn || wheel < -28.0 {
                    self.apply_action(ctx, UiAction::ItemPageDelta(1));
                } else if left || pg_up || wheel > 28.0 {
                    self.apply_action(ctx, UiAction::ItemPageDelta(-1));
                }
            }
            WorldScreen::Challenges => {
                if f_key {
                    self.apply_action(ctx, UiAction::ChallengeFilterCycle);
                } else if down {
                    self.apply_action(ctx, UiAction::ChallengeDelta(1));
                } else if up {
                    self.apply_action(ctx, UiAction::ChallengeDelta(-1));
                } else if pg_dn {
                    self.apply_action(ctx, UiAction::ChallengeDelta(6));
                } else if pg_up {
                    self.apply_action(ctx, UiAction::ChallengeDelta(-6));
                } else if wheel.abs() > 0.1 {
                    // Gentle wheel accumulator so scrolling moves smoothly 1 challenge at a time
                    self.challenge_wheel_accum += wheel;
                    const NOTCH: f32 = 44.0;
                    if self.challenge_wheel_accum <= -NOTCH {
                        self.challenge_wheel_accum = 0.0;
                        self.apply_action(ctx, UiAction::ChallengeDelta(1));
                    } else if self.challenge_wheel_accum >= NOTCH {
                        self.challenge_wheel_accum = 0.0;
                        self.apply_action(ctx, UiAction::ChallengeDelta(-1));
                    }
                }
            }
            WorldScreen::Bestiary => {
                if f_key {
                    self.apply_action(ctx, UiAction::BestiarySortCycle);
                } else if ctx.input(|i| i.key_pressed(Key::Tab)) {
                    self.apply_action(ctx, UiAction::BestiaryToggleBosses);
                } else if pg_dn || wheel < -25.0 {
                    self.apply_action(ctx, UiAction::BestiaryPageDelta(1));
                } else if pg_up || wheel > 25.0 {
                    self.apply_action(ctx, UiAction::BestiaryPageDelta(-1));
                } else if right {
                    self.apply_action(ctx, UiAction::BestiaryGridMove(1, 0));
                } else if left {
                    self.apply_action(ctx, UiAction::BestiaryGridMove(-1, 0));
                } else if down {
                    self.apply_action(ctx, UiAction::BestiaryGridMove(0, 1));
                } else if up {
                    self.apply_action(ctx, UiAction::BestiaryGridMove(0, -1));
                }
            }
            WorldScreen::RoomScanner => {
                let total = self.scanner.item_count();
                let num_pages = ((total + 3) / 4).max(1);
                let page = self.scanner.page.min(num_pages - 1);
                let vis_len = total.saturating_sub(page * 4).min(4);

                if enter && vis_len > 0 {
                    let idx = self.scanner.selected_idx.min(vis_len - 1);
                    self.apply_action(ctx, UiAction::ScanClickItem(idx));
                } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::A)) {
                    self.apply_action(ctx, UiAction::ScanOpenImage);
                } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::M)) {
                    self.apply_action(ctx, UiAction::ScanCycleModel);
                } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::R)) {
                    self.apply_action(ctx, UiAction::ScanRefreshOllama);
                } else if ctx.input(|i| !i.modifiers.ctrl && i.key_pressed(Key::I)) {
                    self.apply_action(ctx, UiAction::OnboardingOpen);
                } else if pg_dn || right {
                    self.apply_action(ctx, UiAction::ScanPageDelta(1));
                } else if pg_up || left {
                    self.apply_action(ctx, UiAction::ScanPageDelta(-1));
                } else if vis_len > 0 {
                    if down || wheel < -25.0 {
                        self.scanner.selected_idx = (self.scanner.selected_idx + 1) % vis_len;
                    } else if up || wheel > 25.0 {
                        self.scanner.selected_idx =
                            (self.scanner.selected_idx + vis_len - 1) % vis_len;
                    }
                }
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn open_folder(path: &Path) {
    let dir = path.parent().unwrap_or(path);
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(dir).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(dir).spawn();
}

#[cfg(target_arch = "wasm32")]
fn open_folder(_path: &std::path::Path) {}

impl eframe::App for IsaacApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;

        if !self.applied_initial_pin {
            self.applied_initial_pin = true;
            if self.config.always_on_top {
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                    egui::WindowLevel::AlwaysOnTop,
                ));
            }
        }

        self.handle_keyboard(ctx);

        // Advance 3D Spring Camera & all smooth animations!
        let mut animating = self.camera.step(dt);

        let target_tainted = if self.is_tainted_visual_active() { 1.0 } else { 0.0 };
        if (self.tainted_blend - target_tainted).abs() > 0.004 {
            self.tainted_blend += (target_tainted - self.tainted_blend) * (1.0 - (-10.0 * dt).exp());
            animating = true;
        } else {
            self.tainted_blend = target_tainted;
        }

        // Character wheel circular spring
        let roster_len = self
            .save
            .as_ref()
            .map(|s| roster_indices(s, self.tainted_roster).len())
            .unwrap_or(0);
        if roster_len > 0 {
            let d = shortest_wrap_delta(self.char_wheel_anim, self.char_wheel_idx as f32, roster_len);
            if d.abs() > 0.003 {
                self.char_wheel_anim =
                    (self.char_wheel_anim + d * (1.0 - (-14.0 * dt).exp())).rem_euclid(roster_len as f32);
                animating = true;
            } else {
                self.char_wheel_anim = self.char_wheel_idx as f32;
            }
        }

        // Secrets ribbon & card pop
        let s_diff = self.secret_pos as f32 - self.secret_anim;
        if s_diff.abs() > 0.003 {
            self.secret_anim += s_diff * (1.0 - (-14.0 * dt).exp());
            animating = true;
        } else {
            self.secret_anim = self.secret_pos as f32;
        }
        if (1.0 - self.secret_card_pop).abs() > 0.003 {
            self.secret_card_pop += (1.0 - self.secret_card_pop) * (1.0 - (-16.0 * dt).exp());
            animating = true;
        } else {
            self.secret_card_pop = 1.0;
        }

        // Collection page slide
        if self.items_page_slide.abs() > 0.4 {
            self.items_page_slide *= 1.0 - (1.0 - (-16.0 * dt).exp());
            animating = true;
        } else {
            self.items_page_slide = 0.0;
        }

        // Challenges smooth unhurried vertical scroll (`challengemenu.anm2`)
        let tgt_ch_scroll = challenge_target_scroll(&self.anm2, self.challenge_sel);
        let ch_diff = tgt_ch_scroll - self.challenge_scroll_y;
        if ch_diff.abs() > 0.25 {
            self.challenge_scroll_y += ch_diff * (1.0 - (-6.2 * dt).exp());
            animating = true;
        } else {
            self.challenge_scroll_y = tgt_ch_scroll;
        }

        // File Select smooth lift (-10px) & brightness (165..255) matching `saveselectmenu.anm2`!
        let k_file = 1.0 - (-16.0 * dt).exp();
        for i in 0..3 {
            let is_sel = i == self.file_selected;
            let tgt_lift = if is_sel { -10.0 } else { 0.0 };
            let tgt_bright = if is_sel { 1.0 } else { 0.65 };
            if (self.file_lifts[i] - tgt_lift).abs() > 0.05 {
                self.file_lifts[i] += (tgt_lift - self.file_lifts[i]) * k_file;
                animating = true;
            } else {
                self.file_lifts[i] = tgt_lift;
            }
            if (self.file_bright[i] - tgt_bright).abs() > 0.005 {
                self.file_bright[i] += (tgt_bright - self.file_bright[i]) * k_file;
                animating = true;
            } else {
                self.file_bright[i] = tgt_bright;
            }
        }

        // File Select bottom strips (`RE-ESCANEAR`, `BACKUPS`) smooth hover & click springs!
        let k_strip_press = 1.0 - (-18.0 * dt).exp();
        for i in 0..2 {
            let tgt_hov = if self.file_strip_hovered_now[i] { 1.0 } else { 0.0 };
            if (self.file_strip_hover[i] - tgt_hov).abs() > 0.005 {
                self.file_strip_hover[i] += (tgt_hov - self.file_strip_hover[i]) * k_file;
                animating = true;
            } else {
                self.file_strip_hover[i] = tgt_hov;
            }
            let tgt_prs = if self.file_strip_down_now[i] { 1.0 } else { 0.0 };
            if (self.file_strip_press[i] - tgt_prs).abs() > 0.005 {
                self.file_strip_press[i] += (tgt_prs - self.file_strip_press[i]) * k_strip_press;
                animating = true;
            } else {
                self.file_strip_press[i] = tgt_prs;
            }
        }

        let tainted_now = self.tainted_blend > 0.5;
        if tainted_now != self.last_tainted_visual {
            self.last_tainted_visual = tainted_now;
            apply_sketchbook_visuals(ctx, tainted_now);
        }

        self.poll_live_updates();

        #[cfg(target_arch = "wasm32")]
        {
            // Keep WebGL backing store synced with CSS size * DPR so Retina mobile
            // renders at full native crispness AND touch clientX/Y matches egui points 1:1.
            if let Some(win) = web_sys::window() {
                let dpr = win.device_pixel_ratio();
                if dpr > 0.0 && dpr.is_finite() {
                    if let Some(doc) = win.document() {
                        if let Some(el) = doc.get_element_by_id("isaac_canvas") {
                            use wasm_bindgen::JsCast;
                            if let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() {
                                let rect = canvas.get_bounding_client_rect();
                                let want_w = (rect.width() * dpr).round().max(1.0) as u32;
                                let want_h = (rect.height() * dpr).round().max(1.0) as u32;
                                if canvas.width().abs_diff(want_w) > 2
                                    || canvas.height().abs_diff(want_h) > 2
                                {
                                    canvas.set_width(want_w);
                                    canvas.set_height(want_h);
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                }
            }

            if self
                .assets
                .poll_web_loads(ctx, &mut self.metadata, &mut self.anm2)
            {
                self.ach_names = self
                    .metadata
                    .achievements
                    .iter()
                    .map(|(&id, m)| (id, m.name.clone()))
                    .collect();
                self.challenge_scroll_y = challenge_target_scroll(&self.anm2, self.challenge_sel);
                self.pick_best_default_character();
                self.pick_default_secret();
            }
            self.handle_web_uploads_and_drops(ctx);

            let (done, total, ready) = self.assets.web_loading_progress();
            if !ready {
                ctx.request_repaint();
                let time = ctx.input(|i| i.time);
                let boil = ((time * 4.0) as u64) % 2 == 1;
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(Color32::from_rgb(204, 190, 187))
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show(ctx, |ui| {
                        let full = ui.max_rect();
                        let p = ui.painter();
                        let s = (full.width() / 480.0).min(full.height() / 270.0).max(0.25);
                        let stage = Rect::from_center_size(
                            full.center(),
                            Vec2::new(480.0 * s, 270.0 * s),
                        );
                        let to_scr = |wx: f32, wy: f32| -> Pos2 {
                            Pos2::new(stage.left() + wx * s, stage.top() + wy * s)
                        };

                        // Soft warm vignette (use official menuoverlay.png the instant it arrives)
                        if let Some(ref ov) = self.assets.menuoverlay {
                            p.image(
                                ov.id(),
                                full,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::from_rgba_unmultiplied(115, 92, 84, 98),
                            );
                        }

                        // Exact TitleScreen custom logo shadow + bobbing top half (seamless handoff!)
                        if let Some(ref logo) = self.assets.custom_logo {
                            let sh_r = Rect::from_min_max(to_scr(0.0, 2.0), to_scr(480.0, 162.0));
                            p.image(
                                logo.id(),
                                sh_r,
                                Rect::from_min_max(Pos2::new(0.0, 0.5), Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            let bob = (time as f32 * 3.2).sin() * 1.4;
                            let lg_r = Rect::from_min_max(
                                to_scr(0.0, -2.0 + bob),
                                to_scr(480.0, 158.0 + bob),
                            );
                            p.image(
                                logo.id(),
                                lg_r,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 0.5)),
                                Color32::WHITE,
                            );
                        }

                        // Authentic hand-drawn ragged paper card (`#E9DADF`) with 4fps boil + thumbtack
                        let ink = Color32::from_rgb(55, 43, 45);
                        let paper = Color32::from_rgb(233, 218, 223);
                        let trough = Color32::from_rgb(212, 196, 198);
                        let blood = Color32::from_rgb(179, 34, 34);
                        let blood_dark = Color32::from_rgb(128, 22, 24);
                        let shadow = Color32::from_rgba_unmultiplied(55, 43, 45, 72);

                        let j = if boil { 0.8_f32 } else { -0.8_f32 };
                        let card_pts_w: [(f32, f32); 12] = [
                            (112.0, 174.0 + j * 0.4),
                            (185.0, 172.5 - j * 0.5),
                            (240.0, 174.0 + j * 0.3),
                            (305.0, 172.0 - j * 0.4),
                            (368.0, 174.5 + j * 0.4),
                            (370.0 + j * 0.4, 204.0),
                            (367.5, 238.0 - j * 0.4),
                            (298.0, 239.5 + j * 0.5),
                            (236.0, 237.5 - j * 0.4),
                            (168.0, 240.0 + j * 0.4),
                            (113.0, 237.5 - j * 0.3),
                            (110.5 - j * 0.4, 206.0),
                        ];
                        let sh_poly: Vec<Pos2> = card_pts_w
                            .iter()
                            .map(|&(x, y)| to_scr(x + 3.0, y + 3.5))
                            .collect();
                        let card_poly: Vec<Pos2> =
                            card_pts_w.iter().map(|&(x, y)| to_scr(x, y)).collect();
                        p.add(egui::Shape::convex_polygon(
                            sh_poly,
                            shadow,
                            egui::Stroke::NONE,
                        ));
                        p.add(egui::Shape::convex_polygon(
                            card_poly.clone(),
                            paper,
                            egui::Stroke::new((1.8 * s).max(1.5), ink),
                        ));

                        // Top metal thumbtack (exact Isaac menu pin style)
                        let pin_c = to_scr(240.0, 173.0);
                        p.circle_filled(
                            pin_c + Vec2::new(1.5 * s, 2.0 * s),
                            5.2 * s,
                            Color32::from_rgba_unmultiplied(40, 30, 30, 95),
                        );
                        p.circle_filled(pin_c, 5.0 * s, Color32::from_rgb(132, 124, 126));
                        p.circle_filled(
                            pin_c - Vec2::new(1.3 * s, 1.3 * s),
                            1.8 * s,
                            Color32::from_rgb(218, 210, 212),
                        );
                        p.circle_stroke(pin_c, 5.0 * s, egui::Stroke::new((1.5 * s).max(1.2), ink));

                        // Hand-inked progress bar trough + crimson ink hatched fill
                        let frac = (done as f32 / total.max(1) as f32).clamp(0.0, 1.0);
                        let bx0 = 132.0_f32;
                        let bx1 = 348.0_f32;
                        let by0 = 205.0_f32;
                        let by1 = 221.0_f32;
                        let bar_r = Rect::from_min_max(to_scr(bx0, by0), to_scr(bx1, by1));
                        p.rect_filled(bar_r, 0.0, trough);

                        let fill_w = (bx1 - bx0) * frac;
                        if fill_w > 1.0 {
                            let fill_r =
                                Rect::from_min_max(to_scr(bx0, by0), to_scr(bx0 + fill_w, by1));
                            p.rect_filled(fill_r, 0.0, blood);
                            // Diagonal hand-inked hatch lines inside crimson fill
                            let mut hx = bx0 + 4.0 + if boil { 2.0 } else { 0.0 };
                            while hx < bx0 + fill_w - 2.0 {
                                let x_top = (hx + 5.0).min(bx0 + fill_w);
                                p.line_segment(
                                    [to_scr(hx, by1 - 1.0), to_scr(x_top, by0 + 1.0)],
                                    egui::Stroke::new((1.0 * s).max(1.0), blood_dark),
                                );
                                hx += 9.0;
                            }
                        }

                        // Hand-sketched irregular double border around progress bar
                        let stroke_w = (1.6 * s).max(1.4);
                        let corners = [
                            to_scr(bx0 - 0.5, by0 + j * 0.35),
                            to_scr(bx1 + 0.5, by0 - j * 0.35),
                            to_scr(bx1 + 0.3, by1 + j * 0.35),
                            to_scr(bx0 - 0.4, by1 - j * 0.35),
                        ];
                        for i in 0..4 {
                            p.line_segment(
                                [corners[i], corners[(i + 1) % 4]],
                                egui::Stroke::new(stroke_w, ink),
                            );
                        }

                        // Percentage & title using official Isaac BMFont as soon as it arrives!
                        let pct = (frac * 100.0).round() as u32;
                        let label = format!("CARGANDO CUADERNO... {pct}%");
                        let text_pos = to_scr(240.0, 191.0);
                        if let Some(ref f) = self.assets.font_hand {
                            f.draw(p, text_pos, egui::Align2::CENTER_CENTER, &label, 0.56 * s, ink);
                        } else if let Some(ref f) = self.assets.font_menu {
                            f.draw(p, text_pos, egui::Align2::CENTER_CENTER, &label, 0.72 * s, ink);
                        } else {
                            p.text(
                                text_pos,
                                egui::Align2::CENTER_CENTER,
                                &label,
                                isaac_theme::display_font((11.5 * s).clamp(11.0, 22.0)),
                                ink,
                            );
                        }
                    });
                return;
            }
        }

        if let Some(mode) = self.scanner.poll_hotkey() {
            match mode {
                ScanTriggerMode::FullScreen => self.trigger_room_scan(ctx, None, false),
                ScanTriggerMode::QuickOverlay => self.trigger_room_scan(ctx, None, true),
            }
        }
        let (new_img, installed_model, auto_eval) = self.scanner.poll_worker();
        if let Some(img) = new_img {
            self.assets.set_scan_preview(ctx, &img);
        }
        if let Some(idx) = auto_eval {
            self.scanner
                .evaluate_item_at(idx, ctx.clone(), self.config.ollama_url.clone());
        }
        if let Some(model) = installed_model {
            self.config.ollama_model = model;
            self.config.onboarding_done = true;
            save_config(&self.config);
        }
        // First-run onboarding: if user has never seen onboarding & has no vision model yet, show modal!
        if self.scanner.initial_probe_done && !self.onboarding_auto_checked {
            self.onboarding_auto_checked = true;
            if !self.config.onboarding_done {
                if self.scanner.available_models.is_empty() {
                    self.onboarding_open = true;
                } else {
                    self.config.onboarding_done = true;
                    save_config(&self.config);
                }
            }
        }
        if self.scanner.is_busy() || self.scanner.is_installing() {
            animating = true;
        }

        if animating {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        let time = ctx.input(|i| i.time);
        let boil_frame = ((time * 4.0) as u64) % 2 == 1;
        let cursor_bob = (time as f32 * 7.0).sin() * 2.2;

        let mut pending_click: Option<UiAction> = None;
        let mut pending_hover: Option<UiAction> = None;
        let mut pending_secondary: Option<PathBuf> = None;
        let mut hovered_file_slot: Option<usize> = None;
        let mut hovered_strips = [false; 2];
        let mut down_strips = [false; 2];

        // FULL WINDOW = Continuous 3D Binding of Isaac Sketchbook Canvas (ZERO header bars!)
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                let vp = self.camera.viewport(full_rect);
                let hover_pos = ui.input(|i| i.pointer.hover_pos());
                let click_pos = ui.input(|i| {
                    i.events
                        .iter()
                        .rev()
                        .find_map(|ev| match ev {
                            egui::Event::PointerButton {
                                pos,
                                pressed: false,
                                ..
                            } => Some(*pos),
                            _ => None,
                        })
                        .or_else(|| i.pointer.interact_pos())
                        .or_else(|| i.pointer.press_origin())
                        .or_else(|| i.pointer.hover_pos())
                        .or_else(|| i.pointer.latest_pos())
                });
                let hovered_world_pos = hover_pos.map(|p| vp.unproject_plane(p));

                let hits: Vec<Hitbox> = {
                    let snap = WorldSnapshot {
                        active_screen: self.screen,
                        time,
                        boil_frame,
                        cursor_bob,
                        saves: &self.saves,
                        active_path: self.active_path.as_ref(),
                        save: self.save.as_ref(),
                        metadata: &self.metadata,
                        anm2: &self.anm2,
                        live_feed: &self.live_feed,
                        always_on_top: self.config.always_on_top,
                        show_backups: self.config.show_backups,
                        search_open: self.search_open,
                        file_selected: self.file_selected,
                        file_page: self.file_page,
                        file_lifts: self.file_lifts,
                        file_bright: self.file_bright,
                        file_strip_hover: self.file_strip_hover,
                        file_strip_press: self.file_strip_press,
                        main_menu_idx: self.main_menu_idx,
                        tainted_roster: self.tainted_roster,
                        tainted_blend: self.tainted_blend,
                        char_wheel_idx: self.char_wheel_idx,
                        char_wheel_anim: self.char_wheel_anim,
                        char_diff_idx: self.char_diff_idx,
                        char_unlock_filter: self.char_unlock_filter,
                        char_unlock_sel: self.char_unlock_sel,
                        char_unlock_page: self.char_unlock_page,
                        achs_filter: self.achs_filter,
                        achs_search: &self.achs_search,
                        secret_pos: self.secret_pos,
                        secret_anim: self.secret_anim,
                        secret_card_pop: self.secret_card_pop,
                        items_filter: self.items_filter,
                        items_search: &self.items_search,
                        items_page: self.items_page,
                        items_page_slide: self.items_page_slide,
                        selected_item_id: self.selected_item_id,
                        challenges_filter: self.challenges_filter,
                        challenges_search: &self.challenges_search,
                        challenge_sel: self.challenge_sel,
                        challenge_scroll_y: self.challenge_scroll_y,
                        bestiary_sort: self.bestiary_sort,
                        bestiary_search: &self.bestiary_search,
                        bestiary_idx: self.bestiary_idx,
                        bestiary_page: self.bestiary_page,
                        scan_status: &self.scanner.status,
                        scan_result: self.scanner.last_result.as_ref(),
                        scan_has_image: self.assets.scan_preview.is_some(),
                        scan_selected: self.scanner.selected_idx,
                        scan_page: self.scanner.page,
                        scan_ollama_installed: self.scanner.ollama_installed,
                        scan_ollama_online: self.scanner.ollama_online,
                        scan_model: &self.scanner.active_model,
                        scan_global_hotkey: self.scanner.global_hotkey_active,
                        scan_overlay_open: self.scan_overlay_open,
                        onboarding_open: self.onboarding_open,
                        onboarding_model_idx: self.scanner.onboarding_model_idx,
                        install_status: &self.scanner.install_status,
                        hovered_world_pos,
                    };
                    let mut canvas = EguiCanvas::new(ctx, ui.painter(), &mut self.assets, vp);
                    render_world(&mut canvas, &snap)
                };

                // Interactive world-space hit testing (front-to-back by `wz`)
                let mut sorted_hits = hits;
                sorted_hits.sort_by(|a, b| {
                    b.wz.partial_cmp(&a.wz).unwrap_or(std::cmp::Ordering::Equal)
                });

                let clicked_primary = ui.input(|i| i.pointer.primary_clicked());
                let primary_down = ui.input(|i| i.pointer.primary_down());
                let clicked_secondary = ui.input(|i| i.pointer.secondary_clicked());
                let mut any_hover = false;

                if let Some(p_scr) = hover_pos {
                    for h in &sorted_hits {
                        let s_rect = vp.project_rect(h.world_rect, h.wz);
                        if s_rect.contains(p_scr) {
                            any_hover = true;
                            match h.action {
                                UiAction::SelectFileSlot(abs_idx) => {
                                    hovered_file_slot = Some(abs_idx % 3);
                                }
                                UiAction::RescanSaves => {
                                    hovered_strips[0] = true;
                                    down_strips[0] = primary_down;
                                }
                                UiAction::BrowseSave if h.world_rect.height() < 40.0 => {
                                    hovered_strips[0] = true;
                                    down_strips[0] = primary_down;
                                }
                                UiAction::ToggleBackups => {
                                    hovered_strips[1] = true;
                                    down_strips[1] = primary_down;
                                }
                                _ => {}
                            }
                            if let Some(ref ha) = h.hover_action {
                                pending_hover = Some(ha.clone());
                            }
                            break;
                        }
                    }
                }

                // Touch-safe click hit-testing (uses interact_pos/latest_pos so mobile taps always register!)
                if clicked_primary || clicked_secondary {
                    if let Some(p_scr) = click_pos {
                        for h in &sorted_hits {
                            let s_rect = vp.project_rect(h.world_rect, h.wz);
                            if s_rect.contains(p_scr) {
                                if clicked_primary {
                                    pending_click = Some(h.action.clone());
                                } else if clicked_secondary {
                                    if let Some(ref sp) = h.secondary_path {
                                        pending_secondary = Some(sp.clone());
                                    }
                                }
                                break;
                            }
                        }
                    }
                }

                if any_hover {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            });

        self.file_strip_hovered_now = hovered_strips;
        self.file_strip_down_now = down_strips;
        if let Some(slot_i) = hovered_file_slot {
            self.file_selected = slot_i;
        }
        if let Some(ha) = pending_hover {
            self.apply_action(ctx, ha);
        }
        if let Some(sp) = pending_secondary {
            open_folder(&sp);
        } else if let Some(act) = pending_click {
            self.apply_action(ctx, act);
        }
    }
}

/// Offline pixel-exact preview renderer (`--render-previews <out_dir>`) using the EXACT same
/// `render_world(...)` code, BMFonts, official sprites, Nano Banana logo, and user's real save!
#[cfg(not(target_arch = "wasm32"))]
fn render_all_previews(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir failed: {e}"))?;

    let config = load_config();
    let metadata = load_game_metadata();
    let saves = discover_saves(&config.custom_paths, config.show_backups);
    let active_path = if !config.selected_save.is_empty() && Path::new(&config.selected_save).is_file() {
        Some(PathBuf::from(&config.selected_save))
    } else {
        saves.first().map(|s| s.path.clone())
    };
    let save = active_path.as_ref().and_then(|p| parse_save_file(p).ok());
    let mut cpu_assets = CpuAssets::load();

    let best_char = save
        .as_ref()
        .and_then(|s| {
            roster_indices(s, false)
                .into_iter()
                .enumerate()
                .max_by_key(|(_, ci)| (s.characters[*ci].hard_done, s.characters[*ci].normal_done))
                .map(|(pos, _)| pos)
        })
        .unwrap_or(0);
    let best_secret = save
        .as_ref()
        .and_then(|s| s.unlocked_achievements.iter().next_back().copied())
        .map(|id| id.saturating_sub(1))
        .unwrap_or(0);

    let w = 960u32;
    let h = 540u32;
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32));

    let first_boss_page = save
        .as_ref()
        .map(|s| build_bestiary_book(s, &metadata, BestiarySort::Book, "").1)
        .unwrap_or(0);
    // Find a missing locked collectible to preview the unlock guide in Stuff I Found!
    let missing_item_id = save.as_ref().and_then(|s| {
        metadata
            .collectible_achievements
            .iter()
            .find(|(&iid, &aid)| {
                iid <= s.total_collectible_slots
                    && !s.collected_items.contains(&iid)
                    && !s.unlocked_achievements.contains(&aid)
            })
            .map(|(&iid, _)| iid)
    });
    // Find an unseen monster/boss page & slot to preview Bestiary location guide!
    let unseen_bestiary = save
        .as_ref()
        .and_then(|s| {
            let (pages, _) = build_bestiary_book(s, &metadata, BestiarySort::Book, "");
            for (pi, p) in pages.iter().enumerate() {
                if let Some(si) = p.entries.iter().position(|e| !e.seen) {
                    return Some((pi, si));
                }
            }
            None
        })
        .unwrap_or((first_boss_page, 0));

    // (fname, screen, custom_cam, tainted, diff_idx, bestiary_sort, bestiary_page, bestiary_slot, secret_override, challenge_sel, item_override, unlock_filter, search_open)
    let shots: &[(&str, WorldScreen, Option<(Pos2, f32)>, bool, usize, BestiarySort, usize, usize, Option<usize>, usize, Option<usize>, CharUnlockFilter, bool)] = &[
        ("01_title.png", WorldScreen::Title, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("02_file_select.png", WorldScreen::FileSelect, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("02b_file_select_hover.png", WorldScreen::FileSelect, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("03_main_menu.png", WorldScreen::MainMenu, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("04_who_am_i_normal.png", WorldScreen::WhoAmI, None, false, 2, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("05_who_am_i_tainted.png", WorldScreen::WhoAmI, None, true, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("05b_char_unlocks_normal.png", WorldScreen::CharacterUnlocks, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("05c_char_unlocks_tainted.png", WorldScreen::CharacterUnlocks, None, true, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("05d_char_unlocks_general.png", WorldScreen::CharacterUnlocks, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::General, false),
        ("07_stuff_i_found.png", WorldScreen::StuffIFound, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("07b_items_missing_guide.png", WorldScreen::StuffIFound, None, false, 1, BestiarySort::Book, 0, 0, None, 0, missing_item_id, CharUnlockFilter::All, false),
        ("07c_search_open.png", WorldScreen::StuffIFound, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, true),
        ("08_secrets.png", WorldScreen::Secrets, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("08b_secrets_locked.png", WorldScreen::Secrets, None, false, 1, BestiarySort::Book, 0, 0, Some(490), 0, None, CharUnlockFilter::All, false),
        ("09_challenges.png", WorldScreen::Challenges, None, false, 1, BestiarySort::Book, 0, 0, None, 3, None, CharUnlockFilter::All, false),
        ("09b_challenges_bottom.png", WorldScreen::Challenges, None, false, 1, BestiarySort::Book, 0, 0, None, 43, None, CharUnlockFilter::All, false),
        ("10_bestiary.png", WorldScreen::Bestiary, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("10b_bestiary_boss.png", WorldScreen::Bestiary, None, false, 1, BestiarySort::Book, first_boss_page, 2, None, 0, None, CharUnlockFilter::All, false),
        ("10c_bestiary_unknown.png", WorldScreen::Bestiary, None, false, 1, BestiarySort::Book, unseen_bestiary.0, unseen_bestiary.1, None, 0, None, CharUnlockFilter::All, false),
        ("10d_bestiary_missing_filter.png", WorldScreen::Bestiary, None, false, 1, BestiarySort::Missing, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("11_room_scanner.png", WorldScreen::RoomScanner, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("11b_room_scanner_overlay.png", WorldScreen::WhoAmI, None, false, 2, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("12_onboarding.png", WorldScreen::Title, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
        ("12b_onboarding_progress.png", WorldScreen::Title, None, false, 1, BestiarySort::Book, 0, 0, None, 0, None, CharUnlockFilter::All, false),
    ];

    let (sample_scan, sample_scan_img) = sample_preview_scan(&metadata, save.as_ref());
    cpu_assets.set_scan_preview(sample_scan_img);
    let preview_scan_status = ScanStatus::Ready;
    let preview_install_idle = ModelInstallStatus::Idle;
    let preview_install_pulling = ModelInstallStatus::Pulling {
        model: "qwen2.5vl:7b".into(),
        status_text: "pulling 87c0f1b2...".into(),
        completed: 2_650_000_000,
        total: 6_000_000_000,
    };

    let anm2_clone = cpu_assets.anm2.clone();
    for &(fname, scr, custom_cam, tainted, d_idx, b_sort, b_page, b_slot, sec_ov, ch_sel, item_ov, u_flt, srch_open) in shots {
        let mut cam = Camera3D::at_screen(scr);
        if let Some((pos, height)) = custom_cam {
            cam.snap_to(pos, height);
        }
        let vp = cam.viewport(screen_rect);
        let sec_pos = sec_ov.unwrap_or(best_secret);
        let ch_scroll = challenge_target_scroll(&anm2_clone, ch_sel);
        let snap = WorldSnapshot {
            active_screen: scr,
            time: 1.2,
            boil_frame: false,
            cursor_bob: 0.0,
            saves: &saves,
            active_path: active_path.as_ref(),
            save: save.as_ref(),
            metadata: &metadata,
            anm2: &anm2_clone,
            live_feed: &[],
            always_on_top: false,
            show_backups: false,
            search_open: srch_open,
            file_selected: 0,
            file_page: 0,
            file_lifts: [-10.0, 0.0, 0.0],
            file_bright: [1.0, 0.72, 0.72],
            file_strip_hover: if fname == "02b_file_select_hover.png" {
                [1.0, 0.0]
            } else {
                [0.0, 0.0]
            },
            file_strip_press: [0.0, 0.0],
            main_menu_idx: 0,
            tainted_roster: tainted,
            tainted_blend: if tainted { 1.0 } else { 0.0 },
            char_wheel_idx: if tainted { 0 } else { best_char },
            char_wheel_anim: if tainted { 0.0 } else { best_char as f32 },
            char_diff_idx: d_idx,
            char_unlock_filter: u_flt,
            char_unlock_sel: if u_flt == CharUnlockFilter::General || tainted { 0 } else { 6 },
            char_unlock_page: 0,
            achs_filter: AchFilter::All,
            achs_search: "",
            secret_pos: sec_pos,
            secret_anim: sec_pos as f32,
            secret_card_pop: 1.0,
            items_filter: ItemFilter::All,
            items_search: if srch_open { "brimstone" } else { "" },
            items_page: 0,
            items_page_slide: 0.0,
            selected_item_id: item_ov,
            challenges_filter: ChallengeFilter::All,
            challenges_search: "",
            challenge_sel: ch_sel,
            challenge_scroll_y: ch_scroll,
            bestiary_sort: b_sort,
            bestiary_search: "",
            bestiary_idx: b_slot,
            bestiary_page: b_page,
            scan_status: &preview_scan_status,
            scan_result: Some(&sample_scan),
            scan_has_image: true,
            scan_selected: 0,
            scan_page: 0,
            scan_ollama_installed: true,
            scan_ollama_online: true,
            scan_model: "qwen2.5vl:7b",
            scan_global_hotkey: true,
            scan_overlay_open: fname == "11b_room_scanner_overlay.png",
            onboarding_open: fname == "12_onboarding.png" || fname == "12b_onboarding_progress.png",
            onboarding_model_idx: 0,
            install_status: if fname == "12b_onboarding_progress.png" {
                &preview_install_pulling
            } else {
                &preview_install_idle
            },
            hovered_world_pos: None,
        };
        let mut canvas = CpuCanvas::new(w, h, &mut cpu_assets, vp);
        let _ = render_world(&mut canvas, &snap);
        let dst = out_dir.join(fname);
        canvas
            .img
            .save(&dst)
            .map_err(|e| format!("save {} failed: {e}", dst.display()))?;
        println!("Rendered {}", dst.display());
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--render-previews") {
        let dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("previews"));
        if let Err(e) = render_all_previews(&dir) {
            eprintln!("Preview render error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(pos) = args.iter().position(|a| a == "--export-web-bundle") {
        let dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("dist"));
        let metadata = load_game_metadata();
        if let Err(e) = game_assets::export_web_bundle(&dir, &metadata) {
            eprintln!("Web bundle export error: {e}");
            std::process::exit(1);
        }
        println!("Exported web bundle to {}", dir.display());
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("The Binding of Isaac — Save Viewer")
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([960.0, 540.0])
            .with_icon(make_window_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "The Binding of Isaac — Save Viewer",
        options,
        Box::new(|cc| Ok(Box::new(IsaacApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");

        let canvas = document
            .get_element_by_id("isaac_canvas")
            .expect("Failed to find #isaac_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("#isaac_canvas is not an HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(IsaacApp::new(cc)))),
            )
            .await;

        if let Some(loading_el) = document.get_element_by_id("loading_overlay") {
            match start_result {
                Ok(_) => {
                    loading_el.remove();
                }
                Err(e) => {
                    loading_el.set_inner_html(&format!(
                        "<p style='color:#B32222;font-family:monospace'>WebGL/WASM error: {:?}</p>",
                        e
                    ));
                }
            }
        }
    });
}
