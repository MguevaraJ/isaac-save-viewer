//! Complete, exact Repentance+ character unlock catalog for all 34 playable characters
//! (17 Normal + 17 Tainted), mapping every completion mark, mode, difficulty, and special
//! character unlock to its official Achievement ID, display tag, and live save progress.

use crate::metadata::GameMetadata;
use crate::parser::{CharacterMarks, Edition, MarkKind, SaveData};

/// Mode / difficulty category used for visual badges and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockDifficulty {
    /// Any difficulty (Normal or Hard) — standard main-path boss.
    NormalOrHard,
    /// Hard Mode strictly required (e.g., Mom's Heart Hard, All 12 Marks Hard, Bethany).
    HardOnly,
    /// Standard Greed Mode (also earned in Greedier Mode).
    Greed,
    /// Greedier Mode strictly required.
    Greedier,
    /// Special run objective (e.g., Red Key closet in Home to unlock Tainted counterpart).
    SpecialHome,
    /// Global/general run unlock achievable with any character.
    General,
}

impl UnlockDifficulty {
    pub fn detail_label(self) -> &'static str {
        match self {
            Self::NormalOrHard => "NORMAL O HARD",
            Self::HardOnly => "SOLO MODO HARD",
            Self::Greed => "MODO GREED O GREEDIER",
            Self::Greedier => "SOLO MODO GREEDIER",
            Self::SpecialHome => "HOME (RED KEY / CRACKED KEY)",
            Self::General => "CUALQUIER PERSONAJE",
        }
    }
}

/// Which icon to render beside the unlock row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockIcon {
    Mark(MarkKind),
    /// Tainted 4-boss cluster (Isaac + ??? + Satan + The Lamb).
    BigFour,
    /// Tainted 2-boss cluster (Boss Rush + Hush).
    RushAndHush,
    /// All Hard completion marks on the character's Post-It.
    AllHard,
    /// Red Key / Tainted unlock in Home.
    TaintedCloset,
    /// General run milestone / global unlock.
    General,
}

/// Filter mode inside the Character Unlocks view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharUnlockFilter {
    All,
    Missing,
    Hard,
    Greed,
    General,
}

impl CharUnlockFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Missing,
            Self::Missing => Self::Hard,
            Self::Hard => Self::Greed,
            Self::Greed => Self::General,
            Self::General => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Missing => "FALTA",
            Self::Hard => "HARD",
            Self::Greed => "GREED",
            Self::General => "GRAL",
        }
    }
}

/// One resolved unlockable entry for a selected character against the active save file.
#[derive(Debug, Clone)]
pub struct ResolvedCharUnlock {
    pub ach_id: usize,
    pub reward_name: String,
    pub short_boss: String,
    pub requirement: String,
    pub progress_note: String,
    pub difficulty: UnlockDifficulty,
    pub icon: UnlockIcon,
    pub unlocked: bool,
    pub related_mark: Option<MarkKind>,
}

struct NormalIds {
    heart_hard: usize,
    isaac: usize,
    satan: usize,
    blue_baby: usize,
    lamb: usize,
    boss_rush: usize,
    hush: usize,
    mega_satan: usize,
    greed: usize,
    greedier: usize,
    delirium: usize,
    all_hard: usize,
    mother: usize,
    beast: usize,
    tainted_unlock: usize,
}

