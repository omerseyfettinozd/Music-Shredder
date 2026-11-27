use crate::config::{AppConfig, AudioFormat, SeparationPreset, SourceMode};
use crate::icon::generate_window_icon;
use crate::pipeline::{PipelineEvent, ShredRequest, run_pipeline};
use crate::tools::{EnvironmentStatus, check_environment, install_demucs_venv};
use eframe::egui::{
    self, Align, Button, Color32, ColorImage, CornerRadius, FontId, Frame, Layout, Margin,
    ProgressBar, RichText, ScrollArea, Sense, Stroke, TextEdit, TextureHandle, TextureOptions,
    Vec2,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const BG_MAIN: Color32 = Color32::from_rgb(11, 15, 23);
const BG_SURFACE: Color32 = Color32::from_rgb(19, 25, 38);
const BG_SURFACE_ALT: Color32 = Color32::from_rgb(26, 34, 52);
const BG_INPUT: Color32 = Color32::from_rgb(13, 18, 28);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(42, 55, 80);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 243, 250);
const TEXT_MUTED: Color32 = Color32::from_rgb(136, 151, 176);
const ACCENT_CYAN: Color32 = Color32::from_rgb(45, 212, 191);
const ACCENT_BLUE: Color32 = Color32::from_rgb(14, 165, 233);
const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const ACCENT_GREEN: Color32 = Color32::from_rgb(74, 222, 128);
const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);

pub struct MusicShredderApp {
    config: AppConfig,
    source_input: String,
    env_status: EnvironmentStatus,
    is_running: bool,
    is_installing_ai: bool,
    progress: f32,
    status_text: String,
    status_color: Color32,
    logs: Vec<String>,
    last_output_folder: Option<PathBuf>,
    last_output_files: Vec<PathBuf>,
    cancel_flag: Arc<AtomicBool>,
    rx: Option<Receiver<PipelineEvent>>,
    logo_texture: Option<TextureHandle>,
}

impl MusicShredderApp {
    pub fn new(config: AppConfig) -> Self {
        let env_status = check_environment();
        let mut logs = vec!["Music Shredder Studio ready.".to_string()];
        logs.push(format!(
            "FFmpeg : {}",
            env_status
                .ffmpeg
                .as_ref()
                .map_or_else(|| "NOT FOUND".into(), |p| p.display().to_string())
        ));
        logs.push(format!(
            "yt-dlp : {}",
            env_status
                .yt_dlp
                .as_ref()
                .map_or_else(|| "NOT FOUND".into(), |p| p.display().to_string())
        ));
        logs.push(format!(
            "Demucs : {}",
            env_status.demucs_python.as_ref().map_or_else(
                || "NOT FOUND — click 'Install AI Engine' above".into(),
                |p| format!("OK ({})", p.display())
            )
        ));

        Self {
            config,
            source_input: String::new(),
            env_status,
            is_running: false,
            is_installing_ai: false,
            progress: 0.0,
            status_text: "Ready to shred".to_string(),
            status_color: ACCENT_CYAN,
            logs,
            last_output_folder: None,
            last_output_files: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx: None,
            logo_texture: None,
        }
    }

    fn ensure_logo_texture(&mut self, ctx: &egui::Context) {
        if self.logo_texture.is_some() {
            return;
        }
        let icon = generate_window_icon();
        let image = ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        self.logo_texture = Some(ctx.load_texture("app_logo", image, TextureOptions::LINEAR));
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
                    PipelineEvent::Done(folder, files) => {
                        self.progress = 1.0;
                        self.status_text = format!("Completed — {} stems ready", files.len());
                        self.status_color = ACCENT_GREEN;
                        self.logs
                            .push(format!("Stems saved to: {}", folder.display()));
                        self.last_output_folder = Some(folder);
                        self.last_output_files = files;
                        finished = true;
                    }
                    PipelineEvent::Error(err) => {
                        self.status_text = "Stopped / Error".to_string();
                        self.status_color = ACCENT_RED;
                        self.logs.push(format!("ERROR: {err}"));
                        finished = true;
                    }
                    PipelineEvent::SetupComplete(res) => {
                        self.is_installing_ai = false;
                        match res {
                            Ok(py) => {
                                self.env_status = check_environment();
                                self.progress = 0.0;
                                self.status_text = "AI Engine installed & ready".to_string();
                                self.status_color = ACCENT_GREEN;
                                self.logs.push(format!("Demucs ready at: {}", py.display()));
                            }
                            Err(err) => {
                                self.progress = 0.0;
                                self.status_text = "AI Engine setup failed".to_string();
                                self.status_color = ACCENT_RED;
                                self.logs.push(format!("SETUP ERROR: {err}"));
                            }
                        }
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.is_running = false;
            self.is_installing_ai = false;
            self.rx = None;
        }
    }

