//! Complete, concise Spanish unlock & discovery guides for every locked/unknown entry across
//! Secrets (all 641 achievements), Items (Stuff I Found), Challenges, Characters, and Bestiary.

use crate::character_unlocks::{character_achievement_guide, character_unlock_ach_id};
use crate::metadata::GameMetadata;
use crate::parser::SaveData;

/// Challenge reward achievement ID for Challenge `1..=45`.
pub fn challenge_reward_ach_id(challenge_id: usize) -> Option<usize> {
    let aid = match challenge_id {
        1 => 89,   // Rune of Hagalaz
        2 => 90,   // Rune of Jera
        3 => 91,   // Rune of Ehwaz
        4 => 92,   // Rune of Dagaz
        5 => 93,   // Rune of Ansuz
        6 => 94,   // Rune of Perthro
        7 => 95,   // Rune of Berkano
        8 => 96,   // Rune of Algiz
        9 => 97,   // Chaos Card
        10 => 98,  // Credit Card
        11 => 99,  // Rules Card
        12 => 100, // Card Against Humanity
        13 => 60,  // Burnt Penny
        14 => 63,  // SMB Super Fan
        15 => 101, // Swallowed Penny
        16 => 102, // Robo-Baby 2.0
        17 => 103, // Death's Touch
        18 => 104, // Technology .5
        19 => 62,  // Epic Fetus
        20 => 105, // Missing No.
        21 => 224, // Gold Heart
        22 => 225, // Get out of Jail Free Card
        23 => 226, // Gold Bomb
        24 => 227, // 2 new pills (Percs/Addicted)
        25 => 228, // 2 new pills (Re-Lax/???)
        26 => 229, // Poker Chip
        27 => 230, // Stud Finder
        28 => 231, // D8
        29 => 232, // Kidney Stone
        30 => 233, // Blank Rune
        31 => 331, // Laz Bleeds More!
        32 => 332, // Maggy Now Holds a Pill!
        33 => 333, // Charged Key
        34 => 334, // Samson Feels Healthy!
        35 => 335, // Greed's Gullet
        36 => 517, // Dirty Mind
        37 => 518, // Sigil of Baphomet
        38 => 519, // Purgatory
        39 => 520, // Spirit Sword
        40 => 521, // Broken Glasses
        41 => 522, // Ice Cube
        42 => 531, // The Chariot?
        43 => 532, // Justice?
        44 => 533, // The Hermit?
        45 => 538, // Temperance?
        _ => return None,
    };
    Some(aid)
}

/// If `ach_id` unlocks a challenge (e.g. `157 -> Challenge #4`), returns that challenge ID.
pub fn ach_to_unlocked_challenge(ach_id: usize) -> Option<usize> {
    let cid = match ach_id {
        157 => 4,
        158 => 5,
        159 => 6,
        160 => 7,
        161 => 8,
        162 => 9,
        163 => 10,
        164 => 11,
        165 => 19,
        166 => 20,
        265..=274 => 21 + (ach_id - 265),
        277..=281 => 31 + (ach_id - 277),
        508..=516 => 37 + (ach_id - 508),
        _ => return None,
    };
    Some(cid)
}

/// Reverse lookup: if `ach_id` is earned by completing a challenge, returns that challenge ID.
pub fn ach_to_completed_challenge(ach_id: usize) -> Option<usize> {
    (1..=45).find(|&cid| challenge_reward_ach_id(cid) == Some(ach_id))
}

