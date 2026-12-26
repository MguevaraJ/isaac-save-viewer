//! Lightweight parser for official The Binding of Isaac: Repentance+ `.anm2` layout files.
//! Reads directly from the user's local `game_assets/ui/main menu/` cache so Character Select
//! (`charactermenu.anm2`, `charactermenualt.anm2`) and Challenges (`challengemenu.anm2`) render
//! every official layer at its exact game-native pixel coordinates, crops, pivots, and scales.

use crate::game_assets::PxRect;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct AnmFrame {
    pub x: f32,
    pub y: f32,
    pub pivot_x: f32,
    pub pivot_y: f32,
    pub crop: PxRect,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation_deg: f32,
    pub alpha: u8,
    pub visible: bool,
}

impl AnmFrame {
    /// Unrotated top-left world position relative to screen origin (accounting for pivot & scale).
    pub fn top_left_and_size(&self) -> (f32, f32, f32, f32) {
        let sx = self.scale_x.abs() / 100.0;
        let sy = self.scale_y.abs() / 100.0;
        let w = self.crop.w * sx;
        let h = self.crop.h * sy;
        let tl_x = self.x - self.pivot_x * sx;
        let tl_y = self.y - self.pivot_y * sy;
        (tl_x, tl_y, w, h)
    }

    pub fn is_flipped_x(&self) -> bool {
        self.scale_x < 0.0
    }
}

/// Official `.anm2` data for one character's stat/item/name overlay inside `"WHO AM I ?"`.
#[derive(Debug, Clone, Default)]
pub struct CharMenuLayout {
    pub name: Option<AnmFrame>,
    pub life_icon: Option<AnmFrame>,
    pub life_stat: Option<AnmFrame>,
    pub speed_icon: Option<AnmFrame>,
    pub speed_stat: Option<AnmFrame>,
    pub power_icon: Option<AnmFrame>,
    pub power_stat: Option<AnmFrame>,
    pub extras: Vec<(String, AnmFrame)>,
}

/// Official `.anm2` continuous-scroll layout for all 45 Challenges (`challengemenu.anm2`).
#[derive(Debug, Clone, Default)]
pub struct ChallengeMenuLayout {
    /// Static layers (paper chain, sketches, stains, numbers, doodles) in exact draw order.
    pub static_layers: Vec<(String, String, AnmFrame)>,
    /// Per-challenge (0..45) handwritten title sprite frame.
    pub titles: Vec<AnmFrame>,
    /// Per-challenge (0..45) color-matched hand-drawn strikeout sprite frame.
    pub strikeouts: Vec<AnmFrame>,
    /// Per-challenge (0..45) color-matched cursor sprite frame.
    pub cursors: Vec<AnmFrame>,
}

/// Official `.anm2` frame crops from `ui/death screen.anm2` for hand-drawn items, enemies, & bosses.
#[derive(Debug, Clone, Default)]
pub struct DeathScreenSprites {
    /// Layer 6 (`Items` -> `death items.png`): `16x16` hand-drawn ink icons, indexed by `collectible_id - 1`.
    pub items: Vec<PxRect>,
    /// Layer 5 (`Enemy` -> `death enemies.png`): `64x48` hand-drawn enemy portraits, indexed by `portrait`.
    pub enemies: Vec<PxRect>,
    /// Layer 3 (`Boss` -> `death bosses.png`): `64x48` hand-drawn boss portraits, indexed by `portrait`.
    pub bosses: Vec<PxRect>,
}

/// All parsed official `.anm2` layouts cached at startup.
#[derive(Debug, Clone, Default)]
pub struct OfficialAnm2Data {
    /// Character Select Normal (`charactermenu.anm2`), indexed by `char_id` 0..17.
    pub char_normal: HashMap<usize, CharMenuLayout>,
    /// Character Select Tainted (`charactermenualt.anm2`), indexed by base `char_id` 0..17.
    pub char_tainted: HashMap<usize, CharMenuLayout>,
    /// Challenges continuous scroll (`challengemenu.anm2`).
    pub challenges: ChallengeMenuLayout,
    /// Hand-drawn item/enemy/boss frame crops (`ui/death screen.anm2`).
    pub death_sprites: DeathScreenSprites,
}

impl OfficialAnm2Data {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(assets_root: Option<&Path>) -> Self {
        let Some(root) = assets_root else {
            return Self::default();
        };
        let menu_dir = root.join("ui/main menu");
        Self {
            char_normal: parse_char_menu_anm2(&menu_dir.join("charactermenu.anm2")),
            char_tainted: parse_char_menu_anm2(&menu_dir.join("charactermenualt.anm2")),
            challenges: parse_challenge_menu_anm2(&menu_dir.join("challengemenu.anm2")),
            death_sprites: parse_death_screen_anm2(&root.join("ui/death screen.anm2")),
        }
    }

