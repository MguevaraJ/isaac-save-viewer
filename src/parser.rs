//! Binary parser for The Binding of Isaac save files.
//! Supports Rebirth (04R-07R), Afterbirth (08R), Afterbirth+ (09R),
//! Repentance (09R), and Repentance+ (10R).

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet, HashMap};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edition {
    Rebirth,
    Afterbirth,
    AfterbirthPlus,
    Repentance,
    RepentancePlus,
    Unknown,
}

impl Edition {
    pub fn label(self) -> &'static str {
        match self {
            Edition::Rebirth => "Rebirth",
            Edition::Afterbirth => "Afterbirth",
            Edition::AfterbirthPlus => "Afterbirth+",
            Edition::Repentance => "Repentance",
            Edition::RepentancePlus => "Repentance+",
            Edition::Unknown => "Desconocido",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Edition::Rebirth => "REB",
            Edition::Afterbirth => "AB",
            Edition::AfterbirthPlus => "AB+",
            Edition::Repentance => "REP",
            Edition::RepentancePlus => "REP+",
            Edition::Unknown => "SAVE",
        }
    }

    #[allow(dead_code)]
    pub fn milestone_name(self) -> &'static str {
        match self {
            Edition::Rebirth => "Real Platinum God",
            Edition::Afterbirth => "1001%",
            Edition::AfterbirthPlus => "1,000,000%",
            Edition::Repentance | Edition::RepentancePlus | Edition::Unknown => "Dead God",
        }
    }

    pub fn is_rep_or_plus(self) -> bool {
        matches!(self, Edition::Repentance | Edition::RepentancePlus)
    }

    pub fn mark_count(self) -> usize {
        match self {
            Edition::Rebirth => 6,
            Edition::Afterbirth => 9,
            Edition::AfterbirthPlus => 10,
            Edition::Repentance | Edition::RepentancePlus | Edition::Unknown => 12,
        }
    }

    pub fn has_bestiary(self) -> bool {
        !matches!(self, Edition::Rebirth | Edition::Afterbirth)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CharacterDef {
    pub id: usize,
    pub name: &'static str,
    pub tainted: bool,
}

pub const CHARACTERS: &[CharacterDef] = &[
    CharacterDef { id: 0, name: "Isaac", tainted: false },
    CharacterDef { id: 1, name: "Magdalene", tainted: false },
    CharacterDef { id: 2, name: "Cain", tainted: false },
    CharacterDef { id: 3, name: "Judas", tainted: false },
    CharacterDef { id: 4, name: "???", tainted: false },
    CharacterDef { id: 5, name: "Eve", tainted: false },
    CharacterDef { id: 6, name: "Samson", tainted: false },
    CharacterDef { id: 7, name: "Azazel", tainted: false },
    CharacterDef { id: 8, name: "Lazarus", tainted: false },
    CharacterDef { id: 9, name: "Eden", tainted: false },
    CharacterDef { id: 10, name: "The Lost", tainted: false },
    CharacterDef { id: 11, name: "Lilith", tainted: false },
    CharacterDef { id: 12, name: "Keeper", tainted: false },
    CharacterDef { id: 13, name: "Apollyon", tainted: false },
    CharacterDef { id: 14, name: "The Forgotten", tainted: false },
    CharacterDef { id: 15, name: "Bethany", tainted: false },
    CharacterDef { id: 16, name: "Jacob & Esau", tainted: false },
    CharacterDef { id: 17, name: "Tainted Isaac", tainted: true },
    CharacterDef { id: 18, name: "Tainted Magdalene", tainted: true },
    CharacterDef { id: 19, name: "Tainted Cain", tainted: true },
    CharacterDef { id: 20, name: "Tainted Judas", tainted: true },
    CharacterDef { id: 21, name: "Tainted ???", tainted: true },
    CharacterDef { id: 22, name: "Tainted Eve", tainted: true },
    CharacterDef { id: 23, name: "Tainted Samson", tainted: true },
    CharacterDef { id: 24, name: "Tainted Azazel", tainted: true },
    CharacterDef { id: 25, name: "Tainted Lazarus", tainted: true },
    CharacterDef { id: 26, name: "Tainted Eden", tainted: true },
    CharacterDef { id: 27, name: "Tainted Lost", tainted: true },
    CharacterDef { id: 28, name: "Tainted Lilith", tainted: true },
    CharacterDef { id: 29, name: "Tainted Keeper", tainted: true },
    CharacterDef { id: 30, name: "Tainted Apollyon", tainted: true },
    CharacterDef { id: 31, name: "Tainted Forgotten", tainted: true },
    CharacterDef { id: 32, name: "Tainted Bethany", tainted: true },
    CharacterDef { id: 33, name: "Tainted Jacob", tainted: true },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkKind {
    MomsHeart,
    Isaac,
    Satan,
    BossRush,
    BlueBaby,
    Lamb,
    MegaSatan,
    Greed,
    Hush,
    Delirium,
    Mother,
    Beast,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct MarkDef {
    pub id: usize,
    pub kind: MarkKind,
    pub name: &'static str,
    pub short: &'static str,
}

pub const COMPLETION_MARKS: &[MarkDef] = &[
    MarkDef { id: 0, kind: MarkKind::MomsHeart, name: "Mom's Heart", short: "Heart" },
    MarkDef { id: 1, kind: MarkKind::Isaac, name: "Isaac", short: "Isaac" },
    MarkDef { id: 2, kind: MarkKind::Satan, name: "Satan", short: "Satan" },
    MarkDef { id: 3, kind: MarkKind::BossRush, name: "Boss Rush", short: "Rush" },
    MarkDef { id: 4, kind: MarkKind::BlueBaby, name: "???", short: "???" },
    MarkDef { id: 5, kind: MarkKind::Lamb, name: "The Lamb", short: "Lamb" },
    MarkDef { id: 6, kind: MarkKind::MegaSatan, name: "Mega Satan", short: "Mega" },
    MarkDef { id: 7, kind: MarkKind::Greed, name: "Greed / Greedier", short: "Greed" },
    MarkDef { id: 8, kind: MarkKind::Hush, name: "Hush", short: "Hush" },
    MarkDef { id: 9, kind: MarkKind::Delirium, name: "Delirium", short: "Delirium" },
    MarkDef { id: 10, kind: MarkKind::Mother, name: "Mother", short: "Mother" },
    MarkDef { id: 11, kind: MarkKind::Beast, name: "The Beast", short: "Beast" },
];

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct GlobalStats {
    pub mom_kills: i32,
    pub rocks_destroyed: i32,
    pub tinted_rocks_destroyed: i32,
    pub super_special_rocks_destroyed: i32,
    pub poop_destroyed: i32,
    pub pills_eaten: i32,
    pub arcades_entered: i32,
    pub deaths: i32,
    pub shopkeepers_killed: i32,
    pub shell_games_played: i32,
    pub angel_deals_taken: i32,
    pub devil_deals_taken: i32,
    pub donation_machine: i32,
    pub eden_tokens: i32,
    pub win_streak: i32,
    pub best_streak: i32,
    pub boss_rushes_cleared: i32,
    pub negative_streak: i32,
    pub greed_donation_machine: i32,
    pub hush_kills: i32,
    pub rainbow_poops_destroyed: i32,
    pub battery_bums_killed: i32,
}

#[derive(Debug, Clone)]
pub struct CharacterMarks {
    pub id: usize,
    pub name: &'static str,
    pub tainted: bool,
    /// Ordered matching COMPLETION_MARKS[0..possible]: 0 = none, 1 = normal, 2 = hard
    pub marks: Vec<(MarkDef, u8)>,
    pub normal_done: usize,
    pub hard_done: usize,
    pub possible: usize,
    pub all_hard: bool,
}

#[derive(Debug, Clone)]
pub struct BestiaryEntry {
    pub entity_type: u32,
    pub variant: u32,
    pub encountered: u32,
    pub kills: u32,
    pub hits: u32,
    pub deaths: u32,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SaveData {
    pub path: String,
    pub filename: String,
    pub header: String,
    pub edition: Edition,
    pub size: usize,
    pub sha1: String,
    pub mtime: i64,
    pub total_achievements: usize,
    pub unlocked_achievements: BTreeSet<usize>,
    pub total_collectible_slots: usize,
    pub collected_items: BTreeSet<usize>,
    pub total_challenges: usize,
    pub completed_challenges: BTreeSet<usize>,
    pub characters: Vec<CharacterMarks>,
    pub total_marks_possible: usize,
    pub total_marks_normal: usize,
    pub total_marks_hard: usize,
    pub stats: GlobalStats,
    pub bestiary: Vec<BestiaryEntry>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveEventKind {
    Achievement,
    Item,
    Challenge,
    Mark,
    Stat,
    Sync,
    Error,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct LiveEvent {
    pub kind: LiveEventKind,
    pub text: String,
    pub clock: String,
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let slice = data.get(off..off + 4)?;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn read_i32_le(data: &[u8], off: usize) -> Option<i32> {
    let slice = data.get(off..off + 4)?;
    Some(i32::from_le_bytes(slice.try_into().ok()?))
}

fn detect_edition(header: &str, ach_count: usize, counter_count: usize) -> Edition {
    match header.trim() {
        "ISAACNGSAVE10R" => Edition::RepentancePlus,
        "ISAACNGSAVE09R" => {
            if ach_count >= 600 || counter_count >= 450 {
                Edition::Repentance
            } else {
                Edition::AfterbirthPlus
            }
        }
        "ISAACNGSAVE08R" => Edition::Afterbirth,
        "ISAACNGSAVE06R" | "ISAACNGSAVE05R" | "ISAACNGSAVE04R" | "ISAACNGSAVE07R" => {
            Edition::Rebirth
        }
        _ => Edition::Unknown,
    }
}

fn mark_counter_index(char_id: usize, mark_id: usize, edition: Edition) -> Option<usize> {
    match edition {
        Edition::Rebirth => {
            if char_id <= 10 && mark_id <= 5 {
                Some(27 + char_id + 11 * mark_id)
            } else {
                None
            }
        }
        Edition::Afterbirth => {
            if char_id <= 12 {
                if mark_id <= 5 {
                    Some(27 + char_id + 13 * mark_id)
                } else if (6..=8).contains(&mark_id) {
                    Some(110 + char_id + 13 * (mark_id - 6))
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => {
            if char_id <= 13 {
                if mark_id <= 5 {
                    Some(27 + char_id + 14 * mark_id)
                } else if (6..=8).contains(&mark_id) {
                    Some(116 + char_id + 14 * (mark_id - 6))
                } else if mark_id == 9 {
                    Some(173 + char_id)
                } else if mark_id == 10 {
                    Some(423 + char_id)
                } else if mark_id == 11 {
                    Some(457 + char_id)
                } else {
                    None
                }
            } else if char_id == 14 {
                if mark_id <= 5 {
                    Some(203 + mark_id)
                } else if (6..=9).contains(&mark_id) {
                    Some(210 + (mark_id - 6))
                } else if mark_id == 10 {
                    Some(437)
                } else if mark_id == 11 {
                    Some(471)
                } else {
                    None
                }
            } else if (15..=33).contains(&char_id) {
                let k = char_id - 15;
                if mark_id <= 8 {
                    Some(214 + k + 19 * mark_id)
                } else if mark_id == 9 {
                    Some(404 + k)
                } else if mark_id == 10 {
                    Some(438 + k)
                } else if mark_id == 11 {
                    Some(472 + k)
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}

fn counter_at(counters: &[i32], idx: Option<usize>) -> i32 {
    idx.and_then(|i| counters.get(i).copied()).unwrap_or(0)
}

pub fn parse_save_bytes(data: &[u8], path: &str, mtime: i64) -> Result<SaveData, String> {
    if data.len() < 32 || &data[..11] != b"ISAACNGSAVE" {
        return Err("No es un archivo de guardado válido de The Binding of Isaac.".into());
    }

    let header = String::from_utf8_lossy(&data[..16]).trim().to_string();
    let mut hasher = Sha1::new();
    hasher.update(data);
    let sha1 = format!("{:x}", hasher.finalize());

    let mut ach_bytes: Vec<u8> = Vec::new();
    let mut counters: Vec<i32> = Vec::new();
    let mut collectibles_bytes: Vec<u8> = Vec::new();
    let mut challenges_bytes: Vec<u8> = Vec::new();
    let mut bestiary_raw: HashMap<u32, HashMap<(u32, u32), u32>> = HashMap::new();

    let mut pos: usize = 20;
    while pos + 12 <= data.len().saturating_sub(4) {
        let Some(ctype) = read_u32_le(data, pos) else { break };
        let Some(_clen) = read_u32_le(data, pos + 4) else { break };
        let Some(ccount_u32) = read_u32_le(data, pos + 8) else { break };
        let ccount = ccount_u32 as usize;

        if !(1..=16).contains(&ctype) {
            break;
        }

        match ctype {
            1 => {
                let end = pos + 12 + ccount;
                if end > data.len() {
                    break;
                }
                ach_bytes = data[pos + 12..end].to_vec();
                pos = end;
            }
            2 | 3 | 8 | 9 => {
                let byte_len = ccount.saturating_mul(4);
                let end = pos + 12 + byte_len;
                if end > data.len() {
                    break;
                }
                if ctype == 2 {
                    counters.reserve(ccount);
                    for i in 0..ccount {
                        if let Some(v) = read_i32_le(data, pos + 12 + i * 4) {
                            counters.push(v);
                        }
                    }
                }
                pos = end;
            }
            4 | 5 | 6 | 7 | 10 | 12 => {
                let end = pos + 12 + ccount;
                if end > data.len() {
                    break;
                }
                if ctype == 4 {
                    collectibles_bytes = data[pos + 12..end].to_vec();
                } else if ctype == 7 {
                    challenges_bytes = data[pos + 12..end].to_vec();
                }
                pos = end;
            }
            11 => {
                let mut subpos = pos + 12;
                let sub_count = ccount.min(4);
                for _ in 0..sub_count {
                    if subpos + 8 > data.len() {
                        break;
                    }
                    let Some(st) = read_u32_le(data, subpos) else { break };
                    let Some(sl) = read_u32_le(data, subpos + 4) else { break };
                    let payload_bytes = (sl as usize).saturating_mul(2);
                    if subpos + 8 + payload_bytes > data.len() {
                        break;
                    }
                    let mut entries = HashMap::new();
                    let entry_count = payload_bytes / 8;
                    let mut off = subpos + 8;
                    for _ in 0..entry_count {
                        if let (Some(raw_id), Some(val)) =
                            (read_u32_le(data, off), read_u32_le(data, off + 4))
                        {
                            let entity_type = (raw_id >> 20) & 0xFFF;
                            let variant = (raw_id >> 8) & 0xFFF;
                            entries.insert((entity_type, variant), val);
                        }
                        off += 8;
                    }
                    bestiary_raw.insert(st, entries);
                    subpos += 8 + payload_bytes;
                }
                pos = subpos;
            }
            _ => break,
        }
    }

    let edition = detect_edition(&header, ach_bytes.len(), counters.len());

    let total_achievements = ach_bytes.len().saturating_sub(1);
    let mut unlocked_achievements = BTreeSet::new();
    for (i, &b) in ach_bytes.iter().enumerate().skip(1) {
        if b != 0 {
            unlocked_achievements.insert(i);
        }
    }

    let total_collectible_slots = collectibles_bytes.len().saturating_sub(1);
    let mut collected_items = BTreeSet::new();
    for (i, &b) in collectibles_bytes.iter().enumerate().skip(1) {
        if b != 0 {
            collected_items.insert(i);
        }
    }

    let total_challenges = challenges_bytes.len().saturating_sub(1);
    let mut completed_challenges = BTreeSet::new();
    for (i, &b) in challenges_bytes.iter().enumerate().skip(1) {
        if b != 0 {
            completed_challenges.insert(i);
        }
    }

    // Edition-aware GlobalStats
    let (idx_br, idx_neg, idx_greed, idx_hush, idx_rainbow, idx_batt) = match edition {
        Edition::Rebirth => (Some(93), None, None, None, None, None),
        Edition::Afterbirth => (Some(105), Some(107), Some(109), Some(149), None, None),
        _ => (Some(111), Some(113), Some(115), Some(158), Some(194), Some(494)),
    };

    let stats = GlobalStats {
        mom_kills: counter_at(&counters, Some(1)),
        rocks_destroyed: counter_at(&counters, Some(2)),
        tinted_rocks_destroyed: counter_at(&counters, Some(3)),
        super_special_rocks_destroyed: counter_at(&counters, Some(4)),
        poop_destroyed: counter_at(&counters, Some(5)),
        pills_eaten: counter_at(&counters, Some(6)),
        arcades_entered: counter_at(&counters, Some(9)),
        deaths: counter_at(&counters, Some(10)),
        shopkeepers_killed: counter_at(&counters, Some(12)),
        shell_games_played: counter_at(&counters, Some(14)),
        angel_deals_taken: counter_at(&counters, Some(15)),
        devil_deals_taken: counter_at(&counters, Some(16)),
        donation_machine: counter_at(&counters, Some(20)),
        eden_tokens: counter_at(&counters, Some(21)),
        win_streak: counter_at(&counters, Some(22)),
        best_streak: counter_at(&counters, Some(23)),
        boss_rushes_cleared: counter_at(&counters, idx_br),
        negative_streak: counter_at(&counters, idx_neg),
        greed_donation_machine: counter_at(&counters, idx_greed),
        hush_kills: counter_at(&counters, idx_hush),
        rainbow_poops_destroyed: counter_at(&counters, idx_rainbow),
        battery_bums_killed: counter_at(&counters, idx_batt),
    };

    // Completion Marks
    let char_limit = match edition {
        Edition::Rebirth => 11,
        Edition::Afterbirth => 13,
        Edition::Repentance | Edition::RepentancePlus => 34,
        _ => {
            if counters.len() >= 214 {
                15
            } else {
                14
            }
        }
    };
    let mark_limit = edition.mark_count();

    let mut characters = Vec::with_capacity(char_limit);
    let mut total_marks_possible = 0;
    let mut total_marks_normal = 0;
    let mut total_marks_hard = 0;

    for ch in &CHARACTERS[..char_limit] {
        let mut marks = Vec::with_capacity(mark_limit);
        let mut normal_done = 0;
        let mut hard_done = 0;
        for &mk in &COMPLETION_MARKS[..mark_limit] {
            let val = counter_at(&counters, mark_counter_index(ch.id, mk.id, edition));
            let lvl: u8 = if val >= 2 {
                2
            } else if val == 1 {
                1
            } else {
                0
            };
            if lvl >= 1 {
                normal_done += 1;
            }
            if lvl >= 2 {
                hard_done += 1;
            }
            marks.push((mk, lvl));
        }
        total_marks_possible += mark_limit;
        total_marks_normal += normal_done;
        total_marks_hard += hard_done;

        characters.push(CharacterMarks {
            id: ch.id,
            name: ch.name,
            tainted: ch.tainted,
            marks,
            normal_done,
            hard_done,
            possible: mark_limit,
            all_hard: mark_limit > 0 && hard_done == mark_limit,
        });
    }

    // Bestiary combined entries (1=encountered, 2=kills, 3=hits, 4=deaths)
    let mut all_entities: BTreeSet<(u32, u32)> = BTreeSet::new();
    for map in bestiary_raw.values() {
        for &k in map.keys() {
            all_entities.insert(k);
        }
    }
    let enc_map = bestiary_raw.get(&1);
    let kill_map = bestiary_raw.get(&2);
    let hit_map = bestiary_raw.get(&3);
    let death_map = bestiary_raw.get(&4);

    let mut bestiary = Vec::with_capacity(all_entities.len());
    for (etype, var) in all_entities {
        bestiary.push(BestiaryEntry {
            entity_type: etype,
            variant: var,
            encountered: enc_map.and_then(|m| m.get(&(etype, var))).copied().unwrap_or(0),
            kills: kill_map.and_then(|m| m.get(&(etype, var))).copied().unwrap_or(0),
            hits: hit_map.and_then(|m| m.get(&(etype, var))).copied().unwrap_or(0),
            deaths: death_map.and_then(|m| m.get(&(etype, var))).copied().unwrap_or(0),
        });
    }

    let filename = Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    Ok(SaveData {
        path: path.to_string(),
        filename,
        header,
        edition,
        size: data.len(),
        sha1,
        mtime,
        total_achievements,
        unlocked_achievements,
        total_collectible_slots,
        collected_items,
        total_challenges,
        completed_challenges,
        characters,
        total_marks_possible,
        total_marks_normal,
        total_marks_hard,
        stats,
        bestiary,
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn parse_save_file(path: &Path) -> Result<SaveData, String> {
    let data = fs::read(path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    let mtime = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    parse_save_bytes(&data, &path.to_string_lossy(), mtime)
}

#[allow(dead_code)]
pub fn diff_saves(
    old: &SaveData,
    new: &SaveData,
    ach_names: &BTreeMap<usize, String>,
    item_names: &BTreeMap<usize, String>,
    challenge_names: &BTreeMap<usize, String>,
    clock: &str,
) -> Vec<LiveEvent> {
    if old.path != new.path || old.sha1 == new.sha1 {
        return Vec::new();
    }
    let mut events = Vec::new();

    for &aid in new.unlocked_achievements.difference(&old.unlocked_achievements) {
        let name = ach_names
            .get(&aid)
            .cloned()
            .unwrap_or_else(|| format!("Logro #{aid}"));
        events.push(LiveEvent {
            kind: LiveEventKind::Achievement,
            text: format!("Nuevo logro: {name} (#{aid})"),
            clock: clock.to_string(),
        });
    }

    for &iid in new.collected_items.difference(&old.collected_items) {
        let name = item_names
            .get(&iid)
            .cloned()
            .unwrap_or_else(|| format!("Objeto #{iid}"));
        events.push(LiveEvent {
            kind: LiveEventKind::Item,
            text: format!("Nuevo objeto: {name} (#{iid})"),
            clock: clock.to_string(),
        });
    }

    for &cid in new.completed_challenges.difference(&old.completed_challenges) {
        let name = challenge_names
            .get(&cid)
            .cloned()
            .unwrap_or_else(|| format!("Desafío #{cid}"));
        events.push(LiveEvent {
            kind: LiveEventKind::Challenge,
            text: format!("Desafío completado: {name}"),
            clock: clock.to_string(),
        });
    }

    let old_chars: HashMap<usize, &CharacterMarks> =
        old.characters.iter().map(|c| (c.id, c)).collect();
    for ch in &new.characters {
        if let Some(prev) = old_chars.get(&ch.id) {
            for (mk, lvl) in &ch.marks {
                let prev_lvl = prev
                    .marks
                    .iter()
                    .find(|(pm, _)| pm.id == mk.id)
                    .map(|(_, l)| *l)
                    .unwrap_or(0);
                if *lvl > prev_lvl {
                    let diff_txt = if *lvl >= 2 { "Hard" } else { "Normal" };
                    events.push(LiveEvent {
                        kind: LiveEventKind::Mark,
                        text: format!("Nueva marca: {} — {} ({diff_txt})", ch.name, mk.name),
                        clock: clock.to_string(),
                    });
                }
            }
        }
    }

    let watched: [(&str, i32, i32); 6] = [
        ("Mom's Heart Kills", old.stats.mom_kills, new.stats.mom_kills),
        ("Muertes", old.stats.deaths, new.stats.deaths),
        ("Máquina de Donación", old.stats.donation_machine, new.stats.donation_machine),
        ("Donación Greed", old.stats.greed_donation_machine, new.stats.greed_donation_machine),
        ("Eden Tokens", old.stats.eden_tokens, new.stats.eden_tokens),
        ("Racha actual", old.stats.win_streak, new.stats.win_streak),
    ];
    for (label, ov, nv) in watched {
        if nv != ov {
            let delta = nv - ov;
            let sign = if delta > 0 { "+" } else { "" };
            events.push(LiveEvent {
                kind: LiveEventKind::Stat,
                text: format!("{label}: {ov} -> {nv} ({sign}{delta})"),
                clock: clock.to_string(),
            });
        }
    }

    if events.is_empty() {
        events.push(LiveEvent {
            kind: LiveEventKind::Sync,
            text: "Archivo de guardado actualizado en vivo".into(),
            clock: clock.to_string(),
        });
    }
    events
}

#[cfg(not(target_arch = "wasm32"))]
pub fn export_rep09r_bytes(src_path: &Path) -> Result<Vec<u8>, String> {
    let data = fs::read(src_path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    export_rep09r_from_bytes(&data)
}

pub fn export_rep09r_from_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 32 {
        return Err("Archivo demasiado pequeño.".into());
    }
    if &data[..16] == b"ISAACNGSAVE09R  " {
        return Ok(data.to_vec());
    }
    if &data[..16] != b"ISAACNGSAVE10R  " {
        return Err("Solo se pueden convertir archivos Repentance+ (ISAACNGSAVE10R).".into());
    }

    let c1_type = read_u32_le(&data, 20).ok_or("Cabecera inválida")?;
    let c1_cnt = read_u32_le(&data, 28).ok_or("Cabecera inválida")? as usize;
    if c1_type != 1 || c1_cnt < 638 || 32 + c1_cnt > data.len() {
        return Err("Estructura inesperada en el bloque de logros.".into());
    }

    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(b"ISAACNGSAVE09R  ");
    out.extend_from_slice(&data[16..20]);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&638u32.to_le_bytes());
    out.extend_from_slice(&638u32.to_le_bytes());
    out.extend_from_slice(&data[32..32 + 638]);

    let c2_start = 20 + 12 + c1_cnt;
    let mut pos = c2_start;
    while pos + 12 <= data.len().saturating_sub(4) {
        let Some(ctype) = read_u32_le(&data, pos) else { break };
        let Some(ccount_u32) = read_u32_le(&data, pos + 8) else { break };
        let ccount = ccount_u32 as usize;
        if ctype == 12 {
            break;
        }
        match ctype {
            2 | 3 | 8 | 9 => pos += 12 + ccount * 4,
            4 | 5 | 6 | 7 | 10 => pos += 12 + ccount,
            11 => {
                let mut subpos = pos + 12;
                for _ in 0..ccount.min(4) {
                    let Some(sl) = read_u32_le(&data, subpos + 4) else { break };
                    subpos += 8 + (sl as usize) * 2;
                }
                pos = subpos;
                break;
            }
            _ => break,
        }
    }

    if pos > data.len() {
        return Err("Bloques corruptos al exportar 09R.".into());
    }
    out.extend_from_slice(&data[c2_start..pos]);
    out.extend_from_slice(&data[data.len() - 4..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_save(
        header: &[u8; 16],
        ach_cnt: usize,
        counters: &[i32],
        item_cnt: usize,
        ch_cnt: usize,
    ) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(header);
        buf.extend_from_slice(&0u32.to_le_bytes());

        // Chunk 1: achievements
        let mut achs = vec![0u8; ach_cnt];
        achs[1] = 1;
        achs[ach_cnt - 1] = 1;
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&(ach_cnt as u32).to_le_bytes());
        buf.extend_from_slice(&(ach_cnt as u32).to_le_bytes());
        buf.extend_from_slice(&achs);

        // Chunk 2: counters
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&((counters.len() * 4) as u32).to_le_bytes());
        buf.extend_from_slice(&(counters.len() as u32).to_le_bytes());
        for &v in counters {
            buf.extend_from_slice(&v.to_le_bytes());
        }

        // Chunk 3: level counters
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&56u32.to_le_bytes());
        buf.extend_from_slice(&14u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 56]);

        // Chunk 4: collectibles
        let mut items = vec![0u8; item_cnt];
        items[1] = 1;
        items[10] = 1;
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&((item_cnt * 4) as u32).to_le_bytes());
        buf.extend_from_slice(&(item_cnt as u32).to_le_bytes());
        buf.extend_from_slice(&items);

        // Chunk 5 & 6
        buf.extend_from_slice(&5u32.to_le_bytes());
        buf.extend_from_slice(&28u32.to_le_bytes());
        buf.extend_from_slice(&7u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 7]);

        buf.extend_from_slice(&6u32.to_le_bytes());
        buf.extend_from_slice(&400u32.to_le_bytes());
        buf.extend_from_slice(&100u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 100]);

        // Chunk 7: challenges
        let mut chs = vec![0u8; ch_cnt];
        chs[1] = 1;
        buf.extend_from_slice(&7u32.to_le_bytes());
        buf.extend_from_slice(&((ch_cnt * 4) as u32).to_le_bytes());
        buf.extend_from_slice(&(ch_cnt as u32).to_le_bytes());
        buf.extend_from_slice(&chs);

        // Chunk 8, 9, 10
        buf.extend_from_slice(&8u32.to_le_bytes());
        buf.extend_from_slice(&80u32.to_le_bytes());
        buf.extend_from_slice(&20u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 80]);

        buf.extend_from_slice(&9u32.to_le_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 8]);

        buf.extend_from_slice(&10u32.to_le_bytes());
        buf.extend_from_slice(&328u32.to_le_bytes());
        buf.extend_from_slice(&82u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 82]);

        buf.extend_from_slice(&0x12345678u32.to_le_bytes());
        buf
    }

    #[test]
    fn test_rebirth_06r() {
        let mut c = vec![0i32; 100];
        c[1] = 15;
        c[10] = 42;
        c[20] = 500;
        c[27] = 2; // Isaac Mom's Heart (Hard)
        c[27 + 10 + 11 * 5] = 2; // The Lost The Lamb (Hard)
        c[93] = 4; // boss_rushes_cleared

        let bytes = build_synthetic_save(b"ISAACNGSAVE06R  ", 179, &c, 342, 21);
        let parsed = parse_save_bytes(&bytes, "persistentgamedata1.dat", 0).unwrap();
        assert_eq!(parsed.edition, Edition::Rebirth);
        assert_eq!(parsed.total_achievements, 178);
        assert_eq!(parsed.unlocked_achievements.len(), 2);
        assert_eq!(parsed.stats.mom_kills, 15);
        assert_eq!(parsed.stats.boss_rushes_cleared, 4);
        assert_eq!(parsed.characters.len(), 11);
        assert_eq!(parsed.total_marks_possible, 66);
        assert_eq!(parsed.characters[0].marks[0].1, 2);
        assert_eq!(parsed.characters[10].name, "The Lost");
        assert_eq!(parsed.characters[10].marks[5].1, 2);
    }

    #[test]
    fn test_afterbirth_08r() {
        let mut c = vec![0i32; 163];
        c[1] = 25;
        c[105] = 7;
        c[107] = 3;
        c[109] = 999;
        c[110 + 12 + 13 * 2] = 2; // Keeper Hush (Hard)
        c[149] = 5;

        let bytes = build_synthetic_save(b"ISAACNGSAVE08R  ", 277, &c, 442, 31);
        let parsed = parse_save_bytes(&bytes, "ab_persistentgamedata1.dat", 0).unwrap();
        assert_eq!(parsed.edition, Edition::Afterbirth);
        assert_eq!(parsed.total_achievements, 276);
        assert_eq!(parsed.stats.boss_rushes_cleared, 7);
        assert_eq!(parsed.stats.greed_donation_machine, 999);
        assert_eq!(parsed.stats.hush_kills, 5);
        assert_eq!(parsed.characters.len(), 13);
        assert_eq!(parsed.total_marks_possible, 117);
        assert_eq!(parsed.characters[12].name, "Keeper");
        assert_eq!(parsed.characters[12].marks[8].1, 2);
    }

    #[test]
    fn test_real_local_saves_if_present() {
        let repp = Path::new("/home/moises-guevara/.local/share/Steam/userdata/1466811054/250900/remote/rep+persistentgamedata1.dat");
        if repp.is_file() {
            let p = parse_save_file(repp).unwrap();
            assert_eq!(p.edition, Edition::RepentancePlus);
            assert_eq!(p.characters.len(), 34);
            assert_eq!(p.total_marks_possible, 408);
            let exp = export_rep09r_bytes(repp).unwrap();
            let p09 = parse_save_bytes(&exp, "rep_persistentgamedata1.dat", 0).unwrap();
            assert_eq!(p09.edition, Edition::Repentance);
            assert_eq!(p09.total_achievements, 637);
        }
        let abp = Path::new("/home/moises-guevara/.local/share/Steam/userdata/1466811054/250900/remote/abp_persistentgamedata1.dat");
        if abp.is_file() {
            let p = parse_save_file(abp).unwrap();
            assert_eq!(p.edition, Edition::AfterbirthPlus);
            assert_eq!(p.characters.len(), 15);
            assert_eq!(p.total_marks_possible, 150);
        }
    }
}
