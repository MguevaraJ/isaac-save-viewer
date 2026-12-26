//! Room Scanner — 100% Offline Item & Character Advisor (Live `log.txt` + Local EID + Ollama).
//!
//! - Detects your active Binding of Isaac character (all 34 Normal & Tainted characters) from
//!   Repentance+'s live `log.txt` (`Initialized player with Variant 0 and Subtype N`).
//! - Extracts the exact Collectibles (`5.100.<id>`) and Trinkets (`5.350.<id>`) currently in the
//!   room (automatically removing items you already picked up), paired with official 32x32 sprites
//!   and complete External Item Descriptions bullet points.
//! - On click (or automatically for the first item), queries your local Ollama model to decide
//!   whether the item is worth taking (`TOMAR` / `SITUACIONAL` / `EVITAR`) for your specific
//!   character & current build, with clear concrete reasoning.

#[cfg(not(target_arch = "wasm32"))]
use crate::metadata::{extra_steam_libraries, steam_root_candidates};
use crate::metadata::GameMetadata;
use crate::parser::SaveData;
use eframe::egui;
use image::{imageops::FilterType, RgbaImage};
use serde::Deserialize;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::net::{SocketAddr, TcpStream};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::thread;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
use web_time::Instant;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanTriggerMode {
    FullScreen,
    QuickOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemVerdict {
    Take,
    Situational,
    Avoid,
}

impl ItemVerdict {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Take => "TOMAR",
            Self::Situational => "DEPENDE",
            Self::Avoid => "EVITAR",
        }
    }

    fn from_str(raw: &str) -> Self {
        let up = raw.trim().to_uppercase();
        if up.contains("EVIT") || up.contains("NO ") || up == "NO" || up.contains("SKIP") || up.contains("AVOID") {
            Self::Avoid
        } else if up.contains("SITUAC") || up.contains("DEPEND") || up.contains("MAYBE") || up.contains("CONDIC") {
            Self::Situational
        } else {
            Self::Take
        }
    }
}