/// Returns a clear, concise Spanish explanation of how to unlock ANY achievement `1..=641`.
/// Never returns `"???"` or generic `"Unlocked a new item."`!
pub fn achievement_how_to_unlock(id: usize, meta: &GameMetadata) -> String {
    // 1. Character completion marks & Tainted closet unlocks (all 34 characters!)
    if let Some(guide) = character_achievement_guide(id) {
        return guide;
    }

    // 2. Completing a Challenge
    if let Some(cid) = ach_to_completed_challenge(id) {
        let cname = meta
            .challenges
            .get(&cid)
            .map(|s| s.to_uppercase())
            .unwrap_or_else(|| format!("DESAFIO #{cid}"));
        return format!("COMPLETAR EL DESAFIO #{cid} ({cname})");
    }

    // 3. Unlocking a Challenge (pull exact required achievements from challenges.xml!)
    if let Some(cid) = ach_to_unlocked_challenge(id) {
        if let Some(cm) = meta.challenge_details.get(&cid) {
            if !cm.required_achs.is_empty() {
                let req_names: Vec<String> = cm
                    .required_achs
                    .iter()
                    .take(3)
                    .map(|&ra| {
                        meta.achievements
                            .get(&ra)
                            .map(|a| a.name.to_uppercase())
                            .unwrap_or_else(|| format!("#{ra}"))
                    })
                    .collect();
                return format!("DESBLOQUEAR: {}", req_names.join(" + "));
            }
        }
        return format!("CUMPLIR REQUISITOS DEL DESAFIO #{cid}");
    }

    // 4. All General, Boss, Donation, Booster Pack, Repentance & Repentance+ Achievements!
    let specific: Option<&'static str> = match id {
        // Characters & Core Progression
        1 => Some("TENER 7 O MAS CORAZONES ROJOS MAXIMOS EN UNA RUN"),
        2 => Some("TENER 55 MONEDAS AL MISMO TIEMPO EN UNA RUN"),
        3 => Some("DERROTAR A SATAN POR PRIMERA VEZ"),
        4 | 5 | 6 => Some("DERROTAR A MOM POR PRIMERA VEZ"),
        7 => Some("DERROTAR A UN JINETE DEL APOCALIPSIS POR PRIMERA VEZ"),
        8 => Some("DERROTAR A MOM'S HEART 3 VECES"),
        10 => Some("DERROTAR A MOM'S HEART 8 VECES"),
        11 => Some("DERROTAR A MOM'S HEART 9 VECES"),
        12 => Some("DESTRUIR 100 ROCAS MARCADAS (TINTED ROCKS)"),
        13 => Some("COMPLETAR BASEMENT II POR PRIMERA VEZ"),
        14 => Some("COMPLETAR CAVES II POR PRIMERA VEZ"),
        15 => Some("DERROTAR A LOKII POR PRIMERA VEZ"),
        16 => Some("COMPLETAR BASEMENT 40 VECES"),
        17 => Some("COMPLETAR CAVES 30 VECES"),
        18 => Some("COMPLETAR DEPTHS 20 VECES"),
        19 => Some("CREAR A SUPER BANDAGE GIRL (4 BALL OF BANDAGES)"),
        22 => Some("DERROTAR A LOS 7 PECADOS CAPITALES"),
        23 => Some("DERROTAR A GISH"),
        24 => Some("DERROTAR A STEVEN"),
        25 => Some("DERROTAR A C.H.A.D."),
        26 => Some("ENTRAR A 10 SALAS DE ARCADE"),
        27 => Some("DERROTAR A MOM USANDO THE BIBLE"),
        28 => Some("DESTRUIR 10 ROCAS MARCADAS (TINTED ROCKS)"),
        30 => Some("MORIR 100 VECES EN TOTAL"),
        31 => Some("RECOGER 2 OBJETOS DE CABEZA/GATO EN UNA RUN"),
        32 => Some("DERROTAR A MOM'S HEART 10 VECES"),
        33 => Some("DERROTAR A MOM'S HEART 5 VECES"),
        34 => Some("DERROTAR A MOM'S HEART 11 VECES"),
        35 => Some("TRANSFORMARSE EN MOM (3 OBJETOS DE MOM)"),
        36 => Some("USAR LA CARTA XIII - DEATH 4 VECES"),
        37 => Some("COMPLETAR BASEMENT SIN RECIBIR DANO"),
        38 => Some("COMPLETAR CAVES SIN RECIBIR DANO"),
        39 => Some("COMPLETAR DEPTHS SIN RECIBIR DANO"),
        40 => Some("COMPLETAR WOMB SIN RECIBIR DANO"),
        41 => Some("DERROTAR A ??? Y A THE LAMB"),
        42 => Some("PASAR 2 PISOS SEGUIDOS SIN RECOGER CORAZONES"),
        57 => Some("DERROTAR A ISAAC (CATHEDRAL) 5 VECES"),
        58 => Some("RECOGER AMBAS PIEZAS DE KEY PIECE EN UNA RUN"),
        59 => Some("DONAR 900 MONEDAS A LA MAQUINA DE LA TIENDA"),
        61 => Some("EXPLOTAR 20 TENDEROS (SHOPKEEPERS)"),
        64 => Some("JUGAR 100 VECES AL JUEGO DE LOS VASOS (SHELL GAME)"),
        65 => Some("TRANSFORMARSE EN GUPPY (3 OBJETOS DE GUPPY)"),
        66 => Some("TOMAR 10 OBJETOS EN SALAS DEL ANGEL"),
        67 => Some("PASAR 2 PISOS SEGUIDOS SIN RECIBIR DANO"),
        68 => Some("DERROTAR A ISAAC (CATHEDRAL) 10 VECES"),
        69 => Some("CONSEGUIR TODOS LOS LOGROS Y OBJETOS DE REBIRTH (SIN LOST)"),
        78 => Some("DERROTAR A SATAN (SHEOL) 5 VECES"),
        79 => Some("HACER 3 PACTOS CON EL DIABLO EN UNA SOLA RUN"),
        80 => Some("TENER 4 O MAS CORAZONES DE ALMA A LA VEZ"),
        81 => Some("COMPLETAR THE WOMB POR PRIMERA VEZ"),
        82 => Some("MORIR EN SALA DE SACRIFICIO CON MISSING POSTER"),
        83 => Some("COMPLETAR CHEST O DARK ROOM SIN RECIBIR DANO"),
        84 => Some("CONSEGUIR 100% DE LOGROS Y OBJETOS DE REBIRTH"),
        85 => Some("DESTRUIR 100 ROCAS EN TOTAL"),
        86 => Some("DERROTAR A TODOS LOS JEFES DE BASEMENT"),
        87 => Some("DERROTAR A TODOS LOS JEFES DE CAVES"),
        88 => Some("DERROTAR A TODOS LOS JEFES DE DEPTHS"),
        134 => Some("DONAR 10 MONEDAS A LA MAQUINA DE LA TIENDA"),
        135 => Some("DONAR 50 MONEDAS A LA MAQUINA DE LA TIENDA"),
        136 => Some("DONAR 150 MONEDAS A LA MAQUINA DE LA TIENDA"),
        137 => Some("DONAR 400 MONEDAS A LA MAQUINA DE LA TIENDA"),
        138 => Some("DONAR 999 MONEDAS A LA MAQUINA DE LA TIENDA"),
        139 => Some("DERROTAR A MOM'S HEART 4 VECES"),
        140 => Some("DERROTAR A MOM'S HEART 6 VECES"),
        141 => Some("DERROTAR A MOM'S HEART 7 VECES"),
        142 => Some("TOMAR 20 PACTOS EN SALAS DEL DIABLO"),
        143 => Some("DERROTAR A KRAMPUS"),
        144 => Some("CREAR A SUPER MEAT BOY (4 CUBE OF MEAT)"),
        145 => Some("DESTRUIR 100 CACA (POOPS)"),
        146 => Some("RECOGER 2 OBJETOS DE JERINGA EN UNA RUN"),
        147 => Some("USAR LA MAQUINA DE DONACION DE SANGRE 30 VECES"),
        148 => Some("EXPLOTAR 30 MAQUINAS DE ARCADE"),
        150 => Some("DERROTAR A MOM'S HEART 2 VECES"),
        151 => Some("DONAR 20 MONEDAS A LA MAQUINA DE LA TIENDA"),
        152 => Some("DONAR 100 MONEDAS A LA MAQUINA DE LA TIENDA"),
        153 => Some("DONAR 200 MONEDAS A LA MAQUINA DE LA TIENDA"),
        154 => Some("DONAR 600 MONEDAS A LA MAQUINA DE LA TIENDA"),
        155 => Some("COMPLETAR THE CHEST O DARK ROOM UNA VEZ"),
        178 => Some("TRANSFORMARSE EN BEELZEBUB (3 OBJETOS DE MOSCA)"),
        234 => Some("DERROTAR A MOM'S HEART 10 VECES (BLUE WOMB)"),
        235 => Some("COMPLETAR 100% DE AFTERBIRTH (LOGROS Y OBJETOS)"),
        // Greed Donation Machine
        242 => Some("DONAR 2 MONEDAS EN LA MAQUINA DE MODO GREED"),
        243 => Some("DONAR 14 MONEDAS EN LA MAQUINA DE MODO GREED"),
        244 => Some("DONAR 33 MONEDAS EN LA MAQUINA DE MODO GREED"),
        245 => Some("DONAR 68 MONEDAS EN LA MAQUINA DE MODO GREED"),
        246 => Some("DONAR 111 MONEDAS EN LA MAQUINA DE MODO GREED"),
        247 => Some("DONAR 234 MONEDAS EN LA MAQUINA DE MODO GREED"),
        248 => Some("DONAR 439 MONEDAS EN LA MAQUINA DE MODO GREED"),
        249 => Some("DONAR 666 MONEDAS EN LA MAQUINA DE MODO GREED"),
        250 => Some("DONAR 879 MONEDAS EN LA MAQUINA DE MODO GREED"),
        251 => Some("DONAR 1000 MONEDAS EN LA MAQUINA DE MODO GREED"),
        275 => Some("DONAR 999 MONEDAS EN LA MAQUINA DE MODO GREED"),
        276 => Some("DERROTAR A MEGA SATAN CON TODOS LOS PERSONAJES BASE"),
        // AB+ Milestones & General
        320 => Some("DERROTAR A HUSH POR PRIMERA VEZ (THE VOID)"),
        321 => Some("COMPLETAR UNA VICTORY LAP Y DERROTAR A THE LAMB"),
        322 => Some("CONSEGUIR UNA RACHA DE 3 VICTORIAS SEGUIDAS"),
        323 => Some("RACHA DE 5 VICTORIAS CON PERSONAJES DISTINTOS"),
        324 => Some("COMPLETAR EL BESTIARIO (ENCONTRAR ENEMIGOS)"),
        325 => Some("PARTICIPAR EN 31 DAILY RUNS"),
        326 => Some("DERROTAR A THE LAMB EN MENOS DE 20 MINUTOS"),
        327 => Some("DERROTAR A THE LAMB SIN RECOGER CORAZONES, MONEDAS NI BOMBAS"),
        328 => Some("REINICIAR LA PARTIDA 7 VECES SEGUIDAS (TECLA R)"),
        329 => Some("COMPLETAR UN CAPITULO CON SOLO MEDIO CORAZON"),
        330 => Some("CONSEGUIR 50 O MAS OBJETOS EN UNA SOLA RUN"),
        336 => Some("GANAR 5 DAILY RUNS SEGUIDAS"),
        337 => Some("COMPLETAR 3 VICTORY LAPS SEGUIDAS"),
        338 => Some("DERROTAR A DELIRIUM POR PRIMERA VEZ"),
        339 => Some("COMPLETAR 100% DE AFTERBIRTH+"),
        340 => Some("DERROTAR A MEGA SATAN POR PRIMERA VEZ"),
        341 => Some("DONAR 500 MONEDAS EN LA MAQUINA DE MODO GREED"),
        342 => Some("DERROTAR A MOM'S HEART 11 VECES"),
        343 => Some("DERROTAR A MOM'S HEART 16 VECES"),
        344 => Some("DERROTAR A MOM'S HEART 21 VECES"),
        345 => Some("DERROTAR A MOM'S HEART 30 VECES"),
        346 => Some("COMPLETAR THE CHEST CON 3 PERSONAJES DISTINTOS"),
        347 => Some("COMPLETAR THE CHEST CON 6 PERSONAJES DISTINTOS"),
        348 => Some("DERROTAR A THE LAMB POR PRIMERA VEZ"),
        // Booster Packs #1 - #5
        349 => Some("DERROTAR A 20 PORTALES (VOID PORTALS)"),
        350 => Some("DESTRUIR 500 ROCAS EN TOTAL"),
        351 => Some("COMPLETAR CAPITULO 1 SIN RECIBIR DANO"),
        352 => Some("TRANSFORMARSE EN BEELZEBUB"),
        353 => Some("DESTRUIR 5 ARCOIRIS (RAINBOW POOPS)"),
        354 => Some("GANAR 7 DAILY RUNS EN TOTAL"),
        355 => Some("RECOGER 5 FAMILIARES DE BEBE EN UNA RUN"),
        356 => Some("DERROTAR A LITTLE HORN 20 VECES"),
        357 => Some("DERROTAR A DELIRIUM POR PRIMERA VEZ"),
        358 => Some("RECARGAR TU OBJETO ACTIVO 20 VECES"),
        359 => Some("DORMIR EN UNA CAMA EN UNA RUN"),
        360 => Some("COMPLETAR 2 VICTORY LAPS SEGUIDAS"),
        361 => Some("AUMENTAR TU TAMANO 5 VECES EN UNA RUN"),
        362 => Some("USAR 20 CARTAS O RUNAS EN TOTAL"),
        363 => Some("ANADIR BROKEN WATCH Y STOP WATCH A TU COLECCION"),
        364 => Some("COMPRAR 50 OBJETOS EN TIENDAS O PACTOS"),
        365 => Some("COMPLETAR CAPITULO 2 SIN RECIBIR DANO"),
        366 => Some("USAR PANDORA'S BOX EN DARK ROOM"),
        367 => Some("RECOGER 2 OBJETOS DE BATERIA EN UNA RUN"),
        368 => Some("COMPLETAR CAPITULO 3 SIN RECIBIR DANO"),
        369 => Some("RECOGER 2 OBJETOS DE TECNOLOGIA EN UNA RUN"),
        370 => Some("CONSEGUIR KEY PIECE 1 Y 2 DE LOS ANGELES"),
        371 => Some("ABRIR 20 COFRES DORADOS"),
        372 => Some("DERROTAR A LOS 5 JINETES DEL APOCALIPSIS"),
        373 => Some("DERROTAR A UN ANGEL EN SALA DEL ANGEL"),
        374 => Some("USAR 5 PILDORAS EN UNA RUN"),
        375 => Some("EXPLOTAR 50 PUERTAS O PAREDES SECRETAS"),
        376 => Some("TOMAR 25 PACTOS CON EL DIABLO"),
        377 => Some("RECOGER BLOOD CLOT 10 VECES EN TOTAL"),
        378 => Some("RECOGER 10 OBJETOS DE LAGRIMAS"),
        379 => Some("ENTRAR A TODAS LAS TIENDAS HASTA DEPTHS II EN UNA RUN"),
        380 => Some("TOMAR 25 OBJETOS EN SALAS DEL ANGEL"),
        381 => Some("RECOGER 2 OBJETOS DE BATERIA EN UNA RUN"),
        382 => Some("RECOGER RUBBER CEMENT 5 VECES EN TOTAL"),
        383 => Some("TOMAR 50 PACTOS CON EL DIABLO"),
        384 => Some("MORIR POR TU PROPIA EXPLOSION DE IPECAC O HORF"),
        385 => Some("DORMIR EN 10 CAMAS EN TOTAL"),
        386 => Some("USAR 5 PILDORAS GULP! EN UNA SOLA RUN"),
        387 => Some("CREAR 3 FAMILIARES ENCANTO EN UNA RUN"),
        388 => Some("TENER 20 MOSCAS AZULES AL MISMO TIEMPO"),
        389 => Some("USAR CARTA THE MAGICIAN O TELEPATHY FOR DUMMIES"),
        390 => Some("EXPLOTAR SALA INICIAL EN 1 MIN, LLEVAR SHOVEL A DARK ROOM"),
        391 => Some("DESBLOQUEAR A THE FORGOTTEN"),
        // Repentance General & Milestones
        404 => Some("DERROTAR A MOM'S HEART EN HARD CON LAZARUS SIN PERDER VIDA"),
        405 => Some("DERROTAR A MOTHER (CORPSE) POR PRIMERA VEZ"),
        406 => Some("RECOGER 3 OBJETOS DE ASTROLOGIA EN UNA SOLA RUN"),
        407 => Some("DERROTAR A HUSH 3 VECES (RUTA ALTERNA)"),
        408 => Some("DESTRUIR LA SIRENA / DERROTAR A THE SIREN"),
        409 => Some("DERROTAR A BABY PLUM 10 VECES"),
        410 => Some("DEJAR ESCAPAR A BABY PLUM SIN ATACARLA"),
        411 => Some("ENTRAR A THE CORPSE POR PRIMERA VEZ"),
        412 => Some("DERROTAR A TODOS LOS JEFES DE DOWNPOUR"),
        413 => Some("DERROTAR A TODOS LOS JEFES DE MINES"),
        414 => Some("DERROTAR A TODOS LOS JEFES DE MAUSOLEUM"),
        415 => Some("ABRIR EL COFRE DE MOM EN HOME POR PRIMERA VEZ"),
        523 => Some("DONAR A BATTERY BUMS HASTA QUE PAGUEN"),
        545 => Some("MATAR 10 BATTERY BUMS"),
        546 => Some("DERROTAR A HORNFEL ANTES DE QUE ESCAPE"),
        547 => Some("TODAS LAS MARCAS EN HARD CON LOS 17 PERSONAJES NORMALES"),
        582 => Some("GASTAR 40 O MAS MONEDAS EN UNA SOLA TIENDA"),
        583 => Some("TENER 99 MONEDAS Y GASTARLAS TODAS EN LA MISMA RUN"),
        635 => Some("DERROTAR A MOTHER POR PRIMERA VEZ (PUERTA DE HOME)"),
        636 => Some("TODAS LAS MARCAS EN HARD CON LOS 34 PERSONAJES"),
        637 => Some("COMPLETAR 100% DE REPENTANCE (LOGROS, OBJETOS Y BESTIARIO)"),
        // Repentance+ Online
        638 => Some("JUGAR UNA PARTIDA ONLINE EN REPENTANCE+"),
        639 => Some("GANAR UNA PARTIDA ONLINE EN REPENTANCE+"),
        640 => Some("GANAR UNA DAILY RUN ONLINE EN REPENTANCE+"),
        641 => Some("DERROTAR A MOM POR PRIMERA VEZ (DESCRIPCION DE OBJETOS)"),
        _ => None,
    };

    if let Some(s) = specific {
        return s.to_string();
    }

    // Fallback to XML hint or Steam desc if present and informative
    if let Some(h) = meta.achievement_xml_hints.get(&id) {
        if !h.is_empty() {
            return h.to_uppercase();
        }
    }
    if let Some(m) = meta.achievements.get(&id) {
        let d = m.desc.trim();
        if !d.is_empty()
            && d != "???"
            && !d.eq_ignore_ascii_case("Unlocked a new item.")
            && !d.eq_ignore_ascii_case("Unlocked a new character.")
        {
            return d.to_uppercase();
        }
    }
    format!("DESBLOQUEAR EL SECRETO #{id}")
}

