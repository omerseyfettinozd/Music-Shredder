use crate::config::{AppConfig, AudioFormat, SeparationPreset, SourceMode};
use crate::pipeline::{PipelineEvent, ShredRequest, run_pipeline};
use crate::tools::{EnvironmentStatus, check_environment};
use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, ProgressBar,
    RichText, ScrollArea, Stroke, TextEdit, Vec2,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const BG_MAIN: Color32 = Color32::from_rgb(15, 20, 30);
const BG_CARD: Color32 = Color32::from_rgb(24, 32, 48);
const BG_INPUT: Color32 = Color32::from_rgb(16, 22, 34);
const BORDER_COL: Color32 = Color32::from_rgb(42, 54, 78);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 241, 248);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(142, 156, 178);
const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 224, 210);
const ACCENT_BLUE: Color32 = Color32::from_rgb(14, 165, 233);
const ACCENT_AMBER: Color32 = Color32::from_rgb(250, 178, 72);
const ACCENT_GREEN: Color32 = Color32::from_rgb(74, 222, 128);
const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

pub struct MusicShredderApp {
    config: AppConfig,
    source_input: String,
    env_status: EnvironmentStatus,
    is_running: bool,
    progress: f32,
    status_text: String,
    status_color: Color32,
    logs: Vec<String>,
    last_output_folder: Option<PathBuf>,
    cancel_flag: Arc<AtomicBool>,
    rx: Option<Receiver<PipelineEvent>>,
}

impl MusicShredderApp {
    pub fn new(config: AppConfig) -> Self {
        let env_status = check_environment();
        let mut logs = vec!["Music Shredder v2.1 (Rust) ready.".to_string()];
        logs.push(format!(
            "FFmpeg: {}",
            env_status
                .ffmpeg
                .as_ref()
                .map_or_else(|| "NOT FOUND".into(), |p| p.display().to_string())
        ));
        logs.push(format!(
            "yt-dlp: {}",
            env_status
                .yt_dlp
                .as_ref()
                .map_or_else(|| "NOT FOUND".into(), |p| p.display().to_string())
        ));
        logs.push(format!(
            "Demucs: {}",
            env_status.demucs_python.as_ref().map_or_else(
                || "NOT FOUND (install: pip install demucs)".into(),
                |p| { format!("OK ({})", p.display()) }
            )
        ));

        Self {
            config,
            source_input: String::new(),
            env_status,
            is_running: false,
            progress: 0.0,
            status_text: "Ready".to_string(),
            status_color: ACCENT_CYAN,
            logs,
            last_output_folder: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx: None,
        }
    }

    fn poll_worker(&mut self) {
        let mut finished = false;
        if let Some(rx) = &self.rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    PipelineEvent::Progress(pct, msg) => {
                        self.progress = (pct / 100.0).clamp(0.0, 1.0);
                        self.status_text = msg;
                        self.status_color = ACCENT_CYAN;
                    }
                    PipelineEvent::Log(line) => {
                        self.logs.push(line);
                    }
                    PipelineEvent::Done(folder, count) => {
                        self.progress = 1.0;
                        self.status_text = format!("Completed! ({count} files)");
                        self.status_color = ACCENT_GREEN;
                        self.logs
                            .push(format!("Stems saved to: {}", folder.display()));
                        self.last_output_folder = Some(folder);
                        finished = true;
                    }
                    PipelineEvent::Error(err) => {
                        self.status_text = "Error / Cancelled".to_string();
                        self.status_color = ACCENT_RED;
                        self.logs.push(format!("ERROR: {err}"));
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.is_running = false;
            self.rx = None;
        }
    }

    fn start_shredding(&mut self) {
        let src = self.source_input.trim().to_string();
        if src.is_empty() {
            self.status_text = "Please enter a URL or pick a local file.".to_string();
            self.status_color = ACCENT_AMBER;
            return;
        }
        if self.config.output_dir.trim().is_empty() {
            self.status_text = "Please select an output folder.".to_string();
            self.status_color = ACCENT_AMBER;
            return;
        }

        self.config.save();
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.is_running = true;
        self.progress = 0.02;
        self.status_text = "Starting...".to_string();
        self.status_color = ACCENT_CYAN;
        self.last_output_folder = None;
        self.logs.push(format!(
            "--- Starting ({}, .{}) ---",
            self.config.preset.id(),
            self.config.output_format.ext()
        ));

        let req = ShredRequest {
            source: src,
            is_local_file: self.config.source_mode == SourceMode::LocalFile,
            output_dir: PathBuf::from(self.config.output_dir.trim()),
            output_format: self.config.output_format,
            preset: self.config.preset,
            keep_temp: self.config.keep_temp,
        };

        thread::spawn(move || match run_pipeline(&req, &cancel, Some(&tx)) {
            Ok((folder, files)) => {
                let _ = tx.send(PipelineEvent::Done(folder, files.len()));
            }
            Err(err) => {
                let _ = tx.send(PipelineEvent::Error(err));
            }
        });
    }

    fn open_output_folder(&self) {
        let target = self
            .last_output_folder
            .clone()
            .unwrap_or_else(|| PathBuf::from(self.config.output_dir.trim()));
        if !target.exists() {
            return;
        }
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(&target).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&target).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    }
}