/// Official Repentance+ Achievement IDs for Normal characters `0..=16`.
fn normal_char_ids(base_id: usize) -> Option<NormalIds> {
    let ids = match base_id {
        // 0: Isaac
        0 => NormalIds {
            heart_hard: 167,
            isaac: 106,
            satan: 43,
            blue_baby: 49,
            lamb: 149,
            boss_rush: 70,
            hush: 179,
            mega_satan: 205,
            greed: 192,
            greedier: 296,
            delirium: 282,
            all_hard: 253,
            mother: 440,
            beast: 441,
            tainted_unlock: 474,
        },
        // 1: Magdalene
        1 => NormalIds {
            heart_hard: 168,
            isaac: 20,
            satan: 45,
            blue_baby: 50,
            lamb: 71,
            boss_rush: 109,
            hush: 180,
            mega_satan: 206,
            greed: 193,
            greedier: 297,
            delirium: 283,
            all_hard: 254,
            mother: 442,
            beast: 443,
            tainted_unlock: 475,
        },
        // 2: Cain
        2 => NormalIds {
            heart_hard: 171,
            isaac: 21,
            satan: 46,
            blue_baby: 75,
            lamb: 51,
            boss_rush: 110,
            hush: 181,
            mega_satan: 207,
            greed: 194,
            greedier: 298,
            delirium: 284,
            all_hard: 261,
            mother: 444,
            beast: 445,
            tainted_unlock: 476,
        },
        // 3: Judas
        3 => NormalIds {
            heart_hard: 170,
            isaac: 107,
            satan: 72,
            blue_baby: 77,
            lamb: 52,
            boss_rush: 108,
            hush: 182,
            mega_satan: 208,
            greed: 195,
            greedier: 299,
            delirium: 285,
            all_hard: 263,
            mother: 446,
            beast: 447,
            tainted_unlock: 477,
        },
        // 4: ??? (Blue Baby)
        4 => NormalIds {
            heart_hard: 174,
            isaac: 29,
            satan: 48,
            blue_baby: 113,
            lamb: 73,
            boss_rush: 114,
            hush: 183,
            mega_satan: 209,
            greed: 196,
            greedier: 300,
            delirium: 286,
            all_hard: 252,
            mother: 448,
            beast: 449,
            tainted_unlock: 478,
        },
        // 5: Eve
        5 => NormalIds {
            heart_hard: 169,
            isaac: 76,
            satan: 44,
            blue_baby: 53,
            lamb: 111,
            boss_rush: 112,
            hush: 184,
            mega_satan: 210,
            greed: 197,
            greedier: 302,
            delirium: 288,
            all_hard: 255,
            mother: 450,
            beast: 451,
            tainted_unlock: 479,
        },
        // 6: Samson
        6 => NormalIds {
            heart_hard: 177,
            isaac: 54,
            satan: 56,
            blue_baby: 55,
            lamb: 74,
            boss_rush: 115,
            hush: 185,
            mega_satan: 211,
            greed: 198,
            greedier: 301,
            delirium: 287,
            all_hard: 262,
            mother: 452,
            beast: 453,
            tainted_unlock: 480,
        },
        // 7: Azazel
        7 => NormalIds {
            heart_hard: 173,
            isaac: 126,
            satan: 127,
            blue_baby: 128,
            lamb: 47,
            boss_rush: 9,
            hush: 186,
            mega_satan: 212,
            greed: 199,
            greedier: 304,
            delirium: 290,
            all_hard: 259,
            mother: 454,
            beast: 455,
            tainted_unlock: 481,
        },
        // 8: Lazarus
        8 => NormalIds {
            heart_hard: 172,
            isaac: 116,
            satan: 117,
            blue_baby: 118,
            lamb: 119,
            boss_rush: 120,
            hush: 187,
            mega_satan: 213,
            greed: 200,
            greedier: 305,
            delirium: 291,
            all_hard: 257,
            mother: 456,
            beast: 457,
            tainted_unlock: 482,
        },
        // 9: Eden
        9 => NormalIds {
            heart_hard: 176,
            isaac: 121,
            satan: 122,
            blue_baby: 123,
            lamb: 124,
            boss_rush: 125,
            hush: 188,
            mega_satan: 214,
            greed: 201,
            greedier: 303,
            delirium: 289,
            all_hard: 256,
            mother: 458,
            beast: 459,
            tainted_unlock: 483,
        },
        // 10: The Lost
        10 => NormalIds {
            heart_hard: 175,
            isaac: 129,
            satan: 130,
            blue_baby: 131,
            lamb: 132,
            boss_rush: 133,
            hush: 189,
            mega_satan: 215,
            greed: 202,
            greedier: 307,
            delirium: 293,
            all_hard: 156, // Godhead!
            mother: 460,
            beast: 461,
            tainted_unlock: 484,
        },
        // 11: Lilith
        11 => NormalIds {
            heart_hard: 223,
            isaac: 218,
            satan: 220,
            blue_baby: 219,
            lamb: 221,
            boss_rush: 222,
            hush: 190,
            mega_satan: 216,
            greed: 203,
            greedier: 306,
            delirium: 292,
            all_hard: 260,
            mother: 462,
            beast: 463,
            tainted_unlock: 485,
        },
        // 12: Keeper
        12 => NormalIds {
            heart_hard: 241,
            isaac: 236,
            satan: 237,
            blue_baby: 238,
            lamb: 239,
            boss_rush: 240,
            hush: 191,
            mega_satan: 217,
            greed: 204,
            greedier: 308,
            delirium: 294,
            all_hard: 264,
            mother: 464,
            beast: 465,
            tainted_unlock: 486,
        },
        // 13: Apollyon
        13 => NormalIds {
            heart_hard: 318, // Smelter
            isaac: 310,      // Locust of Wrath
            satan: 311,      // Locust of Pestilence
            blue_baby: 312,  // Locust of Famine
            lamb: 313,       // Locust of Death
            boss_rush: 314,  // Locust of Conquest
            hush: 315,       // Hushy
            mega_satan: 317, // Mort Baby
            greed: 316,      // Brown Nugget
            greedier: 309,   // Black Rune
            delirium: 295,   // Void
            all_hard: 319,   // Apollyon Baby
            mother: 466,
            beast: 467,
            tainted_unlock: 487,
        },
        // 14: The Forgotten
        14 => NormalIds {
            heart_hard: 392,
            isaac: 393,
            satan: 394,
            blue_baby: 395,
            lamb: 396,
            boss_rush: 397,
            hush: 398,
            mega_satan: 403,
            greed: 399,
            greedier: 400,
            delirium: 401,
            all_hard: 402,
            mother: 468,
            beast: 469,
            tainted_unlock: 488,
        },
        // 15: Bethany
        15 => NormalIds {
            heart_hard: 416,
            isaac: 417,
            satan: 418,
            blue_baby: 419,
            lamb: 420,
            boss_rush: 421,
            hush: 423,
            mega_satan: 427,
            greed: 422,
            greedier: 424,
            delirium: 425,
            all_hard: 426,
            mother: 470,
            beast: 471,
            tainted_unlock: 489,
        },
        // 16: Jacob & Esau
        16 => NormalIds {
            heart_hard: 428,
            isaac: 429,
            satan: 430,
            blue_baby: 431,
            lamb: 432,
            boss_rush: 433,
            hush: 435,
            mega_satan: 439,
            greed: 434,
            greedier: 436,
            delirium: 437,
            all_hard: 438,
            mother: 472,
            beast: 473,
            tainted_unlock: 490,
        },
        _ => return None,
    };
    Some(ids)
}