/// If playable character `char_id` (`0..=33`) is still locked in `save`, returns how to unlock it.
pub fn character_locked_hint(char_id: usize, save: &SaveData, meta: &GameMetadata) -> Option<String> {
    let aid = character_unlock_ach_id(char_id)?;
    if aid > save.total_achievements || save.unlocked_achievements.contains(&aid) {
        return None;
    }
    Some(achievement_how_to_unlock(aid, meta))
}

/// Returns `(status_line, how_to_get_line)` for an uncollected item in `Stuff I Found`.
pub fn item_how_to_get(
    item_id: usize,
    save: &SaveData,
    meta: &GameMetadata,
) -> (String, String) {
    if let Some(&aid) = meta.collectible_achievements.get(&item_id) {
        let guide = achievement_how_to_unlock(aid, meta);
        if save.unlocked_achievements.contains(&aid) {
            (
                "YA DESBLOQUEADO - FALTA RECOGERLO EN PARTIDA".to_string(),
                format!("ORIGEN: {guide}"),
            )
        } else {
            (
                format!("BLOQUEADO (SECRETO #{aid}) - COMO CONSEGUIRLO:"),
                guide,
            )
        }
    } else {
        (
            "DISPONIBLE DESDE EL INICIO - FALTA RECOGERLO".to_string(),
            "ENCUENTRALO EN SALA DE TESORO, TIENDA, JEFE O PACTO".to_string(),
        )
    }
}

