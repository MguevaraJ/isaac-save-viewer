//! Loads Binding of Isaac metadata from local Steam & game files.
//! - Steam's UserGameStatsSchema_250900.bin (binary VDF) -> all 641 achievements
//! - Isaac's resources/scripts/enums.lua -> 721 collectibles, 45 challenges, 341 entities

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
#[cfg(not(target_arch = "wasm32"))]
use regex::Regex;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

mod entity_details_serde {
    use super::EntityMeta;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;

    pub fn serialize<S>(
        map: &HashMap<(u32, u32), EntityMeta>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let vec: Vec<((u32, u32), &EntityMeta)> = map.iter().map(|(&k, v)| (k, v)).collect();
        vec.serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<HashMap<(u32, u32), EntityMeta>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let vec: Vec<((u32, u32), EntityMeta)> = Vec::deserialize(deserializer)?;
        Ok(vec.into_iter().collect())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementMeta {
    pub name: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityMeta {
    pub name: String,
    pub is_boss: bool,
    pub portrait: Option<usize>,
    pub base_hp: f32,
    pub stage_hp: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestiaryCatalogEntry {
    pub entity_type: u32,
    pub variant: u32,
    pub name: String,
    pub is_boss: bool,
    pub base_hp: f32,
    pub stage_hp: f32,
    pub portrait: Option<usize>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallengeMeta {
    pub id: usize,
    pub name: String,
    pub required_achs: Vec<usize>,
    pub end_stage: u32,
    pub alt_path: bool,
    pub mega_satan: bool,
    pub secret_path: bool,
    pub is_hard: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectibleExtra {
    pub kind: String, // "Activo", "Pasivo", "Familiar"
    pub max_charges: Option<u32>,
    pub cache_stats: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrinketMeta {
    pub name: String,
    pub desc: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameMetadata {
    pub achievements: BTreeMap<usize, AchievementMeta>,
    pub achievement_xml_hints: HashMap<usize, String>,
    pub collectibles: BTreeMap<usize, String>,
    pub collectible_descs: BTreeMap<usize, String>,
    pub collectible_extras: HashMap<usize, CollectibleExtra>,
    pub collectible_achievements: HashMap<usize, usize>,
    pub trinkets: BTreeMap<usize, TrinketMeta>,
    /// Detailed bullet-point descriptions loaded from local External Item Descriptions mod (if installed).
    pub eid_collectibles: HashMap<usize, Vec<String>>,
    pub eid_trinkets: HashMap<usize, Vec<String>>,
    pub challenges: BTreeMap<usize, String>,
    pub challenge_details: BTreeMap<usize, ChallengeMeta>,
    pub entities: BTreeMap<u32, String>,
    #[serde(with = "entity_details_serde")]
    pub entity_details: HashMap<(u32, u32), EntityMeta>,
    pub bestiary_monsters: Vec<BestiaryCatalogEntry>,
    pub bestiary_bosses: Vec<BestiaryCatalogEntry>,
}

impl GameMetadata {
    pub fn lookup_entity(&self, entity_type: u32, variant: u32) -> Option<&EntityMeta> {
        self.entity_details
            .get(&(entity_type, variant))
            .or_else(|| self.entity_details.get(&(entity_type, 0)))
    }

    #[allow(dead_code)]
    pub fn from_json_str(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| format!("metadata.json parse error: {e}"))
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_game_metadata() -> GameMetadata {
    GameMetadata::default()
}

#[cfg(not(target_arch = "wasm32"))]
mod native_loader {
    use super::*;

#[derive(Debug, Clone)]
enum VdfVal {
    Map(HashMap<String, VdfVal>),
    Str(String),
    Other,
}

impl VdfVal {
    fn as_map(&self) -> Option<&HashMap<String, VdfVal>> {
        if let VdfVal::Map(m) = self {
            Some(m)
        } else {
            None
        }
    }
    fn as_str(&self) -> Option<&str> {
        if let VdfVal::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
}

fn read_cstr(data: &[u8], pos: &mut usize) -> Option<String> {
    let start = *pos;
    let rel_end = data.get(start..)?.iter().position(|&b| b == 0)?;
    let s = String::from_utf8_lossy(&data[start..start + rel_end]).to_string();
    *pos = start + rel_end + 1;
    Some(s)
}

fn parse_bvdf(data: &[u8], pos: &mut usize) -> HashMap<String, VdfVal> {
    let mut map = HashMap::new();
    while *pos < data.len() {
        let t = data[*pos];
        *pos += 1;
        if t == 0x08 {
            return map;
        }
        let Some(key) = read_cstr(data, pos) else { break };
        let val = match t {
            0x00 => VdfVal::Map(parse_bvdf(data, pos)),
            0x01 => {
                let Some(s) = read_cstr(data, pos) else { break };
                VdfVal::Str(s)
            }
            0x02 | 0x03 => {
                if *pos + 4 > data.len() {
                    break;
                }
                *pos += 4;
                VdfVal::Other
            }
            0x07 => {
                if *pos + 8 > data.len() {
                    break;
                }
                *pos += 8;
                VdfVal::Other
            }
            _ => break,
        };
        map.insert(key, val);
    }
    map
}

pub fn steam_root_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for p in [
            r"C:\Program Files (x86)\Steam",
            r"C:\Program Files\Steam",
            r"D:\Steam",
            r"D:\SteamLibrary",
            r"E:\Steam",
        ] {
            out.push(PathBuf::from(p));
        }
    }
    if let Some(home) = dirs::home_dir() {
        out.push(home.join(".local/share/Steam"));
        out.push(home.join(".steam/steam"));
        out.push(home.join(".steam/root"));
        out.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        out.push(home.join("snap/steam/common/.local/share/Steam"));
    }
    out
}

pub fn extra_steam_libraries(steam_root: &Path) -> Vec<PathBuf> {
    let vdf_path = steam_root.join("steamapps/libraryfolders.vdf");
    let Ok(txt) = fs::read_to_string(vdf_path) else {
        return Vec::new();
    };
    let Ok(re) = Regex::new(r#""path"\s+"([^"]+)""#) else {
        return Vec::new();
    };
    re.captures_iter(&txt)
        .filter_map(|c| c.get(1))
        .map(|m| PathBuf::from(m.as_str().replace("\\\\", "\\")))
        .filter(|p| p.is_dir())
        .collect()
}

fn find_steam_schema() -> Option<PathBuf> {
    for root in steam_root_candidates() {
        let p = root.join("appcache/stats/UserGameStatsSchema_250900.bin");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn find_enums_lua() -> Option<PathBuf> {
    let rel = "steamapps/common/The Binding of Isaac Rebirth/resources/scripts/enums.lua";
    for root in steam_root_candidates() {
        let p = root.join(rel);
        if p.is_file() {
            return Some(p);
        }
        for lib in extra_steam_libraries(&root) {
            let p2 = lib.join(rel);
            if p2.is_file() {
                return Some(p2);
            }
        }
    }
    None
}

fn humanize_enum(raw: &str, prefix: &str) -> String {
    let stripped = raw.strip_prefix(prefix).unwrap_or(raw);
    let upper_words = [
        "D1", "D4", "D6", "D7", "D8", "D10", "D12", "D20", "D100", "PHD", "SMB", "BFFS",
        "BOGO", "TM", "IV", "II", "III", "VI", "VII", "VIII", "IX", "XI", "XII", "HP",
        "DNA", "XRAY", "1UP", "R", "S", "T", "TV", "TNT", "BFF", "BBF", "OMG", "RNG",
    ];
    stripped
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let up = w.to_uppercase();
            if upper_words.contains(&up.as_str()) {
                up
            } else {
                match up.as_str() {
                    "MOMS" => "Mom's".to_string(),
                    "DADS" => "Dad's".to_string(),
                    "ISAACS" => "Isaac's".to_string(),
                    "CAINS" => "Cain's".to_string(),
                    "BOBS" => "Bob's".to_string(),
                    "SATANS" => "Satan's".to_string(),
                    "GODS" => "God's".to_string(),
                    "DR" => "Dr.".to_string(),
                    "MR" => "Mr.".to_string(),
                    "ST" => "St.".to_string(),
                    _ => {
                        let mut chars = w.chars();
                        match chars.next() {
                            Some(first) => {
                                format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase())
                            }
                            None => String::new(),
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_lua_enum(text: &str, enum_name: &str) -> BTreeMap<i32, String> {
    let mut out = BTreeMap::new();
    let needle = format!("{enum_name} = {{");
    let Some(start) = text.find(&needle) else {
        return out;
    };
    let rest = &text[start + needle.len()..];
    let Some(end) = rest.find("\n}") else {
        return out;
    };
    let body = &rest[..end];
    let Ok(re_line) = Regex::new(r"^\s*([A-Za-z0-9_]+)\s*=\s*(-?\d+)") else {
        return out;
    };
    for line in body.lines() {
        let code = line.split("--").next().unwrap_or("");
        if let Some(cap) = re_line.captures(code) {
            let name = cap[1].to_string();
            if name.starts_with("NUM_") {
                continue;
            }
            if let Ok(id) = cap[2].parse::<i32>() {
                out.insert(id, name);
            }
        }
    }
    out
}

pub fn load_game_metadata() -> GameMetadata {
    let mut achievements = BTreeMap::new();
    if let Some(schema_path) = find_steam_schema() {
        if let Ok(raw) = fs::read(schema_path) {
            let mut pos = 0;
            let vdf = parse_bvdf(&raw, &mut pos);
            if let Some(stats) = vdf
                .get("250900")
                .and_then(|v| v.as_map())
                .and_then(|m| m.get("stats"))
                .and_then(|v| v.as_map())
            {
                for sv in stats.values() {
                    if let Some(bits) = sv.as_map().and_then(|m| m.get("bits")).and_then(|v| v.as_map()) {
                        for bv in bits.values() {
                            let Some(bm) = bv.as_map() else { continue };
                            let Some(aid) = bm
                                .get("name")
                                .and_then(|v| v.as_str())
                                .and_then(|s| s.parse::<usize>().ok())
                            else {
                                continue;
                            };
                            let disp = bm.get("display").and_then(|v| v.as_map());
                            let pick_lang = |key: &str| -> String {
                                let Some(val) = disp.and_then(|d| d.get(key)) else {
                                    return String::new();
                                };
                                match val {
                                    VdfVal::Str(s) => s.clone(),
                                    VdfVal::Map(m) => m
                                        .get("spanish")
                                        .or_else(|| m.get("english"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    _ => String::new(),
                                }
                            };
                            let mut title = pick_lang("name");
                            if title.is_empty() {
                                title = format!("Logro #{aid}");
                            }
                            let desc = pick_lang("desc");
                            achievements.insert(
                                aid,
                                AchievementMeta {
                                    name: title,
                                    desc,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    let mut achievement_xml_hints: HashMap<usize, String> = HashMap::new();
    let mut collectibles = BTreeMap::new();
    let mut collectible_descs = BTreeMap::new();
    let mut collectible_achievements: HashMap<usize, usize> = HashMap::new();
    let mut challenges = BTreeMap::new();
    let mut challenge_details: BTreeMap<usize, ChallengeMeta> = BTreeMap::new();
    let mut entities = BTreeMap::new();
    let mut entity_details: HashMap<(u32, u32), EntityMeta> = HashMap::new();
    let mut bestiary_monsters: Vec<BestiaryCatalogEntry> = Vec::new();
    let mut bestiary_bosses: Vec<BestiaryCatalogEntry> = Vec::new();

    if let Some(enums_path) = find_enums_lua() {
        if let Ok(text) = fs::read_to_string(enums_path) {
            for (id, raw) in parse_lua_enum(&text, "CollectibleType") {
                if id > 0 {
                    collectibles.insert(id as usize, humanize_enum(&raw, "COLLECTIBLE_"));
                }
            }
            for (id, raw) in parse_lua_enum(&text, "Challenge") {
                if id > 0 {
                    challenges.insert(id as usize, humanize_enum(&raw, "CHALLENGE_"));
                }
            }
            for (id, raw) in parse_lua_enum(&text, "EntityType") {
                if id > 0 {
                    entities.insert(id as u32, humanize_enum(&raw, "ENTITY_"));
                }
            }
        }
    }

    // Enrich with official game_assets XMLs (`stringtable.sta`, `items.xml`, `challenges.xml`, `achievements.xml`, `entities2.xml`)
    let mut collectible_extras: HashMap<usize, CollectibleExtra> = HashMap::new();
    let mut trinkets: BTreeMap<usize, TrinketMeta> = BTreeMap::new();
    if let Some(assets_root) = crate::game_assets::find_assets_root() {
        let strings = load_stringtable_en(&assets_root.join("stringtable.sta"));
        load_items_xml_meta(
            &assets_root.join("items.xml"),
            &strings,
            &mut collectibles,
            &mut collectible_descs,
            &mut collectible_extras,
            &mut collectible_achievements,
            &mut trinkets,
        );
        load_challenges_xml_meta(
            &assets_root.join("challenges.xml"),
            &mut challenges,
            &mut challenge_details,
        );
        load_achievements_xml_hints(
            &assets_root.join("achievements.xml"),
            &mut achievement_xml_hints,
        );
        load_entities2_xml_meta(
            &assets_root.join("entities2.xml"),
            &strings,
            &mut entities,
            &mut entity_details,
            &mut bestiary_monsters,
            &mut bestiary_bosses,
        );
    }

    let (eid_collectibles, eid_trinkets) = load_local_eid_descriptions();

    GameMetadata {
        achievements,
        achievement_xml_hints,
        collectibles,
        collectible_descs,
        collectible_extras,
        collectible_achievements,
        trinkets,
        eid_collectibles,
        eid_trinkets,
        challenges,
        challenge_details,
        entities,
        entity_details,
        bestiary_monsters,
        bestiary_bosses,
    }
}

fn xml_attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let start = tag.find(&pat)? + pat.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn load_stringtable_en(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(txt) = fs::read_to_string(path) else {
        return map;
    };
    let mut cur_key: Option<String> = None;
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with("<key ") {
            cur_key = xml_attr(t, "name").map(|s| s.to_string());
        } else if cur_key.is_some() && t.starts_with("<string>") {
            if let Some(end) = t.find("</string>") {
                let val = unescape_xml(&t["<string>".len()..end]);
                if let Some(k) = cur_key.take() {
                    if !val.is_empty() {
                        map.entry(k).or_insert(val);
                    }
                }
            }
        } else if t.starts_with("</key>") {
            cur_key = None;
        }
    }
    map
}

fn resolve_str_key(raw: &str, strings: &HashMap<String, String>) -> String {
    if let Some(key) = raw.strip_prefix('#') {
        if let Some(found) = strings.get(key) {
            return found.clone();
        }
        return humanize_enum(key, "");
    }
    unescape_xml(raw)
}

fn format_cache_stats(raw: &str) -> String {
    let mut parts: Vec<&'static str> = Vec::new();
    for tok in raw.split_whitespace() {
        let label = match tok.to_lowercase().as_str() {
            "damage" => "Daño",
            "firedelay" => "Lágrimas",
            "shotspeed" => "Vel. Disparo",
            "range" => "Rango",
            "speed" => "Velocidad",
            "luck" => "Suerte",
            "flying" => "Vuelo",
            "tearflag" => "Efecto Lágrima",
            "familiars" => "Familiar",
            "size" => "Tamaño",
            _ => continue,
        };
        if !parts.contains(&label) {
            parts.push(label);
        }
    }
    parts.join(", ")
}

fn load_items_xml_meta(
    path: &Path,
    strings: &HashMap<String, String>,
    collectibles: &mut BTreeMap<usize, String>,
    descs: &mut BTreeMap<usize, String>,
    extras: &mut HashMap<usize, CollectibleExtra>,
    item_achs: &mut HashMap<usize, usize>,
    trinkets: &mut BTreeMap<usize, TrinketMeta>,
) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with("<trinket ") {
            let Some(id) = xml_attr(t, "id").and_then(|v| v.parse::<usize>().ok()) else {
                continue;
            };
            let name = xml_attr(t, "name")
                .map(|nm| resolve_str_key(nm, strings))
                .unwrap_or_default();
            let desc = xml_attr(t, "description")
                .map(|ds| resolve_str_key(ds, strings))
                .unwrap_or_default();
            if !name.is_empty() {
                trinkets.insert(id, TrinketMeta { name, desc });
            }
            continue;
        }
        let kind = if t.starts_with("<passive ") {
            "Pasivo".to_string()
        } else if t.starts_with("<active ") {
            "Activo".to_string()
        } else if t.starts_with("<familiar ") {
            "Familiar".to_string()
        } else {
            continue;
        };
        let Some(id) = xml_attr(t, "id").and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        if let Some(nm) = xml_attr(t, "name") {
            let resolved = resolve_str_key(nm, strings);
            if !resolved.is_empty() {
                collectibles.insert(id, resolved);
            }
        }
        if let Some(ds) = xml_attr(t, "description") {
            let resolved = resolve_str_key(ds, strings);
            if !resolved.is_empty() {
                descs.insert(id, resolved);
            }
        }
        let max_charges = xml_attr(t, "maxcharges").and_then(|v| v.parse::<u32>().ok());
        let cache_stats = xml_attr(t, "cache")
            .map(format_cache_stats)
            .unwrap_or_default();
        extras.insert(
            id,
            CollectibleExtra {
                kind,
                max_charges,
                cache_stats,
            },
        );
        if let Some(aid) = xml_attr(t, "achievement").and_then(|v| v.parse::<usize>().ok()) {
            item_achs.insert(id, aid);
        }
    }
}

fn load_challenges_xml_meta(
    path: &Path,
    challenges: &mut BTreeMap<usize, String>,
    details: &mut BTreeMap<usize, ChallengeMeta>,
) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    for raw in txt.lines() {
        let t = raw.trim();
        if !t.starts_with("<challenge ") {
            continue;
        }
        let Some(id) = xml_attr(t, "id").and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        let raw_name = xml_attr(t, "name").unwrap_or("");
        let name = if raw_name.is_empty() {
            challenges
                .get(&id)
                .cloned()
                .unwrap_or_else(|| format!("Challenge #{id}"))
        } else {
            unescape_xml(raw_name)
        };
        if !name.is_empty() {
            challenges.entry(id).or_insert_with(|| name.clone());
        }
        let required_achs = xml_attr(t, "achievements")
            .map(|s| {
                s.split(|c: char| c == ',' || c.is_whitespace())
                    .filter_map(|tok| tok.trim().parse::<usize>().ok())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let end_stage = xml_attr(t, "endstage")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(6);
        let alt_path = xml_attr(t, "altpath") == Some("true");
        let mega_satan = xml_attr(t, "megasatan") == Some("true");
        let secret_path = xml_attr(t, "secretpath") == Some("true");
        let is_hard = xml_attr(t, "difficulty") == Some("1");

        details.insert(
            id,
            ChallengeMeta {
                id,
                name,
                required_achs,
                end_stage,
                alt_path,
                mega_satan,
                secret_path,
                is_hard,
            },
        );
    }
}

fn load_achievements_xml_hints(path: &Path, hints: &mut HashMap<usize, String>) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    let mut last_comment: Option<String> = None;
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with("<!--") && t.ends_with("-->") {
            let inner = t
                .trim_start_matches("<!--")
                .trim_end_matches("-->")
                .trim();
            if !inner.is_empty()
                && !inner.starts_with("Afterbirth")
                && !inner.starts_with("Repentance")
            {
                last_comment = Some(inner.to_string());
            } else {
                last_comment = None;
            }
        } else if t.starts_with("<achievement ") {
            if let Some(id) = xml_attr(t, "id").and_then(|v| v.parse::<usize>().ok()) {
                if let Some(c) = last_comment.take() {
                    hints.insert(id, c);
                }
            } else {
                last_comment = None;
            }
        }
    }
}

fn load_entities2_xml_meta(
    path: &Path,
    strings: &HashMap<String, String>,
    entities: &mut BTreeMap<u32, String>,
    details: &mut HashMap<(u32, u32), EntityMeta>,
    bestiary_monsters: &mut Vec<BestiaryCatalogEntry>,
    bestiary_bosses: &mut Vec<BestiaryCatalogEntry>,
) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    let mut cur_entity: Option<BestiaryCatalogEntry> = None;
    let mut cur_has_bestiary = false;
    let mut seen_bestiary = std::collections::HashSet::new();

    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with("<entity ") {
            let Some(id) = xml_attr(t, "id").and_then(|v| v.parse::<u32>().ok()) else {
                cur_entity = None;
                cur_has_bestiary = false;
                continue;
            };
            let variant = xml_attr(t, "variant")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let is_boss = xml_attr(t, "boss") == Some("1");
            let portrait = xml_attr(t, "portrait").and_then(|v| v.parse::<usize>().ok());
            let base_hp = xml_attr(t, "baseHP")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            let stage_hp = xml_attr(t, "stageHP")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            let name = xml_attr(t, "name")
                .map(|n| resolve_str_key(n, strings))
                .unwrap_or_else(|| format!("Entity #{id}"));

            if variant == 0 && !name.is_empty() {
                entities.insert(id, name.clone());
            }
            let entry = details.entry((id, variant));
            match entry {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(EntityMeta {
                        name: name.clone(),
                        is_boss,
                        portrait,
                        base_hp,
                        stage_hp,
                    });
                }
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    if o.get().portrait.is_none() && portrait.is_some() {
                        o.insert(EntityMeta {
                            name: name.clone(),
                            is_boss,
                            portrait,
                            base_hp,
                            stage_hp,
                        });
                    }
                }
            }

            cur_entity = Some(BestiaryCatalogEntry {
                entity_type: id,
                variant,
                name,
                is_boss,
                base_hp,
                stage_hp,
                portrait,
            });
            cur_has_bestiary = false;
            if t.ends_with("/>") {
                cur_entity = None;
            }
        } else if cur_entity.is_some() && t.starts_with("<bestiary") {
            cur_has_bestiary = true;
        } else if t.starts_with("</entity>") {
            if cur_has_bestiary {
                if let Some(ent) = cur_entity.take() {
                    if seen_bestiary.insert((ent.entity_type, ent.variant)) {
                        if ent.is_boss {
                            bestiary_bosses.push(ent);
                        } else {
                            bestiary_monsters.push(ent);
                        }
                    }
                }
            }
            cur_entity = None;
            cur_has_bestiary = false;
        }
    }
}

// =============================================================================
// LOCAL EXTERNAL ITEM DESCRIPTIONS (EID) LUA LOADER (Read-only from user Steam mods)
// =============================================================================
fn find_eid_descriptions_dir() -> Option<PathBuf> {
    let rel = "steamapps/common/The Binding of Isaac Rebirth/mods";
    let mut dirs_to_check = Vec::new();
    for root in steam_root_candidates() {
        dirs_to_check.push(root.join(rel));
        for lib in extra_steam_libraries(&root) {
            dirs_to_check.push(lib.join(rel));
        }
    }
    for mods_dir in dirs_to_check {
        let Ok(rd) = fs::read_dir(&mods_dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if name.contains("external item descriptions") {
                let d = p.join("descriptions");
                if d.is_dir() {
                    return Some(d);
                }
            }
        }
    }
    None
}

fn clean_eid_markup(raw: &str) -> Vec<String> {
    // Strip `{{Tag}}` markup blocks cleanly
    let mut stripped = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'{') {
            chars.next();
            while let Some(c2) = chars.next() {
                if c2 == '}' && chars.peek() == Some(&'}') {
                    chars.next();
                    break;
                }
            }
            stripped.push(' ');
        } else {
            stripped.push(ch);
        }
    }

    let mut bullets = Vec::new();
    for part in stripped.split('#') {
        let mut line = part
            .replace("\\\"", "'")
            .replace("\\n", " ")
            .replace('↑', "+ ")
            .replace('↓', "- ")
            .replace('•', "")
            .trim()
            .to_string();
        // Collapse repeated spaces
        while line.contains("  ") {
            line = line.replace("  ", " ");
        }
        // Clean redundant `+ +` or `- -`
        line = line.replace("+ +", "+").replace("- -", "-");
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            bullets.push(trimmed.to_string());
        }
    }
    bullets
}

fn extract_lua_triple_strings(line: &str) -> Option<(usize, String)> {
    // Matches `{"71", "Honguito", "..."}` or `[71] = {"71", "Honguito", "..."}`
    let brace = line.find('{')?;
    let bytes = line.as_bytes();
    let mut i = brace + 1;
    let mut strings: Vec<String> = Vec::with_capacity(3);
    while i < bytes.len() && strings.len() < 3 {
        if bytes[i] == b'"' {
            i += 1;
            let mut buf = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    buf.push(bytes[i + 1] as char);
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    // Decode UTF-8 char safely
                    let rest = &line[i..];
                    let ch = rest.chars().next()?;
                    buf.push(ch);
                    i += ch.len_utf8();
                }
            }
            strings.push(buf);
        } else if bytes[i] == b'}' {
            break;
        } else {
            i += 1;
        }
    }
    if strings.len() < 3 {
        return None;
    }
    let id = strings[0].trim().parse::<usize>().ok()?;
    Some((id, strings[2].clone()))
}

fn parse_eid_lua_file(
    path: &Path,
    collectibles: &mut HashMap<usize, Vec<String>>,
    trinkets: &mut HashMap<usize, Vec<String>>,
    only_if_missing: bool,
) {
    let Ok(txt) = fs::read_to_string(path) else {
        return;
    };
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Sec {
        None,
        Collectibles,
        Trinkets,
    }
    let mut sec = Sec::None;

    for raw in txt.lines() {
        let t = raw.trim();
        let low = t.to_lowercase();
        if low.starts_with("eid.descriptions[languagecode].collectibles")
            || low.starts_with("local repcollectibles")
            || low.starts_with("local collectibles =")
            || low.starts_with("local collectibles=")
        {
            sec = Sec::Collectibles;
            continue;
        }
        if low.starts_with("eid.descriptions[languagecode].trinkets")
            || low.starts_with("local reptrinkets")
            || low.starts_with("local trinkets =")
            || low.starts_with("local trinkets=")
        {
            sec = Sec::Trinkets;
            continue;
        }
        if sec != Sec::None && (t == "}" || t.starts_with("local ") || t.starts_with("EID.")) {
            sec = Sec::None;
            continue;
        }
        if sec == Sec::None || !t.contains('{') || !t.contains('"') {
            continue;
        }
        if let Some((id, raw_desc)) = extract_lua_triple_strings(t) {
            let bullets = clean_eid_markup(&raw_desc);
            if bullets.is_empty() {
                continue;
            }
            let target = match sec {
                Sec::Collectibles => &mut *collectibles,
                Sec::Trinkets => &mut *trinkets,
                Sec::None => continue,
            };
            if only_if_missing {
                target.entry(id).or_insert(bullets);
            } else {
                target.insert(id, bullets);
            }
        }
    }
}

fn load_local_eid_descriptions() -> (HashMap<usize, Vec<String>>, HashMap<usize, Vec<String>>) {
    let mut collectibles = HashMap::new();
    let mut trinkets = HashMap::new();
    let Some(dir) = find_eid_descriptions_dir() else {
        return (collectibles, trinkets);
    };
    // Load Spanish base -> Repentance -> Repentance+ overrides
    for sub in ["ab+/spa.lua", "rep/spa.lua", "rep+/spa.lua"] {
        parse_eid_lua_file(&dir.join(sub), &mut collectibles, &mut trinkets, false);
    }
    // Fill any missing IDs from English EID files so 100% of Repentance+ items are covered!
    for sub in ["ab+/en_us.lua", "rep/en_us.lua", "rep+/en_us.lua"] {
        parse_eid_lua_file(&dir.join(sub), &mut collectibles, &mut trinkets, true);
    }
    (collectibles, trinkets)
}
} // mod native_loader

#[cfg(not(target_arch = "wasm32"))]
pub use native_loader::{extra_steam_libraries, load_game_metadata, steam_root_candidates};
