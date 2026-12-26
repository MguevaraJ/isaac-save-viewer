//! Real-time file watcher combining OS inotify (via `notify`) with a 1s stat fallback
//! so Steam/Proton atomic renames never drop live updates.
//! On WebAssembly (`wasm32`), provides a zero-cost no-op stub with the same interface.

use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum WatchCommand {
    WatchPath(Option<PathBuf>),
    Shutdown,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct FileChangedSignal {
    pub path: PathBuf,
}

#[allow(dead_code)]
pub struct LiveWatcher {
    cmd_tx: Sender<WatchCommand>,
    pub rx: Receiver<FileChangedSignal>,
}

#[cfg(not(target_arch = "wasm32"))]
mod native_impl {
    use super::*;
    use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
    use std::fs;
    use std::thread;
    use std::time::{Duration, SystemTime};

    fn file_sig(path: &PathBuf) -> Option<(SystemTime, u64)> {
        let md = fs::metadata(path).ok()?;
        let modified = md.modified().ok()?;
        Some((modified, md.len()))
    }

    impl LiveWatcher {
        pub fn start(egui_ctx: egui::Context) -> Self {
            let (cmd_tx, cmd_rx) = mpsc::channel::<WatchCommand>();
            let (out_tx, out_rx) = mpsc::channel::<FileChangedSignal>();

            thread::spawn(move || {
                let (notify_tx, notify_rx) = mpsc::channel::<notify::Result<Event>>();
                let mut watcher: Option<RecommendedWatcher> =
                    notify::recommended_watcher(move |res| {
                        let _ = notify_tx.send(res);
                    })
                    .ok();

                let mut current_path: Option<PathBuf> = None;
                let mut watched_dir: Option<PathBuf> = None;
                let mut last_sig: Option<(SystemTime, u64)> = None;
                let mut pending_notify = false;
                let mut last_notify_time = std::time::Instant::now();

                loop {
                    // Handle control commands
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            WatchCommand::WatchPath(new_path) => {
                                if let (Some(w), Some(dir)) = (watcher.as_mut(), watched_dir.take())
                                {
                                    let _ = w.unwatch(&dir);
                                }
                                current_path = new_path;
                                last_sig = current_path.as_ref().and_then(file_sig);
                                pending_notify = false;

                                if let Some(ref p) = current_path {
                                    if let Some(parent) = p.parent() {
                                        if parent.is_dir() {
                                            if let Some(w) = watcher.as_mut() {
                                                if w.watch(parent, RecursiveMode::NonRecursive)
                                                    .is_ok()
                                                {
                                                    watched_dir = Some(parent.to_path_buf());
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            WatchCommand::Shutdown => return,
                        }
                    }

                    // Drain notify events
                    let mut saw_event = false;
                    while let Ok(res) = notify_rx.try_recv() {
                        if let Ok(ev) = res {
                            if let Some(ref target) = current_path {
                                let target_name = target.file_name();
                                let matches = ev.paths.is_empty()
                                    || ev.paths.iter().any(|p| p.file_name() == target_name);
                                if matches {
                                    saw_event = true;
                                }
                            }
                        }
                    }

                    if saw_event {
                        pending_notify = true;
                        last_notify_time = std::time::Instant::now();
                    }

                    // Debounce rapid writes (~220ms) or check periodic stat
                    let should_check = if pending_notify {
                        last_notify_time.elapsed() >= Duration::from_millis(220)
                    } else {
                        true
                    };

                    if should_check {
                        if let Some(ref p) = current_path {
                            let sig = file_sig(p);
                            if sig.is_some() && sig != last_sig {
                                last_sig = sig;
                                pending_notify = false;
                                let _ = out_tx.send(FileChangedSignal { path: p.clone() });
                                egui_ctx.request_repaint();
                            } else if pending_notify {
                                pending_notify = false;
                            }
                        }
                    }

                    thread::sleep(Duration::from_millis(250));
                }
            });

            Self { cmd_tx, rx: out_rx }
        }

        pub fn watch(&self, path: Option<PathBuf>) {
            let _ = self.cmd_tx.send(WatchCommand::WatchPath(path));
        }
    }

    impl Drop for LiveWatcher {
        fn drop(&mut self) {
            let _ = self.cmd_tx.send(WatchCommand::Shutdown);
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl LiveWatcher {
    pub fn start(_egui_ctx: egui::Context) -> Self {
        let (cmd_tx, _cmd_rx) = mpsc::channel();
        let (_out_tx, out_rx) = mpsc::channel();
        Self { cmd_tx, rx: out_rx }
    }

    pub fn watch(&self, _path: Option<PathBuf>) {}
}