/// Official Reversed Tarot Card achievement ID for Tainted character `base_id = 0..=16` (Greedier Mode).
fn tainted_greedier_ach_id(base_id: usize) -> usize {
    match base_id {
        0 => 541,  // T. Isaac -> The Stars?
        1 => 530,  // T. Magdalene -> The Lovers?
        2 => 534,  // T. Cain -> Wheel of Fortune?
        3 => 525,  // T. Judas -> The Magician?
        4 => 528,  // T. ??? -> The Emperor?
        5 => 527,  // T. Eve -> The Empress?
        6 => 535,  // T. Samson -> Strength?
        7 => 539,  // T. Azazel -> The Devil?
        8 => 543,  // T. Lazarus -> Judgement?
        9 => 544,  // T. Eden -> The World?
        10 => 524, // T. Lost -> The Fool?
        11 => 526, // T. Lilith -> The High Priestess?
        12 => 536, // T. Keeper -> The Hanged Man?
        13 => 540, // T. Apollyon -> The Tower?
        14 => 537, // T. Forgotten -> Death?
        15 => 529, // T. Bethany -> The Hierophant?
        _ => 542,  // T. Jacob -> The Sun and the Moon
    }
}

fn ach_name(meta: &GameMetadata, id: usize) -> String {
    meta.achievements
        .get(&id)
        .map(|a| a.name.clone())
        .unwrap_or_else(|| format!("Secret #{id}"))
}

fn mark_level(ch: &CharacterMarks, kind: MarkKind) -> u8 {
    ch.marks
        .iter()
        .find(|(m, _)| m.kind == kind)
        .map(|(_, l)| *l)
        .unwrap_or(0)
}