/// Resolved guide info for one Challenge (`1..=44`) on the Challenges screen.
#[derive(Debug, Clone)]
pub struct ChallengeGuideInfo {
    pub is_locked: bool,
    pub missing_unlock_text: String,
    pub goal_boss: String,
    pub reward_name: String,
}

pub fn challenge_guide(
    challenge_id: usize,
    save: &SaveData,
    meta: &GameMetadata,
) -> ChallengeGuideInfo {
    let reward_name = challenge_reward_ach_id(challenge_id)
        .and_then(|aid| meta.achievements.get(&aid).map(|a| a.name.to_uppercase()))
        .unwrap_or_else(|| "RECOMPENSA".into());

    let Some(cm) = meta.challenge_details.get(&challenge_id) else {
        return ChallengeGuideInfo {
            is_locked: false,
            missing_unlock_text: String::new(),
            goal_boss: "COMPLETAR DESAFIO".into(),
            reward_name,
        };
    };

    let goal_boss = if cm.mega_satan {
        "MEGA SATAN".into()
    } else if cm.secret_path {
        "MOTHER (CORPSE)".into()
    } else {
        match cm.end_stage {
            6 => "MOM".into(),
            8 => "MOM'S HEART / IT LIVES".into(),
            10 => {
                if cm.alt_path {
                    "ISAAC (CATHEDRAL)".into()
                } else {
                    "SATAN (SHEOL)".into()
                }
            }
            11 => {
                if cm.alt_path {
                    "??? (THE CHEST)".into()
                } else {
                    "THE LAMB (DARK ROOM)".into()
                }
            }
            _ => "JEFE FINAL".into(),
        }
    };

    let missing_reqs: Vec<String> = cm
        .required_achs
        .iter()
        .filter(|&&aid| aid <= save.total_achievements && !save.unlocked_achievements.contains(&aid))
        .map(|&aid| {
            let nm = meta
                .achievements
                .get(&aid)
                .map(|a| a.name.to_uppercase())
                .unwrap_or_else(|| format!("#{aid}"));
            let how = achievement_how_to_unlock(aid, meta);
            format!("{nm}: {how}")
        })
        .collect();

    let is_locked = !missing_reqs.is_empty();
    let missing_unlock_text = missing_reqs.first().cloned().unwrap_or_default();

    ChallengeGuideInfo {
        is_locked,
        missing_unlock_text,
        goal_boss,
        reward_name,
    }
}