    fn start_ai_setup(&mut self) {
        if self.is_running || self.is_installing_ai {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.is_installing_ai = true;
        self.progress = 0.25;
        self.status_text = "Installing Demucs AI engine...".to_string();
        self.status_color = ACCENT_AMBER;
        self.logs
            .push("--- Setting up isolated AI environment ---".to_string());

        thread::spawn(move || {
            let res = install_demucs_venv(|msg| {
                let _ = tx.send(PipelineEvent::Log(msg.to_string()));
            });
            let _ = tx.send(PipelineEvent::SetupComplete(res));
        });
    }

    fn start_shredding(&mut self) {
        let src = self.source_input.trim().to_string();
        if src.is_empty() {
            self.status_text = "Enter a YouTube URL or pick a local file first.".to_string();
            self.status_color = ACCENT_AMBER;
            return;
        }
        if self.config.output_dir.trim().is_empty() {
            self.status_text = "Choose an output folder first.".to_string();
            self.status_color = ACCENT_AMBER;
            return;
        }

        // Refresh environment right before starting in case Demucs was just installed
        self.env_status = check_environment();
        if self.env_status.demucs_python.is_none() {
            self.status_text = "Demucs is missing — click 'Install AI Engine'.".to_string();
            self.status_color = ACCENT_AMBER;
            self.logs
                .push("Demucs missing. Click 'Install AI Engine' in the top bar.".to_string());
            return;
        }

        self.config.save();
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.is_running = true;
        self.progress = 0.02;
        self.status_text = "Initializing pipeline...".to_string();
        self.status_color = ACCENT_CYAN;
        self.last_output_folder = None;
        self.last_output_files.clear();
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
                let _ = tx.send(PipelineEvent::Done(folder, files));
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
        self.ensure_logo_texture(ctx);
        self.poll_worker();
        if self.is_running || self.is_installing_ai {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        apply_studio_theme(ctx);

        let busy = self.is_running || self.is_installing_ai;

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG_MAIN).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 11.0;

                // 1. Studio Header
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if let Some(tex) = &self.logo_texture {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(38.0))));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("MUSIC SHREDDER")
                                    .font(FontId::proportional(19.0))
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            badge(ui, "STUDIO", ACCENT_BLUE);
                        });
                        ui.label(
                            RichText::new("AI Stem Separator & Audio Converter")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if self.env_status.demucs_python.is_none() {
                            let setup_btn = Button::new(
                                RichText::new(if self.is_installing_ai {
                                    "Installing..."
                                } else {
                                    "Install AI Engine"
                                })
                                .size(11.0)
                                .strong()
                                .color(Color32::BLACK),
                            )
                            .fill(ACCENT_AMBER)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(112.0, 26.0));
                            if ui.add_enabled(!busy, setup_btn).clicked() {
                                self.start_ai_setup();
                            }
                        }
                        status_pill(ui, "Demucs", self.env_status.demucs_python.is_some());
                        status_pill(ui, "yt-dlp", self.env_status.yt_dlp.is_some());
                        status_pill(ui, "FFmpeg", self.env_status.ffmpeg.is_some());
                    });
                });

                // 2. Source & Output Card
                studio_card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 9.0;

                    ui.horizontal(|ui| {
                        let is_url = self.config.source_mode == SourceMode::Url;
                        if pill_toggle(ui, "YouTube / URL", is_url, ACCENT_BLUE).clicked() && !busy
                        {
                            self.config.source_mode = SourceMode::Url;
                            self.source_input.clear();
                        }
                        if pill_toggle(ui, "Local Audio File", !is_url, ACCENT_BLUE).clicked()
                            && !busy
                        {
                            self.config.source_mode = SourceMode::LocalFile;
                            self.source_input.clear();
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new("Paste any track link or pick a local file")
                                    .size(10.5)
                                    .color(TEXT_MUTED),
                            );
                        });
                    });

                    // Source input row
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let is_local = self.config.source_mode == SourceMode::LocalFile;
                        let btn_space = if is_local { 112.0 } else { 0.0 };
                        let input_w = (ui.available_width() - btn_space).max(150.0);

                        let hint = if is_local {
                            "Choose .mp3, .wav, .flac, .m4a, .ogg, .mp4..."
                        } else {
                            "https://youtube.com/watch?v=... or https://youtu.be/..."
                        };

                        ui.add_enabled(
                            !busy,
                            TextEdit::singleline(&mut self.source_input)
                                .hint_text(hint)
                                .margin(Margin::symmetric(10, 7))
                                .desired_width(input_w - 22.0),
                        );

                        if is_local
                            && ui
                                .add_enabled(
                                    !busy,
                                    Button::new("Browse File")
                                        .fill(BG_SURFACE_ALT)
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(104.0, 31.0)),
                                )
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

                    // Output directory row
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let input_w = (ui.available_width() - 112.0).max(150.0);
                        ui.add_enabled(
                            !busy,
                            TextEdit::singleline(&mut self.config.output_dir)
                                .hint_text("Output folder")
                                .margin(Margin::symmetric(10, 6))
                                .desired_width(input_w - 22.0),
                        );

                        if ui
                            .add_enabled(
                                !busy,
                                Button::new("Output Folder")
                                    .fill(BG_SURFACE_ALT)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(104.0, 29.0)),
                            )
                            .clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                        {
                            self.config.output_dir = folder.to_string_lossy().into_owned();
                            self.config.save();
                        }
                    });
                });

                // 3. Preset Cards & Format Strip
                studio_card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 9.0;

                    ui.label(
                        RichText::new("SEPARATION ENGINE")
                            .size(10.0)
                            .strong()
                            .color(TEXT_MUTED),
                    );

                    let card_w = (ui.available_width() - 16.0) / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (preset, title, sub) in [
                            (
                                SeparationPreset::Fast2Stem,
                                "Fast 2-Stem",
                                "Vocals + Instrumental",
                            ),
                            (
                                SeparationPreset::Standard4Stem,
                                "Standard 4-Stem",
                                "Vocals · Drums · Bass · Beat",
                            ),
                            (
                                SeparationPreset::High4Stem,
                                "Studio Pro",
                                "htdemucs_ft · 2x Shifts",
                            ),
                        ] {
                            let selected = self.config.preset == preset;
                            if preset_card(ui, card_w, title, sub, selected).clicked() && !busy {
                                self.config.preset = preset;
                                self.config.save();
                            }
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new("EXPORT FORMAT:")
                                .size(10.0)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        for fmt in AudioFormat::ALL {
                            let active = self.config.output_format == fmt;
                            if pill_toggle(ui, &fmt.ext().to_ascii_uppercase(), active, ACCENT_CYAN)
                                .clicked()
                                && !busy
                            {
                                self.config.output_format = fmt;
                                self.config.save();
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let action_btn = Button::new(
                                RichText::new(if self.is_running {
                                    "PROCESSING..."
                                } else {
                                    "SHRED AUDIO"
                                })
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(if busy { BG_SURFACE_ALT } else { ACCENT_BLUE })
                            .corner_radius(CornerRadius::same(9))
                            .min_size(Vec2::new(136.0, 32.0));

                            if ui.add_enabled(!busy, action_btn).clicked() {
                                self.start_shredding();
                            }
                        });
                    });
                });

                // 4. Progress & Stems Card
                studio_card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&self.status_text)
                                .size(12.5)
                                .strong()
                                .color(self.status_color),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if ui
                                .add_enabled(
                                    self.last_output_folder.is_some(),
                                    Button::new("Open Folder")
                                        .fill(BG_SURFACE_ALT)
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                self.open_output_folder();
                            }

                            if ui
                                .add_enabled(
                                    self.is_running,
                                    Button::new(RichText::new("Cancel").color(ACCENT_RED))
                                        .fill(BG_SURFACE_ALT)
                                        .corner_radius(CornerRadius::same(7)),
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

                    if !self.last_output_files.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            for path in &self.last_output_files {
                                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                                    badge(ui, name, ACCENT_GREEN);
                                }
                            }
                        });
                    }
                });

                // 5. Log Console
                Frame::NONE
                    .fill(BG_INPUT)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .font(FontId::monospace(10.8))
                                        .color(TEXT_MUTED),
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