/// Build the complete, edition-aware list of unlockables for `ch` evaluated against `save`.
pub fn build_character_unlocks(
    ch: &CharacterMarks,
    save: &SaveData,
    meta: &GameMetadata,
) -> Vec<ResolvedCharUnlock> {
    let mut out = Vec::new();
    let ed = save.edition;
    let is_unlocked = |aid: usize| save.unlocked_achievements.contains(&aid);

    if !ch.tainted {
        let Some(ids) = normal_char_ids(ch.id) else {
            return out;
        };

        let mut push_mark = |aid: usize,
                             short_boss: &str,
                             req: &str,
                             diff: UnlockDifficulty,
                             icon: UnlockIcon,
                             rel: Option<MarkKind>,
                             prog: String| {
            if aid > save.total_achievements {
                return;
            }
            out.push(ResolvedCharUnlock {
                ach_id: aid,
                reward_name: ach_name(meta, aid),
                short_boss: short_boss.to_string(),
                requirement: req.to_string(),
                progress_note: prog,
                difficulty: diff,
                icon,
                unlocked: is_unlocked(aid),
                related_mark: rel,
            });
        };

        let heart_lvl = mark_level(ch, MarkKind::MomsHeart);
        push_mark(
            ids.heart_hard,
            "HEART",
            "DERROTAR A MOM'S HEART EN HARD",
            UnlockDifficulty::HardOnly,
            UnlockIcon::Mark(MarkKind::MomsHeart),
            Some(MarkKind::MomsHeart),
            match heart_lvl {
                2 => "COMPLETADO EN HARD".into(),
                1 => "HECHO EN NORMAL — FALTA HARD".into(),
                _ => "PENDIENTE (REQUIERE HARD)".into(),
            },
        );

        let std_status = |kind: MarkKind| -> String {
            match mark_level(ch, kind) {
                2 => "COMPLETADO EN HARD".into(),
                1 => "COMPLETADO EN NORMAL".into(),
                _ => "PENDIENTE — NORMAL O HARD".into(),
            }
        };

        push_mark(
            ids.isaac,
            "ISAAC",
            "DERROTAR A ISAAC (CATHEDRAL)",
            UnlockDifficulty::NormalOrHard,
            UnlockIcon::Mark(MarkKind::Isaac),
            Some(MarkKind::Isaac),
            std_status(MarkKind::Isaac),
        );
        push_mark(
            ids.satan,
            "SATAN",
            "DERROTAR A SATAN (SHEOL)",
            UnlockDifficulty::NormalOrHard,
            UnlockIcon::Mark(MarkKind::Satan),
            Some(MarkKind::Satan),
            std_status(MarkKind::Satan),
        );
        push_mark(
            ids.blue_baby,
            "???",
            "DERROTAR A ??? (THE CHEST)",
            UnlockDifficulty::NormalOrHard,
            UnlockIcon::Mark(MarkKind::BlueBaby),
            Some(MarkKind::BlueBaby),
            std_status(MarkKind::BlueBaby),
        );
        push_mark(
            ids.lamb,
            "LAMB",
            "DERROTAR A THE LAMB (DARK ROOM)",
            UnlockDifficulty::NormalOrHard,
            UnlockIcon::Mark(MarkKind::Lamb),
            Some(MarkKind::Lamb),
            std_status(MarkKind::Lamb),
        );
        push_mark(
            ids.boss_rush,
            "RUSH",
            "COMPLETAR BOSS RUSH (EN 20 MIN)",
            UnlockDifficulty::NormalOrHard,
            UnlockIcon::Mark(MarkKind::BossRush),
            Some(MarkKind::BossRush),
            std_status(MarkKind::BossRush),
        );

        if ed != Edition::Rebirth {
            push_mark(
                ids.hush,
                "HUSH",
                "DERROTAR A HUSH (EN 30 MIN)",
                UnlockDifficulty::NormalOrHard,
                UnlockIcon::Mark(MarkKind::Hush),
                Some(MarkKind::Hush),
                std_status(MarkKind::Hush),
            );
            push_mark(
                ids.mega_satan,
                "MEGA",
                "DERROTAR A MEGA SATAN",
                UnlockDifficulty::NormalOrHard,
                UnlockIcon::Mark(MarkKind::MegaSatan),
                Some(MarkKind::MegaSatan),
                std_status(MarkKind::MegaSatan),
            );
            let greed_lvl = mark_level(ch, MarkKind::Greed);
            push_mark(
                ids.greed,
                "GREED",
                "COMPLETAR MODO GREED",
                UnlockDifficulty::Greed,
                UnlockIcon::Mark(MarkKind::Greed),
                Some(MarkKind::Greed),
                match greed_lvl {
                    2 => "COMPLETADO EN GREEDIER".into(),
                    1 => "COMPLETADO EN GREED".into(),
                    _ => "PENDIENTE — MODO GREED".into(),
                },
            );
        }

        if !matches!(ed, Edition::Rebirth | Edition::Afterbirth) {
            let greed_lvl = mark_level(ch, MarkKind::Greed);
            push_mark(
                ids.greedier,
                "GRD+",
                "COMPLETAR MODO GREEDIER",
                UnlockDifficulty::Greedier,
                UnlockIcon::Mark(MarkKind::Greed),
                Some(MarkKind::Greed),
                match greed_lvl {
                    2 => "COMPLETADO EN GREEDIER".into(),
                    1 => "SOLO GREED — FALTA GREEDIER".into(),
                    _ => "PENDIENTE — REQUIERE GREEDIER".into(),
                },
            );
            push_mark(
                ids.delirium,
                "DELIR",
                "DERROTAR A DELIRIUM (THE VOID)",
                UnlockDifficulty::NormalOrHard,
                UnlockIcon::Mark(MarkKind::Delirium),
                Some(MarkKind::Delirium),
                std_status(MarkKind::Delirium),
            );
        }

        if ed.is_rep_or_plus() {
            push_mark(
                ids.mother,
                "MOTHER",
                "DERROTAR A MOTHER (CORPSE)",
                UnlockDifficulty::NormalOrHard,
                UnlockIcon::Mark(MarkKind::Mother),
                Some(MarkKind::Mother),
                std_status(MarkKind::Mother),
            );
            push_mark(
                ids.beast,
                "BEAST",
                "DERROTAR A THE BEAST (HOME)",
                UnlockDifficulty::NormalOrHard,
                UnlockIcon::Mark(MarkKind::Beast),
                Some(MarkKind::Beast),
                std_status(MarkKind::Beast),
            );
        }

        // All Hard Marks completion reward (Godhead for The Lost, Co-op Baby for all others!)
        push_mark(
            ids.all_hard,
            "ALL H",
            if ch.id == 10 {
                "TODAS LAS MARCAS EN HARD (GODHEAD)"
            } else {
                "TODAS LAS MARCAS EN MODO HARD"
            },
            UnlockDifficulty::HardOnly,
            UnlockIcon::AllHard,
            None,
            if ch.all_hard {
                format!("POST-IT COMPLETO ({}/{} HARD)", ch.hard_done, ch.possible)
            } else {
                format!(
                    "PROGRESO: {}/{} HARD (FALTAN {})",
                    ch.hard_done,
                    ch.possible,
                    ch.possible.saturating_sub(ch.hard_done)
                )
            },
        );

        // Repentance Tainted Counterpart unlock via Red Key / Cracked Key in Home!
        if ed.is_rep_or_plus() {
            let t_unlocked = is_unlocked(ids.tainted_unlock);
            push_mark(
                ids.tainted_unlock,
                "TAINT",
                "ABRIR CLOSET DE HOME CON RED KEY",
                UnlockDifficulty::SpecialHome,
                UnlockIcon::TaintedCloset,
                None,
                if t_unlocked {
                    "PERSONAJE TAINTED DESBLOQUEADO".into()
                } else {
                    "PENDIENTE — USA CRACKED/RED KEY EN HOME".into()
                },
            );
        }

        // Special character-specific bonus: Lazarus unlocks Bethany (Mom's Heart Hard without dying)
        if ed.is_rep_or_plus() && ch.id == 8 {
            let beth_done = is_unlocked(404);
            push_mark(
                404,
                "BETH",
                "MOM'S HEART EN HARD SIN MORIR",
                UnlockDifficulty::HardOnly,
                UnlockIcon::Mark(MarkKind::MomsHeart),
                Some(MarkKind::MomsHeart),
                if beth_done {
                    "BETHANY DESBLOQUEADA".into()
                } else {
                    "PENDIENTE — HARD SIN PERDER VIDA".into()
                },
            );
        }
    } else {
        // TAINTED CHARACTER (id 17..=33 -> base_id 0..=16) — Official 7 Repentance Unlocks!
        let base_id = ch.id - 17;
        if base_id >= 17 || !ed.is_rep_or_plus() {
            return out;
        }

        // 1. Big 4 Cluster: Isaac + ??? + Satan + The Lamb -> Trinket (548 + 2*base_id)
        let big4_marks = [
            (MarkKind::Isaac, "ISAAC"),
            (MarkKind::BlueBaby, "???"),
            (MarkKind::Satan, "SATAN"),
            (MarkKind::Lamb, "LAMB"),
        ];
        let mut big4_done = 0usize;
        let mut big4_missing = Vec::new();
        for (mk, lbl) in big4_marks {
            if mark_level(ch, mk) > 0 {
                big4_done += 1;
            } else {
                big4_missing.push(lbl);
            }
        }
        let big4_id = 548 + base_id * 2;
        out.push(ResolvedCharUnlock {
            ach_id: big4_id,
            reward_name: ach_name(meta, big4_id),
            short_boss: format!("4 JEFES {big4_done}/4"),
            requirement: "ISAAC + ??? + SATAN + THE LAMB".into(),
            progress_note: if big4_missing.is_empty() {
                "4/4 COMPLETADO!".into()
            } else {
                format!("FALTA: {}", big4_missing.join(", "))
            },
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::BigFour,
            unlocked: is_unlocked(big4_id),
            related_mark: Some(MarkKind::Isaac),
        });

        // 2. Boss Rush + Hush Cluster -> Soul Stone (618 + base_id)
        let rush_ok = mark_level(ch, MarkKind::BossRush) > 0;
        let hush_ok = mark_level(ch, MarkKind::Hush) > 0;
        let rh_done = usize::from(rush_ok) + usize::from(hush_ok);
        let rh_note = match (rush_ok, hush_ok) {
            (true, true) => "2/2 COMPLETADO!".into(),
            (true, false) => "FALTA: HUSH (EN 30 MIN)".into(),
            (false, true) => "FALTA: BOSS RUSH (EN 20 MIN)".into(),
            (false, false) => "FALTA: BOSS RUSH Y HUSH".into(),
        };
        let soul_id = 618 + base_id;
        out.push(ResolvedCharUnlock {
            ach_id: soul_id,
            reward_name: ach_name(meta, soul_id),
            short_boss: format!("RUSH+HUSH {rh_done}/2"),
            requirement: "COMPLETAR BOSS RUSH Y HUSH".into(),
            progress_note: rh_note,
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::RushAndHush,
            unlocked: is_unlocked(soul_id),
            related_mark: Some(MarkKind::Hush),
        });

        // 3. Mega Satan -> Pickup / Chest / Mechanic (601 + base_id)
        let mega_id = 601 + base_id;
        let mega_lvl = mark_level(ch, MarkKind::MegaSatan);
        out.push(ResolvedCharUnlock {
            ach_id: mega_id,
            reward_name: ach_name(meta, mega_id),
            short_boss: "MEGA SATAN".into(),
            requirement: "DERROTAR A MEGA SATAN".into(),
            progress_note: match mega_lvl {
                2 => "COMPLETADO EN HARD".into(),
                1 => "COMPLETADO EN NORMAL".into(),
                _ => "PENDIENTE — NORMAL O HARD".into(),
            },
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::Mark(MarkKind::MegaSatan),
            unlocked: is_unlocked(mega_id),
            related_mark: Some(MarkKind::MegaSatan),
        });

        // 4. Delirium -> Signature Item (584 + base_id)
        let del_id = 584 + base_id;
        let del_lvl = mark_level(ch, MarkKind::Delirium);
        out.push(ResolvedCharUnlock {
            ach_id: del_id,
            reward_name: ach_name(meta, del_id),
            short_boss: "DELIRIUM".into(),
            requirement: "DERROTAR A DELIRIUM (THE VOID)".into(),
            progress_note: match del_lvl {
                2 => "COMPLETADO EN HARD".into(),
                1 => "COMPLETADO EN NORMAL".into(),
                _ => "PENDIENTE — NORMAL O HARD".into(),
            },
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::Mark(MarkKind::Delirium),
            unlocked: is_unlocked(del_id),
            related_mark: Some(MarkKind::Delirium),
        });

        // 5. Mother -> Trinket (549 + 2*base_id)
        let mom_id = 549 + base_id * 2;
        let mom_lvl = mark_level(ch, MarkKind::Mother);
        out.push(ResolvedCharUnlock {
            ach_id: mom_id,
            reward_name: ach_name(meta, mom_id),
            short_boss: "MOTHER".into(),
            requirement: "DERROTAR A MOTHER (CORPSE)".into(),
            progress_note: match mom_lvl {
                2 => "COMPLETADO EN HARD".into(),
                1 => "COMPLETADO EN NORMAL".into(),
                _ => "PENDIENTE — NORMAL O HARD".into(),
            },
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::Mark(MarkKind::Mother),
            unlocked: is_unlocked(mom_id),
            related_mark: Some(MarkKind::Mother),
        });

        // 6. The Beast -> Major Item (491 + base_id)
        let beast_id = 491 + base_id;
        let beast_lvl = mark_level(ch, MarkKind::Beast);
        out.push(ResolvedCharUnlock {
            ach_id: beast_id,
            reward_name: ach_name(meta, beast_id),
            short_boss: "THE BEAST".into(),
            requirement: "DERROTAR A THE BEAST (HOME)".into(),
            progress_note: match beast_lvl {
                2 => "COMPLETADO EN HARD".into(),
                1 => "COMPLETADO EN NORMAL".into(),
                _ => "PENDIENTE — NORMAL O HARD".into(),
            },
            difficulty: UnlockDifficulty::NormalOrHard,
            icon: UnlockIcon::Mark(MarkKind::Beast),
            unlocked: is_unlocked(beast_id),
            related_mark: Some(MarkKind::Beast),
        });

        // 7. Ultra Greedier -> Reversed Tarot Card
        let greedier_id = tainted_greedier_ach_id(base_id);
        let greed_lvl = mark_level(ch, MarkKind::Greed);
        out.push(ResolvedCharUnlock {
            ach_id: greedier_id,
            reward_name: ach_name(meta, greedier_id),
            short_boss: "GREEDIER".into(),
            requirement: "COMPLETAR MODO GREEDIER".into(),
            progress_note: match greed_lvl {
                2 => "COMPLETADO EN GREEDIER".into(),
                1 => "SOLO GREED — FALTA GREEDIER".into(),
                _ => "PENDIENTE — REQUIERE GREEDIER".into(),
            },
            difficulty: UnlockDifficulty::Greedier,
            icon: UnlockIcon::Mark(MarkKind::Greed),
            unlocked: is_unlocked(greedier_id),
            related_mark: Some(MarkKind::Greed),
        });
    }

    out
}