impl eframe::App for MusicShredderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if self.is_running {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        apply_dark_theme(ctx);

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG_MAIN).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                // Header + Tool Status Badges
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new("MUSIC SHREDDER")
                                .font(FontId::proportional(21.0))
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new("AI Stem Separator & Audio Converter (Demucs + FFmpeg)")
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        status_pill(ui, "Demucs", self.env_status.demucs_python.is_some());
                        status_pill(ui, "yt-dlp", self.env_status.yt_dlp.is_some());
                        status_pill(ui, "FFmpeg", self.env_status.ffmpeg.is_some());
                    });
                });

                // Source Card
                card_frame().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;

                    ui.horizontal(|ui| {
                        let url_selected = self.config.source_mode == SourceMode::Url;
                        if mode_tab(ui, "YouTube / URL", url_selected).clicked() {
                            self.config.source_mode = SourceMode::Url;
                            self.source_input.clear();
                        }
                        if mode_tab(ui, "Local File", !url_selected).clicked() {
                            self.config.source_mode = SourceMode::LocalFile;
                            self.source_input.clear();
                        }
                    });

                    ui.horizontal(|ui| {
                        let hint = if self.config.source_mode == SourceMode::Url {
                            "Paste YouTube or audio URL..."
                        } else {
                            "Select a local audio/video file..."
                        };
                        let width = if self.config.source_mode == SourceMode::LocalFile {
                            ui.available_width() - 108.0
                        } else {
                            ui.available_width()
                        };
                        ui.add_sized(
                            Vec2::new(width.max(120.0), 30.0),
                            TextEdit::singleline(&mut self.source_input).hint_text(hint),
                        );
                        if self.config.source_mode == SourceMode::LocalFile
                            && ui
                                .add_sized(Vec2::new(100.0, 30.0), Button::new("Browse File"))
                                .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter(
                                    "Audio/Video",
                                    &["wav", "mp3", "flac", "m4a", "ogg", "mp4", "mkv"],
                                )
                                .pick_file()
                        {
                            self.source_input = path.to_string_lossy().into_owned();
                        }
                    });

                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 108.0).max(120.0);
                        ui.add_sized(
                            Vec2::new(width, 28.0),
                            TextEdit::singleline(&mut self.config.output_dir)
                                .hint_text("Output folder"),
                        );
                        if ui
                            .add_sized(Vec2::new(100.0, 28.0), Button::new("Output Folder"))
                            .clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                        {
                            self.config.output_dir = folder.to_string_lossy().into_owned();
                            self.config.save();
                        }
                    });
                });

                // Options & Action Card
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        ui.label(RichText::new("Preset:").color(TEXT_SECONDARY));
                        egui::ComboBox::from_id_salt("preset_box")
                            .width(235.0)
                            .selected_text(self.config.preset.label())
                            .show_ui(ui, |ui| {
                                for p in SeparationPreset::ALL {
                                    ui.selectable_value(&mut self.config.preset, p, p.label());
                                }
                            });

                        ui.label(RichText::new("Format:").color(TEXT_SECONDARY));
                        egui::ComboBox::from_id_salt("format_box")
                            .width(72.0)
                            .selected_text(self.config.output_format.ext())
                            .show_ui(ui, |ui| {
                                for f in AudioFormat::ALL {
                                    ui.selectable_value(&mut self.config.output_format, f, f.ext());
                                }
                            });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let btn = Button::new(
                                RichText::new(if self.is_running {
                                    "Working..."
                                } else {
                                    "Shred Audio"
                                })
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(ACCENT_BLUE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(112.0, 32.0));

                            if ui.add_enabled(!self.is_running, btn).clicked() {
                                self.start_shredding();
                            }
                        });
                    });
                });

                // Progress Card
                card_frame().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&self.status_text)
                                .strong()
                                .color(self.status_color),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can_open = self.last_output_folder.is_some();
                            if ui
                                .add_enabled(can_open, Button::new("Open Output"))
                                .clicked()
                            {
                                self.open_output_folder();
                            }
                            if ui
                                .add_enabled(
                                    self.is_running,
                                    Button::new(RichText::new("Cancel").color(ACCENT_RED)),
                                )
                                .clicked()
                            {
                                self.cancel_flag.store(true, Ordering::Relaxed);
                                self.status_text = "Cancelling...".to_string();
                                self.status_color = ACCENT_AMBER;
                            }
                        });
                    });

                    ui.add(
                        ProgressBar::new(self.progress)
                            .fill(ACCENT_CYAN)
                            .desired_height(8.0)
                            .corner_radius(CornerRadius::same(4)),
                    );
                });

                // Log Console
                Frame::NONE
                    .fill(BG_INPUT)
                    .stroke(Stroke::new(1.0_f32, BORDER_COL))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .font(FontId::monospace(11.0))
                                        .color(TEXT_SECONDARY),
                                );
                            }
                        });
                    });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.config.save();
    }
}

fn card_frame() -> Frame {
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_COL))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
}

fn mode_tab(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(12.0).color(if active {
        Color32::WHITE
    } else {
        TEXT_SECONDARY
    }))
    .fill(if active { ACCENT_BLUE } else { BG_INPUT })
    .stroke(Stroke::new(1.0_f32, BORDER_COL))
    .corner_radius(CornerRadius::same(7))
    .min_size(Vec2::new(110.0, 26.0));
    ui.add(btn)
}

fn status_pill(ui: &mut egui::Ui, name: &str, ok: bool) {
    let col = if ok { ACCENT_GREEN } else { ACCENT_AMBER };
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{name}: {}", if ok { "OK" } else { "Missing" }))
                    .font(FontId::monospace(10.0))
                    .color(col),
            );
        });
}

fn apply_dark_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_fill = BG_CARD;
    v.panel_fill = BG_MAIN;
    v.widgets.inactive.bg_fill = BG_INPUT;
    v.widgets.hovered.bg_fill = Color32::from_rgb(38, 51, 76);
    v.widgets.active.bg_fill = ACCENT_BLUE;
    v.selection.bg_fill = ACCENT_BLUE.gamma_multiply(0.5);
    ctx.set_visuals(v);
}