    #[allow(dead_code)]
    pub fn from_xml_strings(
        char_normal: Option<&str>,
        char_tainted: Option<&str>,
        challenges: Option<&str>,
        death_screen: Option<&str>,
    ) -> Self {
        Self {
            char_normal: char_normal
                .map(parse_char_menu_anm2_str)
                .unwrap_or_default(),
            char_tainted: char_tainted
                .map(parse_char_menu_anm2_str)
                .unwrap_or_default(),
            challenges: challenges
                .map(parse_challenge_menu_anm2_str)
                .unwrap_or_default(),
            death_sprites: death_screen
                .map(parse_death_screen_anm2_str)
                .unwrap_or_default(),
        }
    }
}

fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let start = tag.find(&pat)? + pat.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn attr_f32(tag: &str, key: &str, default: f32) -> f32 {
    attr(tag, key)
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(default)
}

fn parse_frame_tag(tag: &str) -> AnmFrame {
    let visible = attr(tag, "Visible")
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let w = attr_f32(tag, "Width", 0.0);
    let h = attr_f32(tag, "Height", 0.0);
    AnmFrame {
        x: attr_f32(tag, "XPosition", 0.0),
        y: attr_f32(tag, "YPosition", 0.0),
        pivot_x: attr_f32(tag, "XPivot", 0.0),
        pivot_y: attr_f32(tag, "YPivot", 0.0),
        crop: PxRect::new(
            attr_f32(tag, "XCrop", 0.0),
            attr_f32(tag, "YCrop", 0.0),
            w,
            h,
        ),
        scale_x: attr_f32(tag, "XScale", 100.0),
        scale_y: attr_f32(tag, "YScale", 100.0),
        rotation_deg: attr_f32(tag, "Rotation", 0.0),
        alpha: attr_f32(tag, "AlphaTint", 255.0).clamp(0.0, 255.0) as u8,
        visible: visible && w > 0.0 && h > 0.0,
    }
}