/// Concise Spanish location/unlock guide for an unencountered Bestiary monster or boss.
pub fn bestiary_how_to_find(entity_type: u32, variant: u32, is_boss: bool, name: &str) -> String {
    let up = name.to_uppercase();
    // Exact well-known special/endgame bosses first
    if up.contains("DELIRIUM") {
        return "JEFE DE THE VOID (TRAS DERROTAR A HUSH)".into();
    }
    if up.contains("BEAST") || up.contains("DOGMA") || up.contains("ULTRA ") && is_boss {
        if up.contains("GREED") {
            return "JEFE FINAL DE MODO GREED / GREEDIER".into();
        }
        return "JEFE FINAL DE HOME (RUTA DE ASCENSO)".into();
    }
    if up.contains("MOTHER") || up.contains("ROT") || up.contains("SCOURGE") || up.contains("CHIMERA") {
        return "RUTA ALTERNA: THE CORPSE (TRAS HUSH 3 VECES)".into();
    }
    if up.contains("HUSH") {
        return "BLUE WOMB (VENCER A MOM'S HEART EN 30 MIN)".into();
    }
    if up.contains("MEGA SATAN") {
        return "PUERTA DORADA EN CHEST / DARK ROOM (2 KEY PIECES)".into();
    }
    if up.contains("THE LAMB") {
        return "JEFE FINAL DE DARK ROOM (CON THE NEGATIVE)".into();
    }
    if up == "???" || up.contains("BLUE BABY") {
        return "JEFE FINAL DE THE CHEST (CON THE POLAROID)".into();
    }
    if up.contains("SATAN") {
        return "JEFE FINAL DE SHEOL (TRAS MOM'S HEART)".into();
    }
    if up == "ISAAC" {
        return "JEFE FINAL DE CATHEDRAL (TRAS MOM'S HEART)".into();
    }
    if up.contains("KRAMPUS") {
        return "SALA DEL DIABLO (TRAS TOMAR 20 PACTOS)".into();
    }
    if up.contains("URIEL") || up.contains("GABRIEL") {
        return "EXPLOTAR ESTATUA EN SALA DEL ANGEL".into();
    }
    if up.contains("IT LIVES") {
        return "WOMB II (TRAS DERROTAR A MOM'S HEART 11 VECES)".into();
    }
    if up.contains("MOM'S HEART") {
        return "JEFE FINAL DE WOMB II".into();
    }
    if up == "MOM" {
        return "JEFE FINAL DE DEPTHS II".into();
    }
    if up.contains("STEVEN") {
        return "BASEMENT (DESBLOQUEADO TRAS 40 BASEMENTS)".into();
    }
    if up.contains("C.H.A.D") {
        return "CAVES (DESBLOQUEADO TRAS 30 CAVES)".into();
    }
    if up.contains("GISH") {
        return "DEPTHS (DESBLOQUEADO TRAS 20 DEPTHS)".into();
    }
    if up.contains("CONQUEST") {
        return "WOMB (TRAS TOMAR 10 OBJETOS DE SALA DEL ANGEL)".into();
    }
    if up.contains("FAMINE") || up.contains("PESTILENCE") || up.contains("WAR") || up.contains("DEATH") || up.contains("HEADLESS") {
        return "JINETE DEL APOCALIPSIS (APARECE TRAS VENCER A MOM)".into();
    }
    if up.contains("BUMB") || up.contains("GREED") {
        return "TIENDAS, SALAS SECRETAS O MODO GREED".into();
    }
    if up.contains("LUST") || up.contains("WRATH") || up.contains("GLUTTONY") || up.contains("ENVY") || up.contains("SLOTH") || up.contains("PRIDE") {
        return "MINIBOSS EN SALAS DE PECADO (CUALQUIER PISO)".into();
    }

    // Repentance entity ID ranges (`800..=960` are Repentance Alt-Path & Ascent monsters/bosses!)
    if entity_type >= 800 {
        if is_boss {
            return match entity_type {
                900..=919 => "JEFE DE RUTA ALTERNA (DOWNPOUR / MINES / MAUSOLEUM)".into(),
                920..=960 => "JEFE DE CORPSE O HOME (RUTA ALTERNA)".into(),
                _ => "JEFE DE RUTA ALTERNA DE REPENTANCE".into(),
            };
        }
        return match entity_type {
            800..=845 => "ENEMIGO DE DOWNPOUR / DROSS (RUTA ALTERNA)".into(),
            846..=885 => "ENEMIGO DE MINES / ASHPIT (RUTA ALTERNA)".into(),
            886..=915 => "ENEMIGO DE MAUSOLEUM / GEHENNA (RUTA ALTERNA)".into(),
            _ => "ENEMIGO DE CORPSE O ASCENSO A HOME (REPENTANCE)".into(),
        };
    }

    if entity_type >= 400 {
        if is_boss {
            return "JEFE DE PISOS AVANZADOS O AFTERBIRTH+".into();
        }
        return "ENEMIGO DE PISOS AVANZADOS / THE VOID / GREED".into();
    }

    if is_boss {
        match entity_type {
            19 | 20 | 62 | 67 | 79 | 100 | 266 | 267 => "JEFE DE BASEMENT / CELLAR".into(),
            28 | 36 | 69 | 71 | 97 | 99 | 268 | 269 => "JEFE DE CAVES / CATACOMBS".into(),
            43 | 68 | 74 | 101 | 260 | 261 | 262 => "JEFE DE DEPTHS / NECROPOLIS".into(),
            _ => "JEFE DE WOMB / CATHEDRAL / SHEOL / CHEST".into(),
        }
    } else {
        let _ = variant;
        match entity_type {
            10..=42 => "APARECE EN BASEMENT / CAVES (PISOS INICIALES)".into(),
            43..=99 => "APARECE EN CAVES / DEPTHS (PISOS MEDIOS)".into(),
            100..=259 => "APARECE EN DEPTHS / WOMB / SHEOL / CATHEDRAL".into(),
            _ => "APARECE EN PISOS ALTERNOS, WOMB, CHEST O DARK ROOM".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::load_game_metadata;

    #[test]
    fn test_every_achievement_has_non_empty_guide() {
        let meta = load_game_metadata();
        for id in 1..=641 {
            let g = achievement_how_to_unlock(id, &meta);
            assert!(!g.is_empty(), "empty guide for achievement #{id}");
            assert_ne!(g, "???", "placeholder ??? for achievement #{id}");
        }
    }
}
