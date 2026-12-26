//! Auto-discovery of Binding of Isaac save files across Linux/Steam/Proton paths
//! and persistent user configuration (~/.config/isaac-save-viewer/config.json).

#[cfg(not(target_arch = "wasm32"))]
use crate::metadata::{extra_steam_libraries, steam_root_candidates};
#[cfg(not(target_arch = "wasm32"))]
use crate::parser::parse_save_file;
use crate::parser::{Edition, SaveData};
use regex::Regex;
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

fn default_ollama_url() -> String {
    "http://127.0.0.1:11434".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub selected_save: String,
    #[serde(default)]
    pub custom_paths: Vec<String>,
    #[serde(default)]
    pub show_backups: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_ollama_url")]
    pub ollama_url: String,
    #[serde(default)]
    pub ollama_model: String,
    #[serde(default)]
    pub onboarding_done: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            selected_save: String::new(),
            custom_paths: Vec::new(),
            show_backups: false,
            always_on_top: false,
            ollama_url: default_ollama_url(),
            ollama_model: String::new(),
            onboarding_done: false,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DiscoveredSave {
    pub path: PathBuf,
    pub filename: String,
    pub edition: Edition,
    pub slot: Option<u32>,
    pub source: &'static str,
    pub is_backup: bool,
    pub mtime: i64,
    pub unlocked_count: usize,
    pub total_achievements: usize,
    pub marks_hard: usize,
}

#[allow(dead_code)]
pub fn extract_slot(name: &str) -> Option<u32> {
    let re = Regex::new(r"(?i)persistentgamedata(\d+)\.dat$").ok()?;
    re.captures(name)?.get(1)?.as_str().parse::<u32>().ok()
}

#[allow(dead_code)]
pub fn discovered_from_save(
    parsed: &SaveData,
    path: PathBuf,
    source: &'static str,
) -> DiscoveredSave {
    let filename = parsed.filename.clone();
    DiscoveredSave {
        slot: extract_slot(&filename),
        source,
        path,
        filename,
        edition: parsed.edition,
        is_backup: false,
        mtime: parsed.mtime,
        unlocked_count: parsed.unlocked_achievements.len(),
        total_achievements: parsed.total_achievements,
        marks_hard: parsed.total_marks_hard,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_config() -> AppConfig {
    let mut cfg = crate::web_bridge::storage_get("isaac_save_viewer_config_v1")
        .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
        .unwrap_or_default();
    cfg.onboarding_done = true;
    cfg
}

#[cfg(target_arch = "wasm32")]
pub fn save_config(cfg: &AppConfig) {
    if let Ok(json) = serde_json::to_string(cfg) {
        crate::web_bridge::storage_set("isaac_save_viewer_config_v1", &json);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn discover_saves(_custom_paths: &[String], _include_backups: bool) -> Vec<DiscoveredSave> {
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("isaac-save-viewer/config.json")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_config() -> AppConfig {
    let p = config_path();
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_config(cfg: &AppConfig) {
    let p = config_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let tmp = p.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(tmp, p);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn is_save_filename(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("persistentgamedata") && low.ends_with(".dat")
}

#[cfg(not(target_arch = "wasm32"))]
fn is_backup_path(path: &Path) -> bool {
    let low = path.to_string_lossy().to_lowercase();
    if low.contains("save_backups") {
        return true;
    }
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        if name.len() > 9
            && name.as_bytes()[8] == b'.'
            && name.as_bytes()[..8].iter().all(|b| b.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn classify_source(path: &Path) -> &'static str {
    let low = path.to_string_lossy().replace('\\', "/").to_lowercase();
    if low.contains("/userdata/") && low.contains("/250900/remote/") {
        return "Steam Cloud";
    }
    if low.contains("/compatdata/250900/") {
        return if is_backup_path(path) {
            "Proton Backup"
        } else {
            "Proton Local"
        };
    }
    if low.contains("/documents/my games/binding of isaac") {
        return if is_backup_path(path) {
            "Windows Backup"
        } else {
            "Windows Local"
        };
    }
    if low.contains("/.local/share/binding of isaac") {
        return if is_backup_path(path) {
            "Linux Backup"
        } else {
            "Linux Local"
        };
    }
    "Personalizado"
}

#[cfg(not(target_arch = "wasm32"))]
fn collect_matching_files(dir: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if !is_save_filename(name) {
            continue;
        }
        let real = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if seen.insert(real) {
            out.push(p);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn discover_saves(custom_paths: &[String], include_backups: bool) -> Vec<DiscoveredSave> {
    let mut seen_real: HashSet<PathBuf> = HashSet::new();
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut steam_libs: HashSet<PathBuf> = HashSet::new();

    // 1. Steam Cloud remote + library discovery
    for root in steam_root_candidates() {
        if !root.is_dir() {
            continue;
        }
        if let Ok(users) = fs::read_dir(root.join("userdata")) {
            for u in users.flatten() {
                let remote = u.path().join("250900/remote");
                if remote.is_dir() {
                    collect_matching_files(&remote, &mut seen_real, &mut candidates);
                }
            }
        }
        if let Ok(c) = fs::canonicalize(&root) {
            steam_libs.insert(c);
        }
        for lib in extra_steam_libraries(&root) {
            if let Ok(c) = fs::canonicalize(&lib) {
                steam_libs.insert(c);
            }
        }
    }

    // 2. Proton compatdata Documents/My Games/Binding of Isaac*
    for lib in steam_libs {
        let my_games = lib.join(
            "steamapps/compatdata/250900/pfx/drive_c/users/steamuser/Documents/My Games",
        );
        if let Ok(rd) = fs::read_dir(&my_games) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("binding of isaac") {
                    collect_matching_files(&p, &mut seen_real, &mut candidates);
                    collect_matching_files(&p.join("save_backups"), &mut seen_real, &mut candidates);
                }
            }
        }
    }

    // 3. Native Linux ~/.local/share/binding of isaac*
    if let Some(home) = dirs::home_dir() {
        let share = home.join(".local/share");
        if let Ok(rd) = fs::read_dir(&share) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("binding of isaac") {
                    collect_matching_files(&p, &mut seen_real, &mut candidates);
                }
            }
        }
    }

    // 3b. Windows Documents/My Games/Binding of Isaac*
    if let Some(docs) = dirs::document_dir() {
        let my_games = docs.join("My Games");
        if let Ok(rd) = fs::read_dir(&my_games) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("binding of isaac") {
                    collect_matching_files(&p, &mut seen_real, &mut candidates);
                    collect_matching_files(&p.join("save_backups"), &mut seen_real, &mut candidates);
                }
            }
        }
    }

    // 4. Custom user paths
    for cp in custom_paths {
        let p = PathBuf::from(cp);
        if p.is_file() {
            let real = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if seen_real.insert(real) {
                candidates.push(p);
            }
        } else if p.is_dir() {
            collect_matching_files(&p, &mut seen_real, &mut candidates);
        }
    }

    let mut results = Vec::new();
    for path in candidates {
        let is_bkp = is_backup_path(&path);
        if is_bkp && !include_backups {
            continue;
        }
        let Ok(parsed) = parse_save_file(&path) else {
            continue;
        };
        let filename = parsed.filename.clone();
        results.push(DiscoveredSave {
            slot: extract_slot(&filename),
            source: classify_source(&path),
            path,
            filename,
            edition: parsed.edition,
            is_backup: is_bkp,
            mtime: parsed.mtime,
            unlocked_count: parsed.unlocked_achievements.len(),
            total_achievements: parsed.total_achievements,
            marks_hard: parsed.total_marks_hard,
        });
    }

    results.sort_by(|a, b| a.is_backup.cmp(&b.is_backup).then_with(|| b.mtime.cmp(&a.mtime)));
    results
}