pub fn matches_unlock_filter(u: &ResolvedCharUnlock, filter: CharUnlockFilter) -> bool {
    match filter {
        CharUnlockFilter::All | CharUnlockFilter::General => true,
        CharUnlockFilter::Missing => !u.unlocked,
        CharUnlockFilter::Hard => matches!(u.difficulty, UnlockDifficulty::HardOnly),
        CharUnlockFilter::Greed => {
            matches!(u.difficulty, UnlockDifficulty::Greed | UnlockDifficulty::Greedier)
        }
    }
}

/// Build the complete list of GENERAL (non-character-exclusive, non-challenge) unlockables
/// you can work on during any run, sorted with MISSING unlocks first and enriched with live
/// progress counters directly from `save.stats`!
pub fn build_general_unlocks(save: &SaveData, meta: &GameMetadata) -> Vec<ResolvedCharUnlock> {
    use crate::unlock_guides::{
        ach_to_completed_challenge, ach_to_unlocked_challenge, achievement_how_to_unlock,
    };

    let st = &save.stats;
    let mut out = Vec::new();

    for aid in 1..=save.total_achievements {
        // Skip single-character completion marks & Tainted closet unlocks (shown on character tabs)
        if character_achievement_guide(aid).is_some() {
            continue;
        }
        // Skip challenge completion rewards & challenge unlocks (shown on Challenges view)
        if ach_to_completed_challenge(aid).is_some() || ach_to_unlocked_challenge(aid).is_some() {
            continue;
        }
        // Skip Lazarus-specific Bethany unlock (shown on Lazarus's character tab)
        if aid == 404 {
            continue;
        }

        let unlocked = save.unlocked_achievements.contains(&aid);
        let reward_name = ach_name(meta, aid);
        let requirement = achievement_how_to_unlock(aid, meta);

        let is_greed_machine = matches!(aid, 242..=251 | 275 | 341);
        let is_hard_global = matches!(aid, 547 | 636);
        let difficulty = if is_hard_global {
            UnlockDifficulty::HardOnly
        } else if is_greed_machine {
            UnlockDifficulty::Greed
        } else {
            UnlockDifficulty::General
        };
        let icon = if is_hard_global {
            UnlockIcon::AllHard
        } else if is_greed_machine {
            UnlockIcon::Mark(MarkKind::Greed)
        } else {
            UnlockIcon::General
        };

        let progress_note = if unlocked {
            "COMPLETADO EN ESTA PARTIDA".to_string()
        } else {
            general_live_progress(aid, st, save)
                .unwrap_or_else(|| "PENDIENTE EN ESTA PARTIDA".to_string())
        };

        out.push(ResolvedCharUnlock {
            ach_id: aid,
            reward_name,
            short_boss: format!("#{aid}"),
            requirement,
            progress_note,
            difficulty,
            icon,
            unlocked,
            related_mark: None,
        });
    }

    // Missing general unlocks FIRST so you immediately see what you can still achieve!
    out.sort_by_key(|u| (u.unlocked, u.ach_id));
    out
}