/// Parse `<Spritesheet>` and `<Layer>` definitions from an `.anm2` XML string.
fn parse_header_maps(xml: &str) -> (HashMap<String, String>, HashMap<String, (String, String)>) {
    let mut sheets: HashMap<String, String> = HashMap::new();
    let mut layers: HashMap<String, (String, String)> = HashMap::new();

    for line in xml.lines() {
        let t = line.trim();
        if t.starts_with("<Spritesheet ") {
            if let (Some(id), Some(path)) = (attr(t, "Id"), attr(t, "Path")) {
                let fname = Path::new(path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(path)
                    .to_lowercase();
                sheets.insert(id.to_string(), fname);
            }
        } else if t.starts_with("<Layer ") {
            if let (Some(id), Some(name)) = (attr(t, "Id"), attr(t, "Name")) {
                let sheet_id = attr(t, "SpritesheetId").unwrap_or("");
                let sheet_name = sheets.get(sheet_id).cloned().unwrap_or_default();
                layers.insert(id.to_string(), (name.to_string(), sheet_name));
            }
        }
    }

    (sheets, layers)
}

fn char_anim_name_to_id(name: &str) -> Option<usize> {
    match name {
        "01_Isaac" => Some(0),
        "02_Magdalene" => Some(1),
        "03_Cain" => Some(2),
        "04_Judas" => Some(3),
        "06_Bluebaby" => Some(4),
        "05_Eve" => Some(5),
        "07_Samson" => Some(6),
        "08_Azazel" => Some(7),
        "09_Lazarus" => Some(8),
        "10_Eden" => Some(9),
        "11_TheLost" => Some(10),
        "12_Lilith" => Some(11),
        "13_Keeper" => Some(12),
        "15_Apollyon" => Some(13),
        "16_TheForgotten" => Some(14),
        "17_Bethany" => Some(15),
        "18_JacobEsau" => Some(16),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_char_menu_anm2(path: &Path) -> HashMap<usize, CharMenuLayout> {
    let Ok(xml) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_char_menu_anm2_str(&xml)
}

fn parse_char_menu_anm2_str(xml: &str) -> HashMap<usize, CharMenuLayout> {
    let mut out = HashMap::new();
    let (_sheets, layers) = parse_header_maps(xml);

    let mut cur_char: Option<usize> = None;
    let mut cur_layout = CharMenuLayout::default();
    let mut cur_layer_name: Option<String> = None;
    let mut cur_layer_vis = true;
    let mut got_first_frame = false;

    for raw in xml.lines() {
        let t = raw.trim();
        if t.starts_with("<Animation ") {
            if let Some(cid) = cur_char.take() {
                out.insert(cid, std::mem::take(&mut cur_layout));
            }
            cur_char = attr(t, "Name").and_then(char_anim_name_to_id);
            cur_layout = CharMenuLayout::default();
        } else if t.starts_with("</Animation>") {
            if let Some(cid) = cur_char.take() {
                out.insert(cid, std::mem::take(&mut cur_layout));
            }
        } else if cur_char.is_some() && t.starts_with("<LayerAnimation ") {
            let lid = attr(t, "LayerId").unwrap_or("");
            cur_layer_vis = attr(t, "Visible")
                .map(|v| !v.eq_ignore_ascii_case("false"))
                .unwrap_or(true);
            cur_layer_name = layers.get(lid).map(|(n, _)| n.clone());
            got_first_frame = false;
        } else if t.starts_with("</LayerAnimation>") {
            cur_layer_name = None;
        } else if cur_char.is_some()
            && cur_layer_vis
            && !got_first_frame
            && t.starts_with("<Frame ")
        {
            got_first_frame = true;
            let frame = parse_frame_tag(t);
            if !frame.visible {
                continue;
            }
            let Some(ref lname) = cur_layer_name else {
                continue;
            };
            match lname.as_str() {
                "Background" | "Left Arrow" | "Right Arrow" | "Unlocked By" => {}
                "Name" => cur_layout.name = Some(frame),
                "Life Icon" => cur_layout.life_icon = Some(frame),
                "Life Stat" => cur_layout.life_stat = Some(frame),
                "Speed Icon" => cur_layout.speed_icon = Some(frame),
                "Speed Stat" => cur_layout.speed_stat = Some(frame),
                "Power Icon" => cur_layout.power_icon = Some(frame),
                "Power Stat" => cur_layout.power_stat = Some(frame),
                other => {
                    // Item Icon / Item Name / Item Icon 2 / Item Name 2 / Item Icon 3 / Item Name 3 / Coins / Hearts
                    // Skip negative offscreen placeholder frames
                    if frame.x > 0.0 && frame.y > 0.0 {
                        cur_layout.extras.push((other.to_string(), frame));
                    }
                }
            }
        }
    }

    if let Some(cid) = cur_char {
        out.insert(cid, cur_layout);
    }

    out
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_challenge_menu_anm2(path: &Path) -> ChallengeMenuLayout {
    let Ok(xml) = fs::read_to_string(path) else {
        return ChallengeMenuLayout::default();
    };
    parse_challenge_menu_anm2_str(&xml)
}

fn parse_challenge_menu_anm2_str(xml: &str) -> ChallengeMenuLayout {
    let mut out = ChallengeMenuLayout::default();
    let (_sheets, layers) = parse_header_maps(xml);

    let mut in_idle = false;
    let mut cur_layer: Option<(String, String)> = None;
    let mut cur_layer_vis = true;
    let mut cur_frames: Vec<AnmFrame> = Vec::new();

    for raw in xml.lines() {
        let t = raw.trim();
        if t.starts_with("<Animation ") {
            in_idle = attr(t, "Name") == Some("Idle");
        } else if t.starts_with("</Animation>") {
            in_idle = false;
        } else if in_idle && t.starts_with("<LayerAnimation ") {
            let lid = attr(t, "LayerId").unwrap_or("");
            cur_layer_vis = attr(t, "Visible")
                .map(|v| !v.eq_ignore_ascii_case("false"))
                .unwrap_or(true);
            cur_layer = layers.get(lid).cloned();
            cur_frames.clear();
        } else if in_idle && t.starts_with("</LayerAnimation>") {
            if cur_layer_vis {
                if let Some((lname, sheet)) = cur_layer.take() {
                    match lname.as_str() {
                        "Titles" => out.titles = std::mem::take(&mut cur_frames),
                        "Strikeout" => out.strikeouts = std::mem::take(&mut cur_frames),
                        "Cursor" => out.cursors = std::mem::take(&mut cur_frames),
                        "Locked" | "CustomPaper" | "CustomText" | "CustomTab" => {
                            // Handled explicitly in world_render
                        }
                        _ => {
                            if let Some(&first) = cur_frames.first() {
                                if first.visible {
                                    out.static_layers.push((lname, sheet, first));
                                }
                            }
                        }
                    }
                }
            }
            cur_frames.clear();
        } else if in_idle && cur_layer.is_some() && cur_layer_vis && t.starts_with("<Frame ") {
            cur_frames.push(parse_frame_tag(t));
        }
    }

    out
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_death_screen_anm2(path: &Path) -> DeathScreenSprites {
    let Ok(xml) = fs::read_to_string(path) else {
        return DeathScreenSprites::default();
    };
    parse_death_screen_anm2_str(&xml)
}

fn parse_death_screen_anm2_str(xml: &str) -> DeathScreenSprites {
    let mut out = DeathScreenSprites::default();
    let mut cur_lid: Option<&str> = None;
    for raw in xml.lines() {
        let t = raw.trim();
        if t.starts_with("<LayerAnimation ") {
            cur_lid = match attr(t, "LayerId") {
                Some("3") => Some("3"),
                Some("5") => Some("5"),
                Some("6") => Some("6"),
                _ => None,
            };
        } else if t.starts_with("</LayerAnimation>") {
            cur_lid = None;
        } else if let Some(lid) = cur_lid {
            if t.starts_with("<Frame ") {
                let crop = PxRect::new(
                    attr_f32(t, "XCrop", 0.0),
                    attr_f32(t, "YCrop", 0.0),
                    attr_f32(t, "Width", 0.0),
                    attr_f32(t, "Height", 0.0),
                );
                match lid {
                    "3" => out.bosses.push(crop),
                    "5" => out.enemies.push(crop),
                    "6" => out.items.push(crop),
                    _ => {}
                }
            }
        }
    }
    out
}