#[derive(Debug, Clone)]
pub struct ItemAdvice {
    pub verdict: ItemVerdict,
    pub reasoning: String,
    pub extra_bullets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveCharacter {
    /// Portrait ID matching `character_portrait_crop` (0..16 Normal, 17..33 Tainted).
    pub char_id: usize,
    pub tainted: bool,
    pub name: String,
    pub traits: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ScannedItem {
    pub key: String,
    pub name: String,
    pub kind_tag: String,
    pub location: String,
    pub eid_bullets: Vec<String>,
    pub collectible_id: Option<usize>,
    pub trinket_id: Option<usize>,
    pub save_badge: Option<String>,
    pub save_badge_urgent: bool,
    pub stats_line: String,
    pub advice: Option<ItemAdvice>,
    pub evaluating: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct RoomScanResult {
    pub character: Option<ActiveCharacter>,
    pub stage: String,
    pub room_type: String,
    pub recent_build: Vec<String>,
    pub model_used: String,
    pub captured_at: String,
    pub capture_source: String,
    pub elapsed_secs: f32,
    pub items: Vec<ScannedItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogRoomItem {
    Collectible {
        id: usize,
        pos: Option<(f32, f32)>,
        in_shop: bool,
    },
    Trinket {
        id: usize,
        pos: Option<(f32, f32)>,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct IsaacLogContext {
    pub character: Option<ActiveCharacter>,
    pub stage: Option<String>,
    pub room: Option<String>,
    pub room_type_id: Option<u32>,
    pub seed: Option<String>,
    pub recent_items: Vec<String>,
    pub room_items: Vec<LogRoomItem>,
    pub is_live_recent: bool,
}

pub const RECOMMENDED_VISION_MODELS: &[(&str, &str)] = &[
    ("qwen2.5vl:7b", "RECOMENDADO - MAS PRECISO (6 GB)"),
    ("qwen2.5vl:3b", "LIGERO - MAS RAPIDO (3.2 GB)"),
];

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelInstallStatus {
    Idle,
    StartingServer,
    Pulling {
        model: String,
        status_text: String,
        completed: u64,
        total: u64,
    },
    Done {
        model: String,
    },
    Failed {
        message: String,
    },
}

#[allow(dead_code)]
#[derive(Debug)]
pub enum ScanWorkerEvent {
    ModelsListed {
        online: bool,
        models: Vec<String>,
    },
    Captured {
        image: RgbaImage,
        model: String,
    },
    Completed {
        result: RoomScanResult,
        auto_evaluate_first: bool,
    },
    ItemAdviceReady {
        item_key: String,
        char_name: String,
        advice: ItemAdvice,
    },
    ItemAdviceFailed {
        item_key: String,
        error: String,
    },
    Failed {
        message: String,
        hint: String,
    },
    InstallProgress(ModelInstallStatus),
    InstallCompleted {
        model: String,
        models: Vec<String>,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanStatus {
    Idle,
    Capturing,
    Analyzing { model: String, started_at: Instant },
    Ready,
    Error { message: String, hint: String },
}

pub struct RoomScannerState {
    pub status: ScanStatus,
    pub last_image: Option<RgbaImage>,
    pub last_result: Option<RoomScanResult>,
    pub selected_idx: usize,
    pub page: usize,
    pub ollama_installed: bool,
    pub ollama_online: bool,
    pub initial_probe_done: bool,
    pub available_models: Vec<String>,
    pub active_model: String,
    pub global_hotkey_active: bool,
    pub install_status: ModelInstallStatus,
    pub onboarding_model_idx: usize,
    advice_cache: HashMap<(String, String), ItemAdvice>,
    rx_worker: Receiver<ScanWorkerEvent>,
    tx_worker: Sender<ScanWorkerEvent>,
    rx_hotkey: Receiver<ScanTriggerMode>,
}

impl RoomScannerState {
    pub fn new(ctx: egui::Context, ollama_url: String, configured_model: String) -> Self {
        let (tx_worker, rx_worker) = mpsc::channel();
        let (tx_hotkey, rx_hotkey) = mpsc::channel();
        #[cfg(not(target_arch = "wasm32"))]
        let global_hotkey_active = spawn_x11_global_hotkey(tx_hotkey, ctx.clone());
        #[cfg(target_arch = "wasm32")]
        let global_hotkey_active = {
            let _ = tx_hotkey;
            false
        };
        #[cfg(not(target_arch = "wasm32"))]
        let ollama_installed = is_ollama_binary_installed();
        #[cfg(target_arch = "wasm32")]
        let ollama_installed = false;

        let state = Self {
            status: ScanStatus::Idle,
            last_image: None,
            last_result: None,
            selected_idx: 0,
            page: 0,
            ollama_installed,
            ollama_online: false,
            initial_probe_done: false,
            available_models: Vec::new(),
            active_model: configured_model,
            global_hotkey_active,
            install_status: ModelInstallStatus::Idle,
            onboarding_model_idx: 0,
            advice_cache: HashMap::new(),
            rx_worker,
            tx_worker,
            rx_hotkey,
        };
        state.refresh_models(ctx, ollama_url);
        state
    }

    pub fn is_installing(&self) -> bool {
        matches!(
            self.install_status,
            ModelInstallStatus::StartingServer | ModelInstallStatus::Pulling { .. }
        )
    }

    pub fn is_evaluating_any(&self) -> bool {
        self.last_result
            .as_ref()
            .map(|r| r.items.iter().any(|it| it.evaluating))
            .unwrap_or(false)
    }

    pub fn selected_onboarding_model(&self) -> &'static str {
        RECOMMENDED_VISION_MODELS
            .get(self.onboarding_model_idx)
            .unwrap_or(&RECOMMENDED_VISION_MODELS[0])
            .0
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn refresh_models(&self, ctx: egui::Context, ollama_url: String) {
        let tx = self.tx_worker.clone();
        thread::spawn(move || {
            match list_ollama_models(&ollama_url) {
                Ok(models) => {
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: true,
                        models,
                    });
                }
                Err(_) => {
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: false,
                        models: Vec::new(),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub fn refresh_models(&self, ctx: egui::Context, ollama_url: String) {
        let tx = self.tx_worker.clone();
        let url = format!("{}/api/tags", ollama_url.trim_end_matches('/'));
        wasm_bindgen_futures::spawn_local(async move {
            match crate::web_bridge::fetch_json_request("GET", &url, None).await {
                Ok(body) => {
                    let models = serde_json::from_str::<OllamaTagsResp>(&body)
                        .map(|parsed| {
                            parsed
                                .models
                                .into_iter()
                                .filter(|m| {
                                    let mut fams = m
                                        .details
                                        .as_ref()
                                        .map(|d| d.families.clone())
                                        .unwrap_or_default();
                                    if let Some(ref d) = m.details {
                                        if !d.family.is_empty() {
                                            fams.push(d.family.clone());
                                        }
                                    }
                                    is_vision_name_or_family(&m.name, &fams)
                                })
                                .map(|m| m.name)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: true,
                        models,
                    });
                }
                Err(_) => {
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: false,
                        models: Vec::new(),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    pub fn poll_hotkey(&self) -> Option<ScanTriggerMode> {
        let mut fired = None;
        while let Ok(mode) = self.rx_hotkey.try_recv() {
            fired = Some(mode);
        }
        fired
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.status, ScanStatus::Capturing | ScanStatus::Analyzing { .. })
            || self.is_evaluating_any()
    }

    pub fn item_count(&self) -> usize {
        self.last_result.as_ref().map(|r| r.items.len()).unwrap_or(0)
    }

    pub fn cycle_model(&mut self) -> Option<String> {
        if self.available_models.is_empty() {
            return None;
        }
        let pos = self
            .available_models
            .iter()
            .position(|m| m == &self.active_model)
            .map(|i| (i + 1) % self.available_models.len())
            .unwrap_or(0);
        self.active_model = self.available_models[pos].clone();
        Some(self.active_model.clone())
    }

    /// Polls background worker events. Returns `(new_preview_image, newly_installed_model, auto_eval_idx)`.
    pub fn poll_worker(&mut self) -> (Option<RgbaImage>, Option<String>, Option<usize>) {
        let mut new_img: Option<RgbaImage> = None;
        let mut installed_model: Option<String> = None;
        let mut auto_eval: Option<usize> = None;

        while let Ok(ev) = self.rx_worker.try_recv() {
            match ev {
                ScanWorkerEvent::ModelsListed { online, models } => {
                    self.initial_probe_done = true;
                    self.ollama_online = online;
                    self.available_models = models;
                    if self.active_model.is_empty()
                        || !self.available_models.iter().any(|m| m == &self.active_model)
                    {
                        self.active_model =
                            pick_best_vision_model(&self.available_models).unwrap_or_default();
                    }
                }
                ScanWorkerEvent::Captured { image, model } => {
                    self.last_image = Some(image.clone());
                    new_img = Some(image);
                    self.status = ScanStatus::Analyzing {
                        model,
                        started_at: Instant::now(),
                    };
                }
                ScanWorkerEvent::Completed {
                    mut result,
                    auto_evaluate_first,
                } => {
                    // Hydrate cached advices immediately if we already evaluated `(char, item)`!
                    let char_key = result
                        .character
                        .as_ref()
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Isaac".into());
                    for it in &mut result.items {
                        if let Some(cached) = self.advice_cache.get(&(char_key.clone(), it.key.clone())) {
                            it.advice = Some(cached.clone());
                            if it.eid_bullets.is_empty() && !cached.extra_bullets.is_empty() {
                                it.eid_bullets = cached.extra_bullets.clone();
                            }
                        }
                    }
                    let has_items = !result.items.is_empty();
                    self.last_result = Some(result);
                    self.selected_idx = 0;
                    self.page = 0;
                    self.status = ScanStatus::Ready;
                    if auto_evaluate_first && has_items {
                        auto_eval = Some(0);
                    }
                }
                ScanWorkerEvent::ItemAdviceReady {
                    item_key,
                    char_name,
                    advice,
                } => {
                    self.advice_cache
                        .insert((char_name, item_key.clone()), advice.clone());
                    if let Some(ref mut res) = self.last_result {
                        for it in &mut res.items {
                            if it.key == item_key {
                                it.evaluating = false;
                                if it.eid_bullets.is_empty() && !advice.extra_bullets.is_empty() {
                                    it.eid_bullets = advice.extra_bullets.clone();
                                }
                                it.advice = Some(advice.clone());
                            }
                        }
                    }
                }
                ScanWorkerEvent::ItemAdviceFailed { item_key, error } => {
                    if let Some(ref mut res) = self.last_result {
                        for it in &mut res.items {
                            if it.key == item_key {
                                it.evaluating = false;
                                it.advice = Some(ItemAdvice {
                                    verdict: ItemVerdict::Situational,
                                    reasoning: format!(
                                        "No se pudo consultar a Ollama ({error}). Revisa la ficha EID arriba."
                                    ),
                                    extra_bullets: Vec::new(),
                                });
                            }
                        }
                    }
                }
                ScanWorkerEvent::Failed { message, hint } => {
                    self.status = ScanStatus::Error { message, hint };
                }
                ScanWorkerEvent::InstallProgress(st) => {
                    self.install_status = st;
                }
                ScanWorkerEvent::InstallCompleted { model, models } => {
                    self.initial_probe_done = true;
                    self.ollama_online = true;
                    self.available_models = models;
                    self.active_model = model.clone();
                    self.install_status = ModelInstallStatus::Done {
                        model: model.clone(),
                    };
                    if matches!(self.status, ScanStatus::Error { .. }) {
                        self.status = ScanStatus::Idle;
                    }
                    installed_model = Some(model);
                }
            }
        }
        (new_img, installed_model, auto_eval)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_model_install(&mut self, ctx: egui::Context, ollama_url: String, model: String) {
        if self.is_installing() {
            return;
        }
        self.install_status = ModelInstallStatus::StartingServer;
        let tx = self.tx_worker.clone();

        thread::spawn(move || {
            if list_ollama_models(&ollama_url).is_err() {
                if !is_ollama_binary_installed() {
                    let _ = tx.send(ScanWorkerEvent::InstallProgress(
                        ModelInstallStatus::Failed {
                            message: "NO SE ENCONTRO EL BINARIO 'ollama' EN EL SISTEMA. INSTALALO PRIMERO."
                                .into(),
                        },
                    ));
                    ctx.request_repaint();
                    return;
                }
                let _ = Command::new("ollama")
                    .arg("serve")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();

                let mut ready = false;
                for _ in 0..20 {
                    thread::sleep(Duration::from_millis(400));
                    if list_ollama_models(&ollama_url).is_ok() {
                        ready = true;
                        break;
                    }
                }
                if !ready {
                    let _ = tx.send(ScanWorkerEvent::InstallProgress(
                        ModelInstallStatus::Failed {
                            message: "NO SE PUDO INICIAR 'ollama serve' EN 127.0.0.1:11434.".into(),
                        },
                    ));
                    ctx.request_repaint();
                    return;
                }
            }

            let _ = tx.send(ScanWorkerEvent::InstallProgress(
                ModelInstallStatus::Pulling {
                    model: model.clone(),
                    status_text: "CONECTANDO CON OLLAMA...".into(),
                    completed: 0,
                    total: 0,
                },
            ));
            ctx.request_repaint();

            let tx_cb = tx.clone();
            let ctx_cb = ctx.clone();
            let model_cb = model.clone();
            let mut last_ui_emit = Instant::now() - Duration::from_secs(1);

            let pull_res = pull_ollama_model_streaming(
                &ollama_url,
                &model,
                |status_text, completed, total| {
                    if last_ui_emit.elapsed() >= Duration::from_millis(80)
                        || (total > 0 && completed >= total)
                    {
                        last_ui_emit = Instant::now();
                        let _ = tx_cb.send(ScanWorkerEvent::InstallProgress(
                            ModelInstallStatus::Pulling {
                                model: model_cb.clone(),
                                status_text,
                                completed,
                                total,
                            },
                        ));
                        ctx_cb.request_repaint();
                    }
                },
            );

            match pull_res {
                Ok(()) => {
                    let models =
                        list_ollama_models(&ollama_url).unwrap_or_else(|_| vec![model.clone()]);
                    let _ = tx.send(ScanWorkerEvent::InstallCompleted { model, models });
                }
                Err(e) => {
                    let _ = tx.send(ScanWorkerEvent::InstallProgress(
                        ModelInstallStatus::Failed {
                            message: format!("ERROR DESCARGANDO MODELO: {e}"),
                        },
                    ));
                }
            }
            ctx.request_repaint();
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Captures Isaac + extracts exact room items & character immediately (<200ms for live runs!).
    pub fn start_scan(
        &mut self,
        ctx: egui::Context,
        ollama_url: String,
        preferred_model: String,
        image_path: Option<PathBuf>,
        metadata: GameMetadata,
        save: Option<SaveData>,
    ) {
        if matches!(self.status, ScanStatus::Capturing | ScanStatus::Analyzing { .. }) {
            return;
        }
        self.status = ScanStatus::Capturing;
        let tx = self.tx_worker.clone();

        thread::spawn(move || {
            let t0 = Instant::now();
            let is_live_capture = image_path.is_none();

            // 1. Capture game window or load PNG
            let (raw_img, source) = match image_path {
                Some(path) => match image::open(&path) {
                    Ok(im) => (
                        im.to_rgba8(),
                        path.file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("IMAGEN")
                            .to_string(),
                    ),
                    Err(e) => {
                        let _ = tx.send(ScanWorkerEvent::Failed {
                            message: format!("NO SE PUDO ABRIR IMAGEN: {e}"),
                            hint: "SELECCIONA UN PNG VALIDO DEL JUEGO.".into(),
                        });
                        ctx.request_repaint();
                        return;
                    }
                },
                None => match capture_game_screenshot() {
                    Ok(pair) => pair,
                    Err(e) => {
                        let _ = tx.send(ScanWorkerEvent::Failed {
                            message: format!("ERROR AL CAPTURAR PANTALLA: {e}"),
                            hint: "VERIFICA QUE X11 TENGA 'import' O 'spectacle' INSTALADO.".into(),
                        });
                        ctx.request_repaint();
                        return;
                    }
                },
            };

            if let Some(cache_dir) = dirs::cache_dir() {
                let dir = cache_dir.join("isaac-save-viewer");
                let _ = fs::create_dir_all(&dir);
                let _ = raw_img.save(dir.join("last_scan.png"));
            }

            // 2. Refresh Ollama models (non-blocking if live log.txt already gives us exact items!)
            let models_res = list_ollama_models(&ollama_url);
            let (ollama_ok, models) = match models_res {
                Ok(m) => {
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: true,
                        models: m.clone(),
                    });
                    (true, m)
                }
                Err(_) => {
                    let _ = tx.send(ScanWorkerEvent::ModelsListed {
                        online: false,
                        models: Vec::new(),
                    });
                    (false, Vec::new())
                }
            };

            let model = if !preferred_model.is_empty() && models.iter().any(|m| m == &preferred_model)
            {
                preferred_model
            } else {
                pick_best_vision_model(&models).unwrap_or_default()
            };

            let _ = tx.send(ScanWorkerEvent::Captured {
                image: raw_img.clone(),
                model: if model.is_empty() { "LOCAL".into() } else { model.clone() },
            });
            ctx.request_repaint();

            // 3. LIVE CAPTURE: Instant exact Character + Room Items from Repentance+ `log.txt`!
            if is_live_capture {
                let log_ctx = read_isaac_log_context();
                if log_ctx.is_live_recent && (log_ctx.character.is_some() || !log_ctx.room_items.is_empty()) {
                    let items = build_items_from_log(&log_ctx, &metadata, save.as_ref());
                    let result = RoomScanResult {
                        character: log_ctx.character.clone(),
                        stage: log_ctx
                            .stage
                            .clone()
                            .unwrap_or_else(|| "PISO ACTUAL".into()),
                        room_type: log_ctx
                            .room
                            .clone()
                            .unwrap_or_else(|| "SALA ACTUAL".into()),
                        recent_build: log_ctx.recent_items.clone(),
                        model_used: if model.is_empty() {
                            "SIN MODELO".into()
                        } else {
                            model.clone()
                        },
                        captured_at: chrono::Local::now().format("%H:%M:%S").to_string(),
                        capture_source: source,
                        elapsed_secs: t0.elapsed().as_secs_f32(),
                        items,
                    };
                    let _ = tx.send(ScanWorkerEvent::Completed {
                        result,
                        auto_evaluate_first: ollama_ok && !model.is_empty(),
                    });
                    ctx.request_repaint();
                    return;
                }
            }

            // 4. OFFLINE PNG FALLBACK (when opening an arbitrary PNG file with `[A] ABRIR IMG`)
            if !ollama_ok || model.is_empty() {
                let _ = tx.send(ScanWorkerEvent::Failed {
                    message: if !ollama_ok {
                        "OLLAMA LOCAL NO ESTA CORRIENDO".into()
                    } else {
                        "NO HAY MODELO DE VISION EN OLLAMA".into()
                    },
                    hint: "PULSA [I] PARA INSTALAR Y CONFIGURAR QWEN2.5VL AUTOMATICAMENTE.".into(),
                });
                ctx.request_repaint();
                return;
            }

            let Ok(png_bytes) = encode_scaled_png(&raw_img, 1024) else {
                let _ = tx.send(ScanWorkerEvent::Failed {
                    message: "ERROR CODIFICANDO CAPTURA PNG".into(),
                    hint: "INTENTA TOMAR LA CAPTURA DE NUEVO.".into(),
                });
                ctx.request_repaint();
                return;
            };

            match scan_offline_png_items(&ollama_url, &model, &png_bytes, &metadata, save.as_ref(), &source, t0.elapsed().as_secs_f32()) {
                Ok(result) => {
                    let _ = tx.send(ScanWorkerEvent::Completed {
                        result,
                        auto_evaluate_first: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(ScanWorkerEvent::Failed {
                        message: format!("FALLO ANALISIS OLLAMA: {e}"),
                        hint: format!("MODELO USADO: {model}. PULSA [I] PARA INSTALAR QWEN2.5VL."),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Evaluate a specific item on click for the active character (verdict + reasoning via Ollama).
    pub fn evaluate_item_at(
        &mut self,
        abs_idx: usize,
        ctx: egui::Context,
        ollama_url: String,
    ) {
        let Some(ref mut res) = self.last_result else {
            return;
        };
        let Some(it) = res.items.get_mut(abs_idx) else {
            return;
        };
        if it.evaluating || it.advice.is_some() {
            return;
        }
        let char_info = res
            .character
            .clone()
            .unwrap_or_else(|| character_from_subtype(0));

        if let Some(cached) = self.advice_cache.get(&(char_info.name.clone(), it.key.clone())) {
            it.advice = Some(cached.clone());
            return;
        }

        let model = if !self.active_model.is_empty() {
            self.active_model.clone()
        } else if let Some(best) = pick_best_vision_model(&self.available_models) {
            best
        } else {
            it.advice = Some(ItemAdvice {
                verdict: ItemVerdict::Situational,
                reasoning: "Instala un modelo local con [I] para recibir el veredicto personalizado para tu personaje.".into(),
                extra_bullets: Vec::new(),
            });
            return;
        };

        it.evaluating = true;
        let item_clone = it.clone();
        let build = res.recent_build.clone();
        let stage = res.stage.clone();
        let room_type = res.room_type.clone();
        let img_opt = self.last_image.clone();
        let tx = self.tx_worker.clone();

        thread::spawn(move || {
            match ask_ollama_item_verdict(
                &ollama_url,
                &model,
                &item_clone,
                &char_info,
                &build,
                &stage,
                &room_type,
                img_opt.as_ref(),
            ) {
                Ok(advice) => {
                    let _ = tx.send(ScanWorkerEvent::ItemAdviceReady {
                        item_key: item_clone.key,
                        char_name: char_info.name,
                        advice,
                    });
                }
                Err(err) => {
                    let _ = tx.send(ScanWorkerEvent::ItemAdviceFailed {
                        item_key: item_clone.key,
                        error: err,
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start_model_install(&mut self, _ctx: egui::Context, _ollama_url: String, _model: String) {
        self.install_status = ModelInstallStatus::Failed {
            message: "EN NAVEGADOR EJECUTA LOCALMENTE: OLLAMA_ORIGINS=* ollama serve".into(),
        };
    }

    #[cfg(target_arch = "wasm32")]
    pub fn scan_from_log_text(
        &mut self,
        ctx: egui::Context,
        log_text: &str,
        source: String,
        metadata: &GameMetadata,
        save: Option<&SaveData>,
    ) {
        let t0 = Instant::now();
        let start = log_text.len().saturating_sub(256 * 1024);
        let tail = &log_text[log_text.ceil_char_boundary(start)..];
        let log_ctx = parse_isaac_log_tail(tail);
        let items = build_items_from_log(&log_ctx, metadata, save);
        let result = RoomScanResult {
            character: log_ctx.character.clone(),
            stage: log_ctx.stage.unwrap_or_else(|| "PISO ACTUAL".into()),
            room_type: log_ctx.room.unwrap_or_else(|| "SALA ACTUAL".into()),
            recent_build: log_ctx.recent_items,
            model_used: if self.active_model.is_empty() {
                "LOG.TXT EID".into()
            } else {
                self.active_model.clone()
            },
            captured_at: chrono::Local::now().format("%H:%M:%S").to_string(),
            capture_source: source,
            elapsed_secs: t0.elapsed().as_secs_f32(),
            items,
        };
        let auto_eval = self.ollama_online && !self.active_model.is_empty();
        let _ = self.tx_worker.send(ScanWorkerEvent::Completed {
            result,
            auto_evaluate_first: auto_eval,
        });
        ctx.request_repaint();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn scan_from_png_bytes(
        &mut self,
        ctx: egui::Context,
        ollama_url: String,
        png_bytes: Vec<u8>,
        source: String,
        metadata: GameMetadata,
        save: Option<SaveData>,
    ) {
        let Ok(dyn_img) = image::load_from_memory(&png_bytes) else {
            self.status = ScanStatus::Error {
                message: "NO SE PUDO LEER LA IMAGEN".into(),
                hint: "SELECCIONA UN PNG VALIDO O UN LOG.TXT DE ISAAC.".into(),
            };
            return;
        };
        let raw_img = dyn_img.to_rgba8();
        let model = if !self.active_model.is_empty() {
            self.active_model.clone()
        } else {
            pick_best_vision_model(&self.available_models).unwrap_or_default()
        };
        let _ = self.tx_worker.send(ScanWorkerEvent::Captured {
            image: raw_img.clone(),
            model: if model.is_empty() { "WEB".into() } else { model.clone() },
        });

        if !self.ollama_online || model.is_empty() {
            self.status = ScanStatus::Error {
                message: "OLLAMA LOCAL NO DETECTADO EN NAVEGADOR".into(),
                hint: "SUBE TU LOG.TXT PARA DETECCION 100% OFFLINE, O INICIA: OLLAMA_ORIGINS=* ollama serve".into(),
            };
            ctx.request_repaint();
            return;
        }

        let Ok(scaled_png) = encode_scaled_png(&raw_img, 1024) else {
            self.status = ScanStatus::Error {
                message: "ERROR CODIFICANDO PNG".into(),
                hint: "INTENTA CON OTRA IMAGEN.".into(),
            };
            return;
        };

        let tx = self.tx_worker.clone();
        let chat_url = format!("{}/api/chat", ollama_url.trim_end_matches('/'));
        let t0 = Instant::now();
        wasm_bindgen_futures::spawn_local(async move {
            let prompt = "Eres un experto de The Binding of Isaac: Repentance+.
Identifica UNICAMENTE el personaje jugable visible y los nombres oficiales en ingles de los items/trinkets claramente visibles (especialmente si aparece texto del mod External Item Descriptions).
Responde EXCLUSIVAMENTE con JSON valido:
{\"character\":\"Nombre del personaje (ej. Azazel, Isaac, The Lost)\",\"stage\":\"Piso\",\"room_type\":\"Tipo de sala\",\"items\":[\"Nombre oficial en ingles\"]}
NO inventes nombres de items si no estas seguro.";

            let payload = serde_json::json!({
                "model": model,
                "stream": false,
                "format": "json",
                "options": { "temperature": 0.1, "num_predict": 300 },
                "messages": [{
                    "role": "user",
                    "content": prompt,
                    "images": [base64_encode(&scaled_png)]
                }]
            });
            let body = serde_json::to_string(&payload).unwrap_or_default();
            match crate::web_bridge::fetch_json_request("POST", &chat_url, Some(&body)).await {
                Ok(resp_body) => {
                    let parsed = serde_json::from_str::<OllamaChatResp>(&resp_body)
                        .ok()
                        .and_then(|p| p.message.map(|m| m.content))
                        .and_then(|c| parse_json_slice::<RawOfflinePngResp>(&c).ok());
                    if let Some(raw) = parsed {
                        let mut items = Vec::new();
                        let mut seen = std::collections::HashSet::new();
                        for nm in raw.items {
                            if let Some(cid) = match_collectible_by_name(&nm, &metadata) {
                                let it = build_collectible_item(cid, "Captura".into(), &metadata, save.as_ref());
                                if seen.insert(it.key.clone()) {
                                    items.push(it);
                                }
                            } else if let Some(tid) = match_trinket_by_name(&nm, &metadata) {
                                let it = build_trinket_item(tid, "Captura".into(), &metadata);
                                if seen.insert(it.key.clone()) {
                                    items.push(it);
                                }
                            }
                        }
                        let result = RoomScanResult {
                            character: character_from_name(&raw.character),
                            stage: if raw.stage.trim().is_empty() { "CAPTURA".into() } else { raw.stage.trim().to_string() },
                            room_type: if raw.room_type.trim().is_empty() { "SALA".into() } else { raw.room_type.trim().to_string() },
                            recent_build: Vec::new(),
                            model_used: model,
                            captured_at: chrono::Local::now().format("%H:%M:%S").to_string(),
                            capture_source: source,
                            elapsed_secs: t0.elapsed().as_secs_f32(),
                            items,
                        };
                        let _ = tx.send(ScanWorkerEvent::Completed {
                            result,
                            auto_evaluate_first: true,
                        });
                    } else {
                        let _ = tx.send(ScanWorkerEvent::Failed {
                            message: "RESPUESTA INVALIDA DE OLLAMA".into(),
                            hint: "INTENTA CON UN MODELO QWEN2.5VL O SUBE LOG.TXT.".into(),
                        });
                    }
                }
                Err(e) => {
                    let _ = tx.send(ScanWorkerEvent::Failed {
                        message: format!("ERROR OLLAMA CORS: {e}"),
                        hint: "EJECUTA: OLLAMA_ORIGINS=* ollama serve".into(),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub fn evaluate_item_at(
        &mut self,
        abs_idx: usize,
        ctx: egui::Context,
        ollama_url: String,
    ) {
        let Some(ref mut res) = self.last_result else {
            return;
        };
        let Some(it) = res.items.get_mut(abs_idx) else {
            return;
        };
        if it.evaluating || it.advice.is_some() {
            return;
        }
        let char_info = res
            .character
            .clone()
            .unwrap_or_else(|| character_from_subtype(0));

        if let Some(cached) = self.advice_cache.get(&(char_info.name.clone(), it.key.clone())) {
            it.advice = Some(cached.clone());
            return;
        }

        let model = if !self.active_model.is_empty() {
            self.active_model.clone()
        } else if let Some(best) = pick_best_vision_model(&self.available_models) {
            best
        } else {
            it.advice = Some(ItemAdvice {
                verdict: ItemVerdict::Situational,
                reasoning: "Ficha EID completa arriba. Para veredicto IA en navegador inicia local Ollama con OLLAMA_ORIGINS=*.".into(),
                extra_bullets: Vec::new(),
            });
            return;
        };

        it.evaluating = true;
        let item_clone = it.clone();
        let build = res.recent_build.clone();
        let stage = res.stage.clone();
        let room_type = res.room_type.clone();
        let tx = self.tx_worker.clone();
        let chat_url = format!("{}/api/chat", ollama_url.trim_end_matches('/'));

        wasm_bindgen_futures::spawn_local(async move {
            let eid_block = if item_clone.eid_bullets.is_empty() {
                "(Sin ficha EID local; incluye en 'effects' los efectos exactos)".to_string()
            } else {
                item_clone
                    .eid_bullets
                    .iter()
                    .take(6)
                    .map(|b| format!("- {b}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let build_str = if build.is_empty() {
                "Desconocida".to_string()
            } else {
                build.join(", ")
            };
            let prompt = format!(
                "Eres un asesor experto de The Binding of Isaac: Repentance+.\n\
                 Personaje actual: {} ({}).\n\
                 Piso/Sala: {} - {}.\n\
                 Build reciente: {}.\n\
                 Item a evaluar: {} ({}).\n\
                 Efectos EID:\n{}\n\n\
                 Responde EXCLUSIVAMENTE en JSON valido y en espanol conciso:\n\
                 {{\"verdict\":\"TOMAR\"|\"SITUACIONAL\"|\"EVITAR\",\"reasoning\":\"1-2 frases concretas para {}\",\"effects\":[]}}",
                char_info.name,
                char_info.traits,
                stage,
                room_type,
                build_str,
                item_clone.name,
                item_clone.kind_tag,
                eid_block,
                char_info.name
            );
            let payload = serde_json::json!({
                "model": model,
                "stream": false,
                "format": "json",
                "options": { "temperature": 0.2, "num_predict": 220 },
                "messages": [{ "role": "user", "content": prompt }]
            });
            let body = serde_json::to_string(&payload).unwrap_or_default();
            match crate::web_bridge::fetch_json_request("POST", &chat_url, Some(&body)).await {
                Ok(resp_body) => {
                    let parsed = serde_json::from_str::<OllamaChatResp>(&resp_body)
                        .ok()
                        .and_then(|p| p.message.map(|m| m.content))
                        .and_then(|c| parse_json_slice::<RawItemAdviceResp>(&c).ok());
                    if let Some(raw) = parsed {
                        let advice = ItemAdvice {
                            verdict: ItemVerdict::from_str(&raw.verdict),
                            reasoning: if raw.reasoning.trim().is_empty() {
                                "Evaluacion completada.".into()
                            } else {
                                raw.reasoning.trim().to_string()
                            },
                            extra_bullets: raw
                                .effects
                                .into_iter()
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect(),
                        };
                        let _ = tx.send(ScanWorkerEvent::ItemAdviceReady {
                            item_key: item_clone.key,
                            char_name: char_info.name,
                            advice,
                        });
                    } else {
                        let _ = tx.send(ScanWorkerEvent::ItemAdviceFailed {
                            item_key: item_clone.key,
                            error: "JSON invalido".into(),
                        });
                    }
                }
                Err(err) => {
                    let _ = tx.send(ScanWorkerEvent::ItemAdviceFailed {
                        item_key: item_clone.key,
                        error: err,
                    });
                }
            }
            ctx.request_repaint();
        });
    }
}

// =============================================================================
// 1. ALL 34 BINDING OF ISAAC CHARACTER PROFILES (`PlayerType` Subtype -> Portrait + Traits)
// =============================================================================
pub fn character_from_subtype(subtype: u32) -> ActiveCharacter {
    let (char_id, tainted, name, traits) = match subtype {
        0 => (0, false, "Isaac", "Equilibrado (3 corazones rojos); con D6 puede rerolear pedestales malos."),
        1 => (1, false, "Magdalene", "Mucha vida roja (4 corazones) y Yum Heart, pero velocidad baja; aprovecha salas de sacrificio y pactos."),
        2 => (2, false, "Cain", "Alta velocidad/dano, solo dispara de un ojo y Lucky Foot convierte pildoras malas en buenas."),
        3 => (3, false, "Judas", "Poco HP inicial (1 corazon rojo) pero alto multiplicador de dano (x1.35) y Book of Belial; prioriza supervivencia y dano."),
        4 => (4, false, "???", "Solo corazones de alma (sin contenedores rojos); items de vida roja solo dan alma o no sirven igual; prioriza generadores de alma y pactos baratos."),
        5 => (5, false, "Eve", "Whore of Babylon activa con <=1 corazon rojo (gran dano y velocidad); evita llenar vida roja en exceso y prioriza corazones de alma."),
        6 => (6, false, "Samson", "Bloody Lust sube dano al recibir dano en el piso; buena sinergia con vida roja y maquinas de sangre."),
        7 => (7, false, "Azazel", "Vuelo y corazones negros con mini-Brimstone de corto alcance; prioriza alcance, dano, velocidad, cadencia y corazones de alma/negros. Modificadores de rango son clave."),
        8 | 11 => (8, false, "Lazarus", "Revive con mas dano y vida reducida; escala fuerte tras revivir; valora dano y supervivencia."),
        9 => (9, false, "Eden", "Stats e items iniciales aleatorios; compensa la estadistica mas debil de tu run actual."),
        10 => (10, false, "The Lost", "Vuelo, lagrimas espectrales, SIN vida (muere en 1 golpe tras Holy Mantle). Items de vida roja o 'al recibir dano' son INUTILES; prioriza dano, defensa, Holy Mantle y pactos gratis."),
        12 => (3, false, "Dark Judas", "Multiplicador de dano x2.0 con corazones negros; fragil al inicio pero escala brutalmente con dano y lagrimas."),
        13 => (11, false, "Lilith", "Dispara mediante Incubus (no dispara directo); excelente sinergia con BFFS!, baterias y familiars; cuidados con items que dependen de lagrimas directas."),
        14 => (12, false, "Keeper", "Vida basada en monedas-corazon (max 3) y disparo triple lento; items que generan monedas, suben cadencia (tears) o dan invencibilidad son prioridad absoluta."),
        15 => (13, false, "Apollyon", "Lleva Void para absorber items malos en stats permanentes; evita tomar pasivos mediocres que conviene mas absorber con Void."),
        16 | 17 => (14, false, "The Forgotten", "Cuerpo de hueso melee + alma con vuelo; altisimo dano cuerpo a cuerpo, sinergias unicas con efectos de impacto y corazones de alma para el alma."),
        18 => (15, false, "Bethany", "No puede tener corazones de alma como vida (se vuelven cargas para Book of Virtues); prioriza buenos objetos activos y vida roja."),
        19 | 20 => (16, false, "Jacob & Esau", "Dos personajes a la vez con hitbox doble; prioriza defensa, tamano pequeno, vuelo y repartir dano/vida equilibradamente."),
        21 => (17, true, "Tainted Isaac", "SOLO puede llevar 8 items pasivos (los nuevos reemplazan); exigencia altisima: toma solo items de alto impacto y evita rellenos."),
        22 => (18, true, "Tainted Magdalene", "Abrazo melee curativo y corazones que drenan rapido; sinergia brutal con items 'al recibir dano', dano de contacto y generacion de corazones."),
        23 => (19, true, "Tainted Cain", "No recoge pedestales normales (se rompen en pickups para Bag of Crafting); solo importan recetas o pickups de alto valor."),
        24 => (20, true, "Tainted Judas", "Solo corazones negros y Dark Arts para atravesar enemigos/balas ganando dano; prioriza dano, velocidad y corazones negros."),
        25 => (21, true, "Tainted ???", "Sin bombas normales (usa cacas especiales) y solo corazones de alma; prioriza dano, cadencia y corazones de alma."),
        26 => (22, true, "Tainted Eve", "Genera coagulos consumiendo vida; excelente sinergia con generacion de corazones y efectos de lagrimas multiplicados por todos los coagulos."),
        27 => (23, true, "Tainted Samson", "Entra en modo Berserk melee al hacer/recibir dano; gran sinergia con dano, velocidad y supervivencia."),
        28 => (24, true, "Tainted Azazel", "Sin vuelo, estornudo que marca enemigos y rayo fino de Brimstone de largo alcance; prioriza dano, cadencia y vuelo."),
        29 | 38 => (25, true, "Tainted Lazarus", "Alterna entre dos formas con inventarios separados; equilibra el reparto de items clave con Flip."),
        30 => (26, true, "Tainted Eden", "Rerolea TODOS tus items al recibir dano; prioriza items de pools fuertes (Angel/Diablo) y evitar dano a toda costa."),
        31 => (27, true, "Tainted Lost", "Sin Holy Mantle permanente (usa Holy Card) y solo items ofensivos ('Better Items'); prioridad maxima a dano explosivo, limpieza instantanea y defensa/cartas."),
        32 => (28, true, "Tainted Lilith", "Ataque latigo con Gello de altisimo dano; escala brutalmente con dano, cadencia y efectos de lagrima."),
        33 => (29, true, "Tainted Keeper", "2 monedas-corazon, disparo cuadruple, enemigos sueltan monedas y TODOS los items cuestan dinero; prioriza supervivencia, imanes/monedas y alto dano."),
        34 => (30, true, "Tainted Apollyon", "Abyss convierte items malos en langostas de dano permanente; solo toma pasivos realmente buenos y absorbe el resto."),
        35 | 40 => (31, true, "Tainted Forgotten", "Lanzas el esqueleto desde el alma con vuelo; excelente sinergia con dano de contacto, orbitales y corazones de alma."),
        36 => (32, true, "Tainted Bethany", "Lemegeton invoca wisps de items (que pueden destruirse) y vida roja reducida; prioriza defensa y corazones rojos/alma para cargas."),
        37 | 39 => (33, true, "Tainted Jacob", "Dark Esau te persigue constantemente (convertirte en The Lost si te toca); prioriza velocidad, vuelo y dano para derretir salas rapido."),
        _ => (0, false, "Isaac", "Personaje estandar equilibrado."),
    };
    ActiveCharacter {
        char_id,
        tainted,
        name: name.to_string(),
        traits: traits.to_string(),
    }
}

pub fn character_from_name(raw_name: &str) -> Option<ActiveCharacter> {
    let q = norm_key(raw_name);
    if q.len() < 3 {
        return None;
    }
    for sub in 0..=40u32 {
        let ch = character_from_subtype(sub);
        if norm_key(&ch.name) == q {
            return Some(ch);
        }
    }
    None
}

// =============================================================================
// 2. X11 GLOBAL HOTKEY LISTENER (`F9` / `Ctrl+Shift+X` & `F8` / `Ctrl+Shift+O`)
// =============================================================================
#[cfg(target_os = "linux")]
#[cfg(not(target_arch = "wasm32"))]
mod x11_hotkey {
    use super::*;
    use std::ffi::c_void;
    use std::os::raw::{c_char, c_int, c_uint, c_ulong};
    use std::ptr;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XKeyEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        root: c_ulong,
        subwindow: c_ulong,
        time: c_ulong,
        x: c_int,
        y: c_int,
        x_root: c_int,
        y_root: c_int,
        state: c_uint,
        keycode: c_uint,
        same_screen: c_int,
    }

    #[repr(C)]
    union XEvent {
        type_: c_int,
        xkey: XKeyEvent,
        pad: [c_ulong; 24],
    }

    const KEY_PRESS: c_int = 2;
    const SHIFT_MASK: c_uint = 1 << 0;
    const LOCK_MASK: c_uint = 1 << 1;
    const CONTROL_MASK: c_uint = 1 << 2;
    const MOD2_MASK: c_uint = 1 << 4;
    const GRAB_MODE_ASYNC: c_int = 1;

    const XK_O: c_ulong = 0x006f;
    const XK_X: c_ulong = 0x0078;
    const XK_F8: c_ulong = 0xffc5;
    const XK_F9: c_ulong = 0xffc6;

    type XErrorHandler = extern "C" fn(*mut c_void, *mut c_void) -> c_int;

    #[link(name = "X11")]
    extern "C" {
        fn XOpenDisplay(display_name: *const c_char) -> *mut c_void;
        fn XDefaultRootWindow(display: *mut c_void) -> c_ulong;
        fn XKeysymToKeycode(display: *mut c_void, keysym: c_ulong) -> u8;
        fn XGrabKey(
            display: *mut c_void,
            keycode: c_int,
            modifiers: c_uint,
            grab_window: c_ulong,
            owner_events: c_int,
            pointer_mode: c_int,
            keyboard_mode: c_int,
        ) -> c_int;
        fn XSync(display: *mut c_void, discard: c_int) -> c_int;
        fn XNextEvent(display: *mut c_void, event_return: *mut XEvent) -> c_int;
        fn XSetErrorHandler(handler: Option<XErrorHandler>) -> Option<XErrorHandler>;
    }

    extern "C" fn ignore_x_error(_dpy: *mut c_void, _err: *mut c_void) -> c_int {
        0
    }

    pub fn spawn(tx: Sender<ScanTriggerMode>, ctx: egui::Context) -> bool {
        if std::env::var_os("DISPLAY").is_none() {
            return false;
        }
        let (ok_tx, ok_rx) = mpsc::channel();
        thread::spawn(move || unsafe {
            XSetErrorHandler(Some(ignore_x_error));
            let dpy = XOpenDisplay(ptr::null());
            if dpy.is_null() {
                let _ = ok_tx.send(false);
                return;
            }
            let root = XDefaultRootWindow(dpy);
            let kc_x = XKeysymToKeycode(dpy, XK_X) as c_int;
            let kc_o = XKeysymToKeycode(dpy, XK_O) as c_int;
            let kc_f8 = XKeysymToKeycode(dpy, XK_F8) as c_int;
            let kc_f9 = XKeysymToKeycode(dpy, XK_F9) as c_int;

            let lock_variants = [0u32, LOCK_MASK, MOD2_MASK, LOCK_MASK | MOD2_MASK];
            for &extra in &lock_variants {
                for kc in [kc_x, kc_o] {
                    if kc != 0 {
                        XGrabKey(
                            dpy,
                            kc,
                            CONTROL_MASK | SHIFT_MASK | extra,
                            root,
                            0,
                            GRAB_MODE_ASYNC,
                            GRAB_MODE_ASYNC,
                        );
                    }
                }
                for kc in [kc_f8, kc_f9] {
                    if kc != 0 {
                        XGrabKey(dpy, kc, extra, root, 0, GRAB_MODE_ASYNC, GRAB_MODE_ASYNC);
                    }
                }
            }
            XSync(dpy, 0);
            let _ = ok_tx.send(kc_x != 0 || kc_o != 0 || kc_f8 != 0 || kc_f9 != 0);

            let mut ev: XEvent = std::mem::zeroed();
            let mut last_fire = Instant::now() - Duration::from_secs(5);
            loop {
                XNextEvent(dpy, &mut ev);
                if ev.type_ == KEY_PRESS {
                    let kc = ev.xkey.keycode as c_int;
                    let mods = ev.xkey.state & !(LOCK_MASK | MOD2_MASK);
                    let cs = CONTROL_MASK | SHIFT_MASK;
                    let mode = if (kc == kc_x && (mods & cs) == cs)
                        || (kc == kc_f9 && (mods & cs) == 0)
                    {
                        Some(ScanTriggerMode::FullScreen)
                    } else if (kc == kc_o && (mods & cs) == cs)
                        || (kc == kc_f8 && (mods & cs) == 0)
                    {
                        Some(ScanTriggerMode::QuickOverlay)
                    } else {
                        None
                    };
                    if let Some(m) = mode {
                        if last_fire.elapsed() > Duration::from_millis(700) {
                            last_fire = Instant::now();
                            let _ = tx.send(m);
                            ctx.request_repaint();
                        }
                    }
                }
            }
        });
        ok_rx.recv_timeout(Duration::from_millis(300)).unwrap_or(false)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_x11_global_hotkey(tx: Sender<ScanTriggerMode>, ctx: egui::Context) -> bool {
    #[cfg(target_os = "linux")]
    {
        x11_hotkey::spawn(tx, ctx)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (tx, ctx);
        false
    }
}

// =============================================================================
// 3. SMART SCREENSHOT CAPTURE (Isaac Window Priority -> Active/Root Screen)
// =============================================================================
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
fn find_isaac_window_id() -> Option<(String, String)> {
    let out = Command::new("xdotool")
        .args(["search", "--onlyvisible", "--name", "Binding of Isaac"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for wid in stdout.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let name = Command::new("xdotool")
            .args(["getwindowname", wid])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        if name.to_lowercase().contains("save viewer") {
            continue;
        }
        return Some((wid.to_string(), if name.is_empty() { "ISAAC".into() } else { name }));
    }
    None
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
fn capture_with_import(window_target: &str) -> Result<RgbaImage, String> {
    let out = Command::new("import")
        .args(["-silent", "-window", window_target, "png:-"])
        .output()
        .map_err(|e| format!("import error: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    image::load_from_memory(&out.stdout)
        .map(|im| im.to_rgba8())
        .map_err(|e| format!("decode png: {e}"))
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
fn capture_with_spectacle(fullscreen: bool) -> Result<RgbaImage, String> {
    let tmp = std::env::temp_dir().join("isaac_save_viewer_capture.png");
    let _ = fs::remove_file(&tmp);
    let mut cmd = Command::new("spectacle");
    cmd.args(["-b", "-n"]);
    if fullscreen {
        cmd.arg("-f");
    } else {
        cmd.arg("-a");
    }
    cmd.arg("-o").arg(&tmp);
    let status = cmd.status().map_err(|e| format!("spectacle error: {e}"))?;
    if !status.success() || !tmp.is_file() {
        return Err("spectacle fallo al capturar".into());
    }
    let img = image::open(&tmp)
        .map(|im| im.to_rgba8())
        .map_err(|e| format!("leer captura: {e}"))?;
    let _ = fs::remove_file(&tmp);
    Ok(img)
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
pub fn capture_game_screenshot() -> Result<(RgbaImage, String), String> {
    let tmp = std::env::temp_dir().join("isaac_save_viewer_capture.png");
    let _ = fs::remove_file(&tmp);
    let ps_path = tmp.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; \
         $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; \
         $g=[System.Drawing.Graphics]::FromImage($bmp); \
         $g.CopyFromScreen($b.Left,$b.Top,0,0,$bmp.Size); \
         $bmp.Save('{ps_path}',[System.Drawing.Imaging.ImageFormat]::Png); \
         $g.Dispose(); $bmp.Dispose()"
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .status()
        .map_err(|e| format!("powershell error: {e}"))?;
    if !status.success() || !tmp.is_file() {
        return Err("NO SE PUDO CAPTURAR PANTALLA EN WINDOWS".into());
    }
    let img = image::open(&tmp)
        .map(|im| im.to_rgba8())
        .map_err(|e| format!("leer captura: {e}"))?;
    let _ = fs::remove_file(&tmp);
    Ok((img, "PANTALLA (WINDOWS)".into()))
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
pub fn capture_game_screenshot() -> Result<(RgbaImage, String), String> {
    if let Some((wid, wname)) = find_isaac_window_id() {
        if let Ok(img) = capture_with_import(&wid) {
            if img.width() >= 160 && img.height() >= 90 {
                return Ok((img, wname));
            }
        }
    }
    if let Ok(img) = capture_with_import("root") {
        if img.width() >= 160 && img.height() >= 90 {
            return Ok((img, "PANTALLA COMPLETA".into()));
        }
    }
    if let Ok(img) = capture_with_spectacle(true) {
        return Ok((img, "PANTALLA (SPECTACLE)".into()));
    }
    Err("NO SE PUDO CAPTURAR (USA X11 CON 'import' O 'spectacle')".into())
}

fn encode_scaled_png(img: &RgbaImage, max_w: u32) -> Result<Vec<u8>, String> {
    let resized = if img.width() > max_w {
        let new_h = ((img.height() as f32 * (max_w as f32 / img.width() as f32)).round() as u32)
            .max(1);
        image::imageops::resize(img, max_w, new_h, FilterType::Triangle)
    } else {
        img.clone()
    };
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(resized)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}

// =============================================================================
// 4. LIVE `log.txt` CHARACTER + ROOM ITEMS READER
// =============================================================================
#[cfg(not(target_arch = "wasm32"))]
fn find_isaac_log_path() -> Option<PathBuf> {
    let subpaths = [
        "steamapps/compatdata/250900/pfx/drive_c/users/steamuser/Documents/My Games/Binding of Isaac Repentance+/log.txt",
        "steamapps/compatdata/250900/pfx/drive_c/users/steamuser/Documents/My Games/Binding of Isaac Repentance/log.txt",
    ];
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let mut check = |p: PathBuf| {
        if let Ok(md) = fs::metadata(&p) {
            if let Ok(mt) = md.modified() {
                if best.as_ref().map(|(bt, _)| mt > *bt).unwrap_or(true) {
                    best = Some((mt, p));
                }
            }
        }
    };
    for root in steam_root_candidates() {
        for sp in &subpaths {
            check(root.join(sp));
        }
        for lib in extra_steam_libraries(&root) {
            for sp in &subpaths {
                check(lib.join(sp));
            }
        }
    }
    if let Some(docs) = dirs::document_dir() {
        check(docs.join("My Games/Binding of Isaac Repentance+/log.txt"));
        check(docs.join("My Games/Binding of Isaac Repentance/log.txt"));
    }
    if let Some(home) = dirs::home_dir() {
        check(home.join(".local/share/binding of isaac repentance+/log.txt"));
        check(home.join(".local/share/binding of isaac repentance/log.txt"));
    }
    best.map(|(_, p)| p)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_isaac_log_context() -> IsaacLogContext {
    let Some(path) = find_isaac_log_path() else {
        return IsaacLogContext::default();
    };
    let is_recent = fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mt| mt.elapsed().ok())
        .map(|d| d <= Duration::from_secs(45 * 60))
        .unwrap_or(false);
    let Ok(bytes) = fs::read(&path) else {
        return IsaacLogContext::default();
    };
    // Read up to 256 KB from tail so we always capture `Initialized player with Variant 0 and Subtype N`!
    let start = bytes.len().saturating_sub(256 * 1024);
    let text = String::from_utf8_lossy(&bytes[start..]);
    let mut ctx = parse_isaac_log_tail(&text);
    ctx.is_live_recent = is_recent;
    ctx
}

fn stage_code_name(stage: u32, stype: u32) -> String {
    match (stage, stype) {
        (1, 0) => "Basement I".into(),
        (1, 1) => "Cellar I".into(),
        (1, 2) => "Burning Basement I".into(),
        (1, 4) => "Downpour I".into(),
        (1, 5) => "Dross I".into(),
        (2, 0) => "Basement II".into(),
        (2, 1) => "Cellar II".into(),
        (2, 2) => "Burning Basement II".into(),
        (2, 4) => "Downpour II".into(),
        (2, 5) => "Dross II".into(),
        (3, 0) => "Caves I".into(),
        (3, 1) => "Catacombs I".into(),
        (3, 2) => "Flooded Caves I".into(),
        (3, 4) => "Mines I".into(),
        (3, 5) => "Ashpit I".into(),
        (4, 0) => "Caves II".into(),
        (4, 1) => "Catacombs II".into(),
        (4, 2) => "Flooded Caves II".into(),
        (4, 4) => "Mines II".into(),
        (4, 5) => "Ashpit II".into(),
        (5, 0) => "Depths I".into(),
        (5, 1) => "Necropolis I".into(),
        (5, 2) => "Dank Depths I".into(),
        (5, 4) => "Mausoleum I".into(),
        (5, 5) => "Gehenna I".into(),
        (6, 0) => "Depths II".into(),
        (6, 1) => "Necropolis II".into(),
        (6, 2) => "Dank Depths II".into(),
        (6, 4) => "Mausoleum II".into(),
        (6, 5) => "Gehenna II".into(),
        (7, 0) => "Womb I".into(),
        (7, 1) => "Utero I".into(),
        (7, 2) => "Scarred Womb I".into(),
        (7, 4) => "Corpse I".into(),
        (8, 0) => "Womb II".into(),
        (8, 1) => "Utero II".into(),
        (8, 2) => "Scarred Womb II".into(),
        (8, 4) => "Corpse II".into(),
        (9, _) => "Blue Womb (Hush)".into(),
        (10, 0) => "Sheol".into(),
        (10, 1) => "Cathedral".into(),
        (11, 0) => "Dark Room".into(),
        (11, 1) => "The Chest".into(),
        (12, _) => "The Void".into(),
        (13, _) => "Home".into(),
        _ => format!("Stage {stage}"),
    }
}

fn room_type_name(rt: u32) -> &'static str {
    match rt {
        1 => "Sala Normal",
        2 => "Tienda (Shop)",
        3 => "I AM ERROR",
        4 => "Sala del Tesoro",
        5 => "Sala del Jefe",
        6 => "Sala de Minijefe",
        7 => "Sala Secreta",
        8 => "Super Secreta",
        9 => "Arcade",
        10 => "Sala Maldita",
        11 => "Sala de Desafio",
        12 => "Biblioteca",
        13 => "Sala de Sacrificio",
        14 => "Pacto del Diablo",
        15 => "Sala del Angel",
        16 => "Crawl Space",
        17 => "Boss Rush",
        18 => "Dormitorio",
        20 => "Boveda (Vault)",
        21 => "Sala de Dados",
        22 => "Mercado Negro",
        23 => "Salida Greed",
        24 => "Planetario",
        29 => "Ultra Secreta",
        _ => "Sala",
    }
}

fn parse_pos_xy(line: &str) -> Option<(f32, f32)> {
    let rest = line.split("Pos(").nth(1)?;
    let inside = rest.split(')').next()?;
    let (xs, ys) = inside.split_once(',')?;
    Some((xs.trim().parse().ok()?, ys.trim().parse().ok()?))
}

fn parse_u32_paren(line: &str, key: &str) -> Option<u32> {
    let pat = format!("{key}(");
    let rest = line.split(&pat).nth(1)?;
    let inside = rest.split(')').next()?;
    inside.trim().parse().ok()
}

pub fn parse_isaac_log_tail(text: &str) -> IsaacLogContext {
    let mut ctx = IsaacLogContext::default();
    let mut pending_pickup: Option<(u32, u32)> = None;

    let flush_pending = |pending: &mut Option<(u32, u32)>,
                         items: &mut Vec<LogRoomItem>,
                         pos: Option<(f32, f32)>,
                         in_shop: bool| {
        if let Some((var, sub)) = pending.take() {
            match var {
                100 if sub > 0 => items.push(LogRoomItem::Collectible {
                    id: sub as usize,
                    pos,
                    in_shop,
                }),
                350 if sub > 0 => items.push(LogRoomItem::Trinket {
                    id: sub as usize,
                    pos,
                }),
                _ => {}
            }
        }
    };

    for line in text.lines() {
        let t = line.trim();

        // New run seed resets run build & room items
        if let Some(rest) = t.split("RNG Start Seed: ").nth(1) {
            let seed = rest.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
            if !seed.is_empty() {
                ctx.seed = Some(seed);
                ctx.recent_items.clear();
                ctx.room_items.clear();
            }
        }

        // Exact active character on Frame 0: `Initialized player with Variant 0 and Subtype 7`
        if let Some(after_sub) = t.split("Initialized player with Variant 0 and Subtype ").nth(1) {
            if let Some(sub) = after_sub
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<u32>().ok())
            {
                ctx.character = Some(character_from_subtype(sub));
            }
        }

        if t.contains("Level::Init m_Stage ") {
            if let Some(after_s) = t.split("m_Stage ").nth(1) {
                let stage_num = after_s
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|n| n.parse::<u32>().ok());
                let stype_num = after_s
                    .split("m_StageType ")
                    .nth(1)
                    .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
                    .and_then(|n| n.parse::<u32>().ok())
                    .unwrap_or(0);
                if let Some(st) = stage_num {
                    ctx.stage = Some(stage_code_name(st, stype_num));
                }
            }
        }

        // Room transition: `Room 2.18( (copy))`
        if let Some(after_r) = t.split("] - Room ").nth(1).or_else(|| t.strip_prefix("Room ")) {
            let head = after_r.split('(').next().unwrap_or("").trim();
            if let Some((rt_s, _)) = head.split_once('.') {
                if let Ok(rt) = rt_s.parse::<u32>() {
                    flush_pending(&mut pending_pickup, &mut ctx.room_items, None, false);
                    ctx.room_items.clear();
                    ctx.room_type_id = Some(rt);

                    let raw_name = after_r
                        .find('(')
                        .and_then(|lp| after_r.rfind(')').map(|rp| (lp, rp)))
                        .filter(|(lp, rp)| rp > lp)
                        .map(|(lp, rp)| after_r[lp + 1..rp].trim())
                        .unwrap_or("");
                    let cleaned = raw_name.replace("(copy)", "").trim().to_string();
                    let label = if cleaned.is_empty() || cleaned.eq_ignore_ascii_case("copy") {
                        room_type_name(rt).to_string()
                    } else if rt == 1 {
                        if matches!(
                            cleaned.to_lowercase().as_str(),
                            "basement" | "caves" | "depths" | "womb" | "sheol" | "the shop"
                        ) {
                            ctx.stage = Some(format!("{cleaned} (Greed)"));
                        }
                        cleaned
                    } else {
                        format!("{} ({cleaned})", room_type_name(rt))
                    };
                    ctx.room = Some(label);
                    continue;
                }
            }
        }

        // Exact Collectible (`5.100.<id>`) or Trinket (`5.350.<id>`) initialization
        if let Some(after_p) = t.split("Entity Pickup Initialized as: ").nth(1) {
            flush_pending(
                &mut pending_pickup,
                &mut ctx.room_items,
                None,
                ctx.room_type_id == Some(2),
            );
            let code = after_p.split_whitespace().next().unwrap_or("");
            let nums: Vec<u32> = code.split('.').filter_map(|p| p.parse().ok()).collect();
            if nums.len() >= 3 && nums[0] == 5 && (nums[1] == 100 || nums[1] == 350) {
                pending_pickup = Some((nums[1], nums[2]));
            }
            continue;
        }

        // Match coordinates for pending Collectible/Trinket
        if t.contains("Spawn Entity with Type(5)") && pending_pickup.is_some() {
            let pos = parse_pos_xy(t);
            let evar = parse_u32_paren(t, "Variant").unwrap_or(0);
            let in_shop = evar == 150 || ctx.room_type_id == Some(2);
            flush_pending(&mut pending_pickup, &mut ctx.room_items, pos, in_shop);
            continue;
        }

        // Player picked up collectible -> remove from room items + update build + confirm character name!
        if let Some(after_c) = t.split("Adding collectible ").nth(1) {
            flush_pending(
                &mut pending_pickup,
                &mut ctx.room_items,
                None,
                ctx.room_type_id == Some(2),
            );
            let picked_id = after_c
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<usize>().ok());
            if let Some(pid) = picked_id {
                if let Some(idx) = ctx
                    .room_items
                    .iter()
                    .position(|e| matches!(e, LogRoomItem::Collectible { id, .. } if *id == pid))
                {
                    ctx.room_items.remove(idx);
                }
            }
            // Extract `(<ItemName>) to player 0 (<CharName>)`
            if let (Some(lp), Some(rp)) = (after_c.find('('), after_c.find(')')) {
                if rp > lp + 1 {
                    let item_name = after_c[lp + 1..rp].trim().to_string();
                    if !item_name.is_empty() {
                        ctx.recent_items.push(item_name);
                        if ctx.recent_items.len() > 10 {
                            ctx.recent_items.remove(0);
                        }
                    }
                    if let Some(after_p0) = after_c[rp + 1..].split("to player 0 (").nth(1) {
                        if let Some(end_ch) = after_p0.find(')') {
                            let cname = after_p0[..end_ch].trim();
                            if ctx.character.is_none() {
                                if let Some(ch) = character_from_name(cname) {
                                    ctx.character = Some(ch);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    flush_pending(
        &mut pending_pickup,
        &mut ctx.room_items,
        None,
        ctx.room_type_id == Some(2),
    );
    ctx
}

fn describe_pos(pos: Option<(f32, f32)>, in_shop: bool) -> String {
    let Some((x, y)) = pos else {
        return if in_shop {
            "Tienda".into()
        } else {
            "Sala".into()
        };
    };
    let h = if x < 360.0 {
        "Izquierda"
    } else if x > 640.0 {
        "Derecha"
    } else {
        "Centro"
    };
    let v = if y < 220.0 {
        " arriba"
    } else if y > 360.0 {
        " abajo"
    } else {
        ""
    };
    if in_shop {
        format!("Tienda - {h}{v}")
    } else {
        format!("{h}{v}")
    }
}

fn build_collectible_item(
    id: usize,
    location: String,
    meta: &GameMetadata,
    save: Option<&SaveData>,
) -> ScannedItem {
    let name = meta
        .collectibles
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Collectible #{id}"));
    let mut kind_tag = "ITEM".to_string();
    let mut parts = vec![format!("#{id}")];
    if let Some(ex) = meta.collectible_extras.get(&id) {
        kind_tag = ex.kind.to_uppercase();
        if let Some(ch) = ex.max_charges {
            if ch > 0 {
                parts.push(format!("{ch} CARGAS"));
            }
        }
        if !ex.cache_stats.is_empty() {
            parts.push(ex.cache_stats.clone());
        }
    }
    let mut eid_bullets = meta
        .eid_collectibles
        .get(&id)
        .cloned()
        .unwrap_or_default();
    if eid_bullets.is_empty() {
        if let Some(desc) = meta.collectible_descs.get(&id) {
            eid_bullets.push(desc.clone());
        }
    }
    let (save_badge, save_badge_urgent) = if let Some(s) = save {
        if s.collected_items.contains(&id) {
            (Some("EN SAVE".into()), false)
        } else {
            (Some("NUEVO!".into()), true)
        }
    } else {
        (None, false)
    };

    ScannedItem {
        key: format!("c:{id}"),
        name,
        kind_tag,
        location,
        eid_bullets,
        collectible_id: Some(id),
        trinket_id: None,
        save_badge,
        save_badge_urgent,
        stats_line: parts.join(" | "),
        advice: None,
        evaluating: false,
    }
}

fn build_trinket_item(id: usize, location: String, meta: &GameMetadata) -> ScannedItem {
    let tm = meta.trinkets.get(&id);
    let name = tm
        .map(|t| t.name.clone())
        .unwrap_or_else(|| format!("Trinket #{id}"));
    let mut eid_bullets = meta.eid_trinkets.get(&id).cloned().unwrap_or_default();
    if eid_bullets.is_empty() {
        if let Some(t) = tm {
            if !t.desc.is_empty() {
                eid_bullets.push(t.desc.clone());
            }
        }
    }
    ScannedItem {
        key: format!("t:{id}"),
        name,
        kind_tag: "TRINKET".into(),
        location,
        eid_bullets,
        collectible_id: None,
        trinket_id: Some(id),
        save_badge: None,
        save_badge_urgent: false,
        stats_line: format!("TRINKET #{id}"),
        advice: None,
        evaluating: false,
    }
}

fn build_items_from_log(
    log_ctx: &IsaacLogContext,
    meta: &GameMetadata,
    save: Option<&SaveData>,
) -> Vec<ScannedItem> {
    let mut items = Vec::new();
    let mut seen_keys = std::collections::HashSet::new();
    for ent in &log_ctx.room_items {
        match *ent {
            LogRoomItem::Collectible { id, pos, in_shop } => {
                let it = build_collectible_item(id, describe_pos(pos, in_shop), meta, save);
                if seen_keys.insert(it.key.clone()) {
                    items.push(it);
                }
            }
            LogRoomItem::Trinket { id, pos } => {
                let it = build_trinket_item(id, describe_pos(pos, false), meta);
                if seen_keys.insert(it.key.clone()) {
                    items.push(it);
                }
            }
        }
    }
    items
}

// =============================================================================
// 5. ZERO-DEPENDENCY LOCAL HTTP CLIENT & OLLAMA API (Tags, Show, Pull, Chat)
// =============================================================================
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_host_port(base_url: &str) -> (String, u16) {
    let trimmed = base_url
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    let host_port = trimmed.split('/').next().unwrap_or("127.0.0.1:11434");
    if let Some((h, p)) = host_port.rsplit_once(':') {
        let host = if h == "localhost" { "127.0.0.1" } else { h };
        (host.to_string(), p.parse::<u16>().unwrap_or(11434))
    } else {
        let host = if host_port.is_empty() || host_port == "localhost" {
            "127.0.0.1"
        } else {
            host_port
        };
        (host.to_string(), 11434)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_chunked_body(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel_crlf) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&raw[pos..pos + rel_crlf]);
        let hex_part = size_str.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(hex_part, 16) else {
            break;
        };
        pos += rel_crlf + 2;
        if chunk_len == 0 {
            break;
        }
        let end = (pos + chunk_len).min(raw.len());
        out.extend_from_slice(&raw[pos..end]);
        pos = (end + 2).min(raw.len());
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn is_ollama_binary_installed() -> bool {
    Command::new("ollama")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize, Default)]
struct OllamaPullChunk {
    #[serde(default)]
    status: String,
    #[serde(default)]
    total: u64,
    #[serde(default)]
    completed: u64,
    #[serde(default)]
    error: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_pull_ndjson_line(line: &str) -> Option<OllamaPullChunk> {
    let t = line.trim();
    if !t.starts_with('{') || !t.ends_with('}') {
        return None;
    }
    serde_json::from_str::<OllamaPullChunk>(t).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn pull_ollama_model_streaming<F>(
    base_url: &str,
    model: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(String, u64, u64),
{
    let (host, port) = parse_host_port(base_url);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|_| format!("URL invalida: {host}:{port}"))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
        .map_err(|e| format!("No se pudo conectar a Ollama ({host}:{port}): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let payload = serde_json::json!({ "name": model, "stream": true });
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let header = format!(
        "POST /api/pull HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: isaac-save-viewer/1.0\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    stream.write_all(header.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(&body_bytes).map_err(|e| e.to_string())?;
    let _ = stream.flush();

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader.read_line(&mut status_line).map_err(|e| e.to_string())?;
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    loop {
        let mut hline = String::new();
        let n = reader.read_line(&mut hline).map_err(|e| e.to_string())?;
        if n == 0 || hline == "\r\n" || hline == "\n" {
            break;
        }
    }
    if status_code != 200 {
        return Err(format!("Ollama HTTP {status_code} en /api/pull"));
    }

    let mut saw_success = false;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if let Some(chunk) = parse_pull_ndjson_line(&line) {
            if let Some(err) = chunk.error {
                return Err(err);
            }
            if chunk.status.eq_ignore_ascii_case("success") {
                saw_success = true;
            }
            if !chunk.status.is_empty() {
                on_progress(chunk.status, chunk.completed, chunk.total);
            }
        }
    }
    if !saw_success {
        let installed = list_ollama_models(base_url).unwrap_or_default();
        if !installed.iter().any(|m| m == model) {
            return Err("La descarga termino antes de completarse".into());
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn http_request_local(
    base_url: &str,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    read_timeout: Duration,
) -> Result<(u16, String), String> {
    let (host, port) = parse_host_port(base_url);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|_| format!("URL invalida: {host}:{port}"))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("No se pudo conectar a Ollama ({host}:{port}): {e}"))?;
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let body_bytes = body.unwrap_or(&[]);
    let header = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: isaac-save-viewer/1.0\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    stream.write_all(header.as_bytes()).map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).map_err(|e| e.to_string())?;
    }
    let _ = stream.flush();

    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|e| e.to_string())?;

    let Some(split_idx) = response.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err("Respuesta HTTP incompleta desde Ollama".into());
    };
    let head_str = String::from_utf8_lossy(&response[..split_idx]);
    let status = head_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let is_chunked = head_str
        .lines()
        .any(|l| l.to_lowercase().starts_with("transfer-encoding:") && l.to_lowercase().contains("chunked"));

    let raw_body = &response[split_idx + 4..];
    let decoded = if is_chunked {
        decode_chunked_body(raw_body)
    } else {
        raw_body.to_vec()
    };
    Ok((status, String::from_utf8_lossy(&decoded).to_string()))
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResp {
    #[serde(default)]
    models: Vec<OllamaModelInfo>,
}

#[derive(Debug, Deserialize)]
struct OllamaModelInfo {
    name: String,
    #[serde(default)]
    details: Option<OllamaModelDetails>,
}

#[derive(Debug, Deserialize, Default)]
struct OllamaModelDetails {
    #[serde(default)]
    family: String,
    #[serde(default)]
    families: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Default)]
struct OllamaShowResp {
    #[serde(default)]
    capabilities: Vec<String>,
}

fn is_vision_name_or_family(name: &str, families: &[String]) -> bool {
    let low = name.to_lowercase();
    let vision_name_kws = [
        "qwen2.5vl", "qwen2.5-vl", "qwen3-vl", "qwen3vl", "qwen2-vl", "qwen2vl",
        "llama3.2-vision", "gemma3", "gemma-3", "minicpm-v", "internvl", "llava",
        "pixtral", "moondream", "bakllava", "mistral-small3.1", "mistral-small3.2",
        "granite3.2-vision", "vision", "-vl", "vl:",
    ];
    if vision_name_kws.iter().any(|kw| low.contains(kw)) {
        return true;
    }
    let vision_families = ["clip", "mllama", "qwen2vl", "qwen25vl", "qwen3vl", "gemma3", "vision"];
    families.iter().any(|f| {
        let fl = f.to_lowercase();
        vision_families.iter().any(|vf| fl.contains(vf))
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn model_supports_vision_via_show(base_url: &str, name: &str) -> bool {
    let payload = serde_json::json!({ "name": name });
    let Ok(body) = serde_json::to_vec(&payload) else {
        return false;
    };
    let Ok((200, resp)) =
        http_request_local(base_url, "POST", "/api/show", Some(&body), Duration::from_secs(2))
    else {
        return false;
    };
    serde_json::from_str::<OllamaShowResp>(&resp)
        .map(|p| p.capabilities.iter().any(|c| c.eq_ignore_ascii_case("vision")))
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list_ollama_models(base_url: &str) -> Result<Vec<String>, String> {
    let (status, body) =
        http_request_local(base_url, "GET", "/api/tags", None, Duration::from_secs(3))?;
    if status != 200 {
        return Err(format!("Ollama HTTP {status}"));
    }
    let parsed: OllamaTagsResp =
        serde_json::from_str(&body).map_err(|e| format!("parse /api/tags: {e}"))?;

    let mut vision_models = Vec::new();
    for m in parsed.models {
        let mut fams = m
            .details
            .as_ref()
            .map(|d| d.families.clone())
            .unwrap_or_default();
        if let Some(ref d) = m.details {
            if !d.family.is_empty() {
                fams.push(d.family.clone());
            }
        }
        if is_vision_name_or_family(&m.name, &fams) || model_supports_vision_via_show(base_url, &m.name) {
            vision_models.push(m.name);
        }
    }
    Ok(vision_models)
}

pub fn pick_best_vision_model(models: &[String]) -> Option<String> {
    let preferred = [
        "qwen2.5vl", "qwen2.5-vl", "qwen3-vl", "qwen3vl", "qwen2-vl",
        "llama3.2-vision", "gemma3", "minicpm-v", "internvl", "llava",
        "pixtral", "moondream", "bakllava", "mistral-small3.1",
        "granite3.2-vision", "vision", "-vl", "vl:",
    ];
    for kw in preferred {
        if let Some(found) = models.iter().find(|m| m.to_lowercase().contains(kw)) {
            return Some(found.clone());
        }
    }
    models
        .iter()
        .find(|m| {
            let low = m.to_lowercase();
            !low.contains("coder") && !low.contains("embed") && !low.contains("nomic")
        })
        .cloned()
}

// =============================================================================
// 6. PER-ITEM CHARACTER VERDICT & EID ADVICE VIA OLLAMA
// =============================================================================
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct OllamaChatResp {
    message: Option<OllamaChatMsg>,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaChatMsg {
    content: String,
}

#[derive(Debug, Deserialize, Default)]
struct RawItemAdviceResp {
    #[serde(default)]
    verdict: String,
    #[serde(default)]
    reasoning: String,
    #[serde(default)]
    effects: Vec<String>,
}

fn parse_json_slice<T: for<'de> Deserialize<'de>>(content: &str) -> Result<T, String> {
    let trimmed = content.trim();
    if let Ok(v) = serde_json::from_str::<T>(trimmed) {
        return Ok(v);
    }
    let start = trimmed.find('{').ok_or("Respuesta sin JSON")?;
    let end = trimmed.rfind('}').ok_or("JSON truncado")?;
    if end <= start {
        return Err("JSON invalido".into());
    }
    serde_json::from_str::<T>(&trimmed[start..=end]).map_err(|e| format!("JSON malformado: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn ask_ollama_item_verdict(
    base_url: &str,
    model: &str,
    item: &ScannedItem,
    character: &ActiveCharacter,
    recent_build: &[String],
    stage: &str,
    room_type: &str,
    screenshot: Option<&RgbaImage>,
) -> Result<ItemAdvice, String> {
    let eid_block = if item.eid_bullets.is_empty() {
        "(Sin ficha EID local; incluye en 'effects' los efectos exactos estilo External Item Descriptions)".to_string()
    } else {
        item.eid_bullets
            .iter()
            .map(|b| format!("- {b}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let build_txt = if recent_build.is_empty() {
        "Sin items previos registrados".to_string()
    } else {
        recent_build.join(", ")
    };

    let prompt = format!(
        "Eres un experto en The Binding of Isaac: Repentance+.
El jugador esta evaluando si tomar este objeto ahora mismo:
- PERSONAJE ACTUAL: {} ({})
- PISO / SALA: {} / {}
- OBJETOS QUE YA LLEVA: {}
- OBJETO A EVALUAR: {} [{}] ({})
- EFECTOS REALES (External Item Descriptions):
{}

Responde EXCLUSIVAMENTE con un JSON valido en espanol conciso y directo:
{{
  \"verdict\": \"TOMAR | SITUACIONAL | EVITAR\",
  \"reasoning\": \"2 frases claras y concretas explicando si conviene tomar {} con {} y por que (teniendo en cuenta las mecanicas de {}, su build y si se ve precio/vida en la captura).\",
  \"effects\": [\"solo rellenar si faltaban efectos arriba; lista corta estilo External Item Descriptions\"]
}}
Reglas:
- Se honesto y critico: si el item no sirve para {} (ej. vida roja con The Lost/??? o item debil ocupando hueco con Tainted Isaac o item malo en tienda cara), di EVITAR o SITUACIONAL y explica por que.
- Maximo 35 palabras en 'reasoning', directo al grano.",
        character.name,
        character.traits,
        stage,
        room_type,
        build_txt,
        item.name,
        item.kind_tag,
        item.stats_line,
        eid_block,
        item.name,
        character.name,
        character.name,
        character.name,
    );

    // Include downscaled screenshot (640px) so Ollama can also see HUD coins/hearts/prices fast!
    let msg = if let Some(img) = screenshot {
        if let Ok(bytes) = encode_scaled_png(img, 640) {
            serde_json::json!({
                "role": "user",
                "content": prompt,
                "images": [base64_encode(&bytes)]
            })
        } else {
            serde_json::json!({ "role": "user", "content": prompt })
        }
    } else {
        serde_json::json!({ "role": "user", "content": prompt })
    };

    let payload = serde_json::json!({
        "model": model,
        "stream": false,
        "format": "json",
        "options": {
            "temperature": 0.15,
            "num_predict": 320
        },
        "messages": [msg]
    });
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let (status, resp_body) = http_request_local(
        base_url,
        "POST",
        "/api/chat",
        Some(&body_bytes),
        Duration::from_secs(90),
    )?;
    if status != 200 {
        if let Ok(err_resp) = serde_json::from_str::<OllamaChatResp>(&resp_body) {
            if let Some(m) = err_resp.error {
                return Err(m);
            }
        }
        return Err(format!("Ollama HTTP {status}"));
    }
    let parsed: OllamaChatResp =
        serde_json::from_str(&resp_body).map_err(|e| format!("parse /api/chat: {e}"))?;
    if let Some(err) = parsed.error {
        return Err(err);
    }
    let content = parsed.message.map(|m| m.content).unwrap_or_default();
    let raw: RawItemAdviceResp = parse_json_slice(&content)?;

    Ok(ItemAdvice {
        verdict: ItemVerdict::from_str(&raw.verdict),
        reasoning: if raw.reasoning.trim().is_empty() {
            "Evaluacion completada.".into()
        } else {
            raw.reasoning.trim().to_string()
        },
        extra_bullets: raw
            .effects
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
    })
}

#[derive(Debug, Deserialize, Default)]
struct RawOfflinePngResp {
    #[serde(default)]
    character: String,
    #[serde(default)]
    stage: String,
    #[serde(default)]
    room_type: String,
    #[serde(default)]
    items: Vec<String>,
}

#[cfg(not(target_arch = "wasm32"))]
fn scan_offline_png_items(
    base_url: &str,
    model: &str,
    png_bytes: &[u8],
    meta: &GameMetadata,
    save: Option<&SaveData>,
    source: &str,
    elapsed_secs: f32,
) -> Result<RoomScanResult, String> {
    let prompt = "Eres un experto de The Binding of Isaac: Repentance+.
Identifica UNICAMENTE el personaje jugable visible y los nombres oficiales en ingles de los items/trinkets claramente visibles (especialmente si aparece texto del mod External Item Descriptions).
Responde EXCLUSIVAMENTE con JSON valido:
{\"character\":\"Nombre del personaje (ej. Azazel, Isaac, The Lost)\",\"stage\":\"Piso\",\"room_type\":\"Tipo de sala\",\"items\":[\"Nombre oficial en ingles\"]}
NO inventes nombres de items si no estas seguro.";

    let payload = serde_json::json!({
        "model": model,
        "stream": false,
        "format": "json",
        "options": { "temperature": 0.1, "num_predict": 300 },
        "messages": [{
            "role": "user",
            "content": prompt,
            "images": [base64_encode(png_bytes)]
        }]
    });
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let (status, resp_body) = http_request_local(
        base_url,
        "POST",
        "/api/chat",
        Some(&body_bytes),
        Duration::from_secs(90),
    )?;
    if status != 200 {
        return Err(format!("Ollama HTTP {status}"));
    }
    let parsed: OllamaChatResp = serde_json::from_str(&resp_body).map_err(|e| e.to_string())?;
    let content = parsed.message.map(|m| m.content).unwrap_or_default();
    let raw: RawOfflinePngResp = parse_json_slice(&content)?;

    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for nm in raw.items {
        if let Some(cid) = match_collectible_by_name(&nm, meta) {
            let it = build_collectible_item(cid, "Captura".into(), meta, save);
            if seen.insert(it.key.clone()) {
                items.push(it);
            }
        } else if let Some(tid) = match_trinket_by_name(&nm, meta) {
            let it = build_trinket_item(tid, "Captura".into(), meta);
            if seen.insert(it.key.clone()) {
                items.push(it);
            }
        }
    }

    Ok(RoomScanResult {
        character: character_from_name(&raw.character),
        stage: if raw.stage.trim().is_empty() {
            "CAPTURA".into()
        } else {
            raw.stage.trim().to_string()
        },
        room_type: if raw.room_type.trim().is_empty() {
            "SALA".into()
        } else {
            raw.room_type.trim().to_string()
        },
        recent_build: Vec::new(),
        model_used: model.to_string(),
        captured_at: chrono::Local::now().format("%H:%M:%S").to_string(),
        capture_source: source.to_string(),
        elapsed_secs,
        items,
    })
}

fn norm_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn match_collectible_by_name(name: &str, meta: &GameMetadata) -> Option<usize> {
    let q = norm_key(name);
    if q.len() < 3 {
        return None;
    }
    for (&id, cname) in &meta.collectibles {
        if norm_key(cname) == q {
            return Some(id);
        }
    }
    let mut best: Option<(usize, usize)> = None;
    for (&id, cname) in &meta.collectibles {
        let cn = norm_key(cname);
        if cn.len() >= 4 && (cn.contains(&q) || q.contains(&cn)) {
            let diff = cn.len().abs_diff(q.len());
            if diff <= 5 && best.map(|(_, bd)| diff < bd).unwrap_or(true) {
                best = Some((id, diff));
            }
        }
    }
    best.map(|(id, _)| id)
}

fn match_trinket_by_name(name: &str, meta: &GameMetadata) -> Option<usize> {
    let q = norm_key(name);
    if q.len() < 3 {
        return None;
    }
    for (&id, tm) in &meta.trinkets {
        if norm_key(&tm.name) == q {
            return Some(id);
        }
    }
    None
}

/// Deterministic realistic preview scan for `--render-previews` (Azazel in Shop with Fanny Pack, Booster Pack & Mini Mush).
#[allow(dead_code)]
pub fn sample_preview_scan(meta: &GameMetadata, save: Option<&SaveData>) -> (RoomScanResult, RgbaImage) {
    let mut it1 = build_collectible_item(204, "Tienda - Centro".into(), meta, save);
    it1.advice = Some(ItemAdvice {
        verdict: ItemVerdict::Situational,
        reasoning: "Con Azazel solo conviene si te sobran monedas o recibes dano seguido; prioriza items de rango, dano o corazones negros antes que pagar 15c por pickups aleatorios.".into(),
        extra_bullets: Vec::new(),
    });
    let mut it2 = build_collectible_item(624, "Tienda - Derecha".into(), meta, save);
    it2.advice = Some(ItemAdvice {
        verdict: ItemVerdict::Take,
        reasoning: "Suelta 5 cartas de golpe: excelente valor con Azazel para conseguir cartas de defensa, teletransporte o dano extra antes del jefe.".into(),
        extra_bullets: Vec::new(),
    });
    let mut it3 = build_collectible_item(71, "Pedestal Izq".into(), meta, save);
    it3.advice = Some(ItemAdvice {
        verdict: ItemVerdict::Take,
        reasoning: "Muy bueno para Azazel: sube +1.5 de alcance para tu mini-Brimstone, da +0.3 velocidad y reduce tu hitbox.".into(),
        extra_bullets: Vec::new(),
    });

    let res = RoomScanResult {
        character: Some(character_from_subtype(7)), // Azazel!
        stage: "Basement II".into(),
        room_type: "Tienda (Shop)".into(),
        recent_build: vec!["Dessert".into(), "Mini Mush".into()],
        model_used: "qwen2.5vl:7b".into(),
        captured_at: "12:15:00".into(),
        capture_source: "ISAAC PREVIEW".into(),
        elapsed_secs: 0.2,
        items: vec![it1, it2, it3],
    };

    let (w, h) = (320u32, 180u32);
    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let wall = x < 24 || x >= w - 24 || y < 22 || y >= h - 22;
            let border = x == 24 || x == w - 25 || y == 22 || y == h - 23;
            let checker = ((x / 16) + (y / 16)) % 2 == 0;
            let px = if border {
                [48, 34, 28, 255]
            } else if wall {
                [76, 52, 42, 255]
            } else if checker {
                [146, 114, 92, 255]
            } else {
                [138, 106, 85, 255]
            };
            img.put_pixel(x, y, image::Rgba(px));
        }
    }
    for (cx, col) in [(100u32, [156, 86, 58, 255]), (160, [190, 146, 82, 255]), (220, [186, 62, 62, 255])] {
        for y in 92..112 {
            for x in (cx - 10)..(cx + 10) {
                img.put_pixel(x, y, image::Rgba(col));
            }
        }
    }
    (res, img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn log_tail_extracts_character_and_room_items() {
        let sample = "\
[INFO] - RNG Start Seed: X9FZ P4JH (2418288916) [New, 1]
[INFO] - [Frame: 0] Initialized player with Variant 0 and Subtype 7
[INFO] - Level::Init m_Stage 2, m_StageType 0 Seed 999
[INFO] - Room 2.18( (copy))
[INFO] - Entity Pickup Initialized as: 5.100.204  Seed: c5b3d2fc
[INFO] - Spawn Entity with Type(5), Variant(150), Pos(520.00,320.00)
[INFO] - Entity Pickup Initialized as: 5.100.624  Seed: d29a2e17
[INFO] - Spawn Entity with Type(5), Variant(150), Pos(640.00,320.00)
[INFO] - Entity Pickup Initialized as: 5.100.71  Seed: b32c3a57
[INFO] - Adding collectible 71 (Mini Mush) to player 0 (Azazel) from pool greedBoss
";
        let ctx = parse_isaac_log_tail(sample);
        assert_eq!(ctx.character.as_ref().map(|c| c.name.as_str()), Some("Azazel"));
        assert_eq!(ctx.character.as_ref().map(|c| c.char_id), Some(7));
        assert_eq!(ctx.stage.as_deref(), Some("Basement II"));
        assert_eq!(ctx.room.as_deref(), Some("Tienda (Shop)"));
        assert_eq!(ctx.recent_items, vec!["Mini Mush".to_string()]);
        let cids: Vec<usize> = ctx
            .room_items
            .iter()
            .filter_map(|e| match e {
                LogRoomItem::Collectible { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(cids, vec![204, 624]);
    }

    #[test]
    fn picks_vision_model_priority() {
        let models = vec![
            "qwen2.5-coder:14b".to_string(),
            "llava:7b".to_string(),
            "qwen2.5vl:7b".to_string(),
        ];
        assert_eq!(
            pick_best_vision_model(&models).as_deref(),
            Some("qwen2.5vl:7b")
        );
        let text_only = vec!["qwen2.5-coder:14b".to_string()];
        assert_eq!(pick_best_vision_model(&text_only), None);
    }

    #[test]
    fn parses_ollama_pull_ndjson_lines() {
        let l1 = "{\"status\":\"pulling 123abc\",\"digest\":\"sha256:1\",\"total\":6000000000,\"completed\":1500000000}\r\n";
        let c1 = parse_pull_ndjson_line(l1).expect("should parse pull chunk");
        assert_eq!(c1.status, "pulling 123abc");
        assert_eq!(c1.total, 6_000_000_000);
        assert_eq!(c1.completed, 1_500_000_000);
        assert!(parse_pull_ndjson_line("4a\r\n").is_none());
    }

    #[test]
    fn parses_item_verdict_json() {
        let s = "```json\n{\"verdict\":\"EVITAR\",\"reasoning\":\"Con The Lost no sirve la vida roja.\",\"effects\":[]}\n```";
        let r: RawItemAdviceResp = parse_json_slice(s).expect("parse advice");
        assert_eq!(ItemVerdict::from_str(&r.verdict), ItemVerdict::Avoid);
        assert!(r.reasoning.contains("The Lost"));
    }
}