fn general_live_progress(
    aid: usize,
    st: &crate::parser::GlobalStats,
    save: &SaveData,
) -> Option<String> {
    let ratio = |cur: i32, goal: i32, unit: &str| {
        Some(format!("PROGRESO: {}/{goal} {unit}", cur.max(0).min(goal)))
    };
    match aid {
        // Mom's Heart kills
        150 => ratio(st.mom_kills, 2, "MOM KILLS"),
        8 => ratio(st.mom_kills, 3, "MOM KILLS"),
        139 => ratio(st.mom_kills, 4, "MOM KILLS"),
        33 => ratio(st.mom_kills, 5, "MOM KILLS"),
        140 => ratio(st.mom_kills, 6, "MOM KILLS"),
        141 => ratio(st.mom_kills, 7, "MOM KILLS"),
        10 => ratio(st.mom_kills, 8, "MOM KILLS"),
        11 => ratio(st.mom_kills, 9, "MOM KILLS"),
        32 | 234 => ratio(st.mom_kills, 10, "MOM KILLS"),
        34 | 342 => ratio(st.mom_kills, 11, "MOM KILLS"),
        343 => ratio(st.mom_kills, 16, "MOM KILLS"),
        344 => ratio(st.mom_kills, 21, "MOM KILLS"),
        345 => ratio(st.mom_kills, 30, "MOM KILLS"),
        // Shop Donation Machine
        134 => ratio(st.donation_machine, 10, "MONEDAS"),
        151 => ratio(st.donation_machine, 20, "MONEDAS"),
        135 => ratio(st.donation_machine, 50, "MONEDAS"),
        152 => ratio(st.donation_machine, 100, "MONEDAS"),
        136 => ratio(st.donation_machine, 150, "MONEDAS"),
        153 => ratio(st.donation_machine, 200, "MONEDAS"),
        137 => ratio(st.donation_machine, 400, "MONEDAS"),
        154 => ratio(st.donation_machine, 600, "MONEDAS"),
        59 => ratio(st.donation_machine, 900, "MONEDAS"),
        138 => ratio(st.donation_machine, 999, "MONEDAS"),
        // Greed Donation Machine
        242 => ratio(st.greed_donation_machine, 2, "GREED"),
        243 => ratio(st.greed_donation_machine, 14, "GREED"),
        244 => ratio(st.greed_donation_machine, 33, "GREED"),
        245 => ratio(st.greed_donation_machine, 68, "GREED"),
        246 => ratio(st.greed_donation_machine, 111, "GREED"),
        247 => ratio(st.greed_donation_machine, 234, "GREED"),
        248 => ratio(st.greed_donation_machine, 439, "GREED"),
        341 => ratio(st.greed_donation_machine, 500, "GREED"),
        249 => ratio(st.greed_donation_machine, 666, "GREED"),
        250 => ratio(st.greed_donation_machine, 879, "GREED"),
        275 => ratio(st.greed_donation_machine, 999, "GREED"),
        251 => ratio(st.greed_donation_machine, 1000, "GREED"),
        // General Counters
        28 => ratio(st.tinted_rocks_destroyed, 10, "TINTED ROCKS"),
        12 => ratio(st.tinted_rocks_destroyed, 100, "TINTED ROCKS"),
        85 => ratio(st.rocks_destroyed, 100, "ROCAS"),
        350 => ratio(st.rocks_destroyed, 500, "ROCAS"),
        145 => ratio(st.poop_destroyed, 100, "POOPS"),
        353 => ratio(st.rainbow_poops_destroyed, 5, "RAINBOW POOPS"),
        26 => ratio(st.arcades_entered, 10, "ARCADES"),
        30 => ratio(st.deaths, 100, "MUERTES"),
        61 => ratio(st.shopkeepers_killed, 20, "TENDEROS"),
        64 => ratio(st.shell_games_played, 100, "SHELL GAMES"),
        66 => ratio(st.angel_deals_taken, 10, "ANGEL DEALS"),
        380 => ratio(st.angel_deals_taken, 25, "ANGEL DEALS"),
        142 => ratio(st.devil_deals_taken, 20, "DEVIL DEALS"),
        376 => ratio(st.devil_deals_taken, 25, "DEVIL DEALS"),
        383 => ratio(st.devil_deals_taken, 50, "DEVIL DEALS"),
        407 => ratio(st.hush_kills, 3, "HUSH KILLS"),
        320 => ratio(st.hush_kills, 1, "HUSH KILLS"),
        322 => ratio(st.best_streak, 3, "RACHA"),
        545 => ratio(st.battery_bums_killed, 10, "BATTERY BUMS"),
        547 => {
            let norm_hard = save
                .characters
                .iter()
                .filter(|c| !c.tainted && c.all_hard)
                .count();
            Some(format!("PERSONAJES NORMALES FULL HARD: {norm_hard}/17"))
        }
        636 => {
            let all_hard = save.characters.iter().filter(|c| c.all_hard).count();
            Some(format!(
                "PERSONAJES FULL HARD: {all_hard}/{}",
                save.characters.len()
            ))
        }
        637 => Some(format!(
            "LOGROS: {}/{}",
            save.unlocked_achievements.len(),
            save.total_achievements
        )),
        _ => None,
    }
}