fn studio_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::NONE
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, add_contents);
}

fn preset_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    selected: bool,
) -> egui::Response {
    let desired = Vec2::new(width.max(120.0), 50.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if selected {
        ACCENT_BLUE.gamma_multiply(0.18)
    } else if resp.hovered() {
        BG_SURFACE_ALT
    } else {
        BG_INPUT
    };
    let border = if selected { ACCENT_CYAN } else { BORDER_SUBTLE };

    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        bg,
        Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 8.0));
    ui.painter().text(
        inner.left_top(),
        egui::Align2::LEFT_TOP,
        title,
        FontId::proportional(12.5),
        if selected { TEXT_PRIMARY } else { TEXT_MUTED },
    );
    ui.painter().text(
        inner.left_bottom(),
        egui::Align2::LEFT_BOTTOM,
        subtitle,
        FontId::proportional(10.0),
        if selected { ACCENT_CYAN } else { TEXT_MUTED },
    );
    resp
}

fn pill_toggle(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(11.0).strong().color(if active {
        Color32::WHITE
    } else {
        TEXT_MUTED
    }))
    .fill(if active {
        accent.gamma_multiply(0.32)
    } else {
        BG_INPUT
    })
    .stroke(Stroke::new(
        1.0_f32,
        if active { accent } else { BORDER_SUBTLE },
    ))
    .corner_radius(CornerRadius::same(7))
    .min_size(Vec2::new(52.0, 26.0));
    ui.add(btn)
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::NONE
        .fill(color.gamma_multiply(0.14))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(FontId::monospace(9.5))
                    .strong()
                    .color(color),
            );
        });
}

fn status_pill(ui: &mut egui::Ui, name: &str, ok: bool) {
    let col = if ok { ACCENT_GREEN } else { ACCENT_AMBER };
    Frame::NONE
        .fill(col.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.45)))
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

fn apply_studio_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_fill = BG_SURFACE;
    v.panel_fill = BG_MAIN;
    v.extreme_bg_color = BG_INPUT;
    v.widgets.inactive.bg_fill = BG_INPUT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.widgets.hovered.bg_fill = BG_SURFACE_ALT;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    v.widgets.active.bg_fill = ACCENT_BLUE;
    v.selection.bg_fill = ACCENT_BLUE.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
    ctx.set_visuals(v);
}