/// Official achievement ID required to unlock playable character `char_id` (`0..=33`).
/// Returns `None` for Isaac (`0`), who is unlocked from the start.
pub fn character_unlock_ach_id(char_id: usize) -> Option<usize> {
    match char_id {
        0 => None,
        1 => Some(1),
        2 => Some(2),
        3 => Some(3),
        4 => Some(32),
        5 => Some(42),
        6 => Some(67),
        7 => Some(79),
        8 => Some(80),
        9 => Some(81),
        10 => Some(82),
        11 => Some(199),
        12 => Some(251),
        13 => Some(340),
        14 => Some(390),
        15 => Some(404),
        16 => Some(405),
        17..=33 => Some(474 + (char_id - 17)),
        _ => None,
    }
}

/// Reverse lookup: if `ach_id` is a completion-mark or Tainted unlock for any of the 34 characters,
/// returns a crisp Spanish unlock instruction (e.g. `"DERROTAR A DELIRIUM CON AZAZEL"`).
pub fn character_achievement_guide(ach_id: usize) -> Option<String> {
    use crate::parser::CHARACTERS;

    // Normal characters (0..=16)
    for base in 0..17 {
        let Some(ids) = normal_char_ids(base) else { continue };
        let cname = CHARACTERS[base].name.to_uppercase();
        if ach_id == ids.heart_hard {
            return Some(format!("DERROTAR A MOM'S HEART EN HARD CON {cname}"));
        } else if ach_id == ids.isaac {
            return Some(format!("DERROTAR A ISAAC (CATHEDRAL) CON {cname}"));
        } else if ach_id == ids.satan {
            return Some(format!("DERROTAR A SATAN (SHEOL) CON {cname}"));
        } else if ach_id == ids.blue_baby {
            return Some(format!("DERROTAR A ??? (THE CHEST) CON {cname}"));
        } else if ach_id == ids.lamb {
            return Some(format!("DERROTAR A THE LAMB (DARK ROOM) CON {cname}"));
        } else if ach_id == ids.boss_rush {
            return Some(format!("COMPLETAR BOSS RUSH CON {cname}"));
        } else if ach_id == ids.hush {
            return Some(format!("DERROTAR A HUSH (BLUE WOMB) CON {cname}"));
        } else if ach_id == ids.mega_satan {
            return Some(format!("DERROTAR A MEGA SATAN CON {cname}"));
        } else if ach_id == ids.greed {
            return Some(format!("COMPLETAR MODO GREED CON {cname}"));
        } else if ach_id == ids.greedier {
            return Some(format!("COMPLETAR MODO GREEDIER CON {cname}"));
        } else if ach_id == ids.delirium {
            return Some(format!("DERROTAR A DELIRIUM (VOID) CON {cname}"));
        } else if ach_id == ids.all_hard {
            return Some(format!("TODAS LAS MARCAS EN HARD CON {cname}"));
        } else if ach_id == ids.mother {
            return Some(format!("DERROTAR A MOTHER (CORPSE) CON {cname}"));
        } else if ach_id == ids.beast {
            return Some(format!("DERROTAR A THE BEAST (HOME) CON {cname}"));
        } else if ach_id == ids.tainted_unlock {
            return Some(format!("USAR RED/CRACKED KEY EN CLOSET DE HOME CON {cname}"));
        }
    }

    // Tainted characters (17..=33)
    for base in 0..17 {
        let tname = CHARACTERS[17 + base].name.to_uppercase();
        if ach_id == 491 + base {
            return Some(format!("DERROTAR A THE BEAST CON {tname}"));
        } else if ach_id == 548 + base * 2 {
            return Some(format!("DERROTAR A ISAAC, ???, SATAN Y LAMB CON {tname}"));
        } else if ach_id == 549 + base * 2 {
            return Some(format!("DERROTAR A MOTHER (CORPSE) CON {tname}"));
        } else if ach_id == 584 + base {
            return Some(format!("DERROTAR A DELIRIUM (VOID) CON {tname}"));
        } else if ach_id == 601 + base {
            return Some(format!("DERROTAR A MEGA SATAN CON {tname}"));
        } else if ach_id == 618 + base {
            return Some(format!("COMPLETAR BOSS RUSH Y HUSH CON {tname}"));
        } else if ach_id == tainted_greedier_ach_id(base) {
            return Some(format!("COMPLETAR MODO GREEDIER CON {tname}"));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_34_characters_have_valid_unlock_ids() {
        for base in 0..17 {
            let n = normal_char_ids(base).expect("normal ids");
            assert!(n.heart_hard > 0 && n.heart_hard <= 641);
            assert!(n.tainted_unlock == 474 + base);
            assert!(n.mother == 440 + base * 2);
            assert!(n.beast == 441 + base * 2);
            let tg = tainted_greedier_ach_id(base);
            assert!((524..=544).contains(&tg));
        }
        // Verify all 17 tainted greedier reverse tarot IDs are distinct!
        let mut set = std::collections::BTreeSet::new();
        for base in 0..17 {
            assert!(set.insert(tainted_greedier_ach_id(base)));
        }
        assert_eq!(set.len(), 17);
    }
}
