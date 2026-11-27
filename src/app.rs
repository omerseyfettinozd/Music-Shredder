use crate::config::{AppConfig, AudioFormat, Quality, StemSet};
use crate::engine::{self, EngineInfo};
use crate::icon::generate_window_icon;
use crate::pipeline::{JobUpdate, ShredRequest, ShredResult, run_pipeline};
use crate::player::StemPlayer;
use crate::theme::{self, *};
use crate::tools::{find_binary, open_in_file_manager, reveal_in_file_manager};
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Vec2,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const MEDIA_EXTS: [&str; 12] = [
    "wav", "mp3", "flac", "m4a", "aac", "ogg", "opus", "aiff", "wma", "mp4", "mkv", "webm",
];

#[derive(Debug, Clone, PartialEq)]
enum JobStatus {
    Queued,
    Running,
    Done,
    Failed(String),
    Cancelled,
}

struct Job {
    id: u64,
    req: ShredRequest,
    title: String,
    status: JobStatus,
    progress: f32,
    stage: String,
    result: Option<ShredResult>,
}

enum Msg {
    Job(u64, JobUpdate),
    JobDone(u64, Result<ShredResult, String>),
    Engine(EngineInfo),
    InstallLog(String),
    InstallDone(Result<(), String>),
}

#[derive(PartialEq)]
enum EngineState {
    Probing,
    Installing,
    Known,
}

pub struct MusicShredderApp {
    config: AppConfig,
    url_input: String,
    jobs: Vec<Job>,
    next_id: u64,
    selected: Option<u64>,
    running: Option<(u64, Arc<AtomicBool>)>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    engine: EngineInfo,
    engine_state: EngineState,
    has_ffmpeg: bool,
    has_ytdlp: bool,
    logs: Vec<String>,
    player: Option<(u64, StemPlayer)>,
    player_error: Option<String>,
    master: f32,
    logo: Option<TextureHandle>,
    toast: Option<(String, Color32)>,
}

impl MusicShredderApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig, initial: Vec<String>) -> Self {
        theme::install(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let probe_tx = tx.clone();
        let ctx = cc.egui_ctx.clone();
        thread::spawn(move || {
            let _ = probe_tx.send(Msg::Engine(engine::probe()));
            ctx.request_repaint();
        });
        let mut app = Self {
            config,
            url_input: String::new(),
            jobs: Vec::new(),
            next_id: 1,
            selected: None,
            running: None,
            tx,
            rx,
            engine: EngineInfo::default(),
            engine_state: EngineState::Probing,
            has_ffmpeg: find_binary("ffmpeg").is_some(),
            has_ytdlp: find_binary("yt-dlp").is_some(),
            logs: vec![format!(
                "Music Shredder v{} started.",
                env!("CARGO_PKG_VERSION")
            )],
            player: None,
            player_error: None,
            master: 0.9,
            logo: None,
            toast: None,
        };
        for src in initial {
            app.enqueue(src);
        }
        app
    }

    fn log(&mut self, line: impl Into<String>) {
        self.logs.push(line.into());
        if self.logs.len() > 2000 {
            self.logs.drain(..500);
        }
    }

    // ── Queue ──────────────────────────────────────────────────────────────

    fn enqueue(&mut self, source: String) {
        let req = ShredRequest {
            source,
            output_dir: PathBuf::from(self.config.output_dir.trim()),
            output_format: self.config.output_format,
            quality: self.config.quality,
            stems: self.config.stems,
            keep_temp: self.config.keep_temp,
        };
        let id = self.next_id;
        self.next_id += 1;
        self.jobs.push(Job {
            id,
            title: req.display_name(),
            req,
            status: JobStatus::Queued,
            progress: 0.0,
            stage: "Queued".into(),
            result: None,
        });
        self.config.save();
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for p in paths {
            let ok = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| MEDIA_EXTS.iter().any(|m| m.eq_ignore_ascii_case(e)));
            if ok {
                self.enqueue(p.to_string_lossy().into_owned());
                added += 1;
            }
        }
        if added == 0 {
            self.toast = Some(("No supported audio/video files in drop.".into(), WARN));
        }
    }

    fn add_url(&mut self) {
        let url = self.url_input.trim().to_string();
        if !crate::downloader::is_valid_url(&url) {
            self.toast = Some(("Paste a full http(s) link.".into(), WARN));
            return;
        }
        if !self.has_ytdlp {
            self.toast = Some(("yt-dlp is not installed; links need it.".into(), WARN));
            return;
        }
        self.enqueue(url);
        self.url_input.clear();
    }

    fn pump_queue(&mut self, ctx: &egui::Context) {
        if self.running.is_some() || !self.engine.ready {
            return;
        }
        let Some(job) = self.jobs.iter_mut().find(|j| j.status == JobStatus::Queued) else {
            return;
        };
        job.status = JobStatus::Running;
        job.stage = "Starting".into();
        let id = job.id;
        let req = job.req.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.running = Some((id, cancel.clone()));
        if self.selected.is_none() {
            self.selected = Some(id);
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.logs.push(format!(
            "-- {} · {} · {} · .{}",
            req.display_name(),
            req.quality.title(),
            req.stems.title(),
            req.output_format.ext()
        ));
        thread::spawn(move || {
            let res = run_pipeline(&req, &cancel, |u| {
                let _ = tx.send(Msg::Job(id, u));
                ctx.request_repaint();
            });
            let _ = tx.send(Msg::JobDone(id, res));
            ctx.request_repaint();
        });
    }

    fn cancel_job(&mut self, id: u64) {
        if let Some((rid, flag)) = &self.running
            && *rid == id
        {
            flag.store(true, Ordering::Relaxed);
            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                j.stage = "Cancelling…".into();
            }
            return;
        }
        self.jobs.retain(|j| j.id != id);
        if self.selected == Some(id) {
            self.selected = None;
        }
    }

    fn start_install(&mut self) {
        if self.engine_state == EngineState::Installing {
            return;
        }
        self.engine_state = EngineState::Installing;
        self.config.show_log = true;
        self.log("-- Installing AI engine (audio-separator, RoFormer, Demucs)");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let tx2 = tx.clone();
            let res = engine::install(|l| {
                let _ = tx2.send(Msg::InstallLog(l.to_string()));
            })
            .map(|_| ());
            let _ = tx.send(Msg::InstallDone(res));
            let _ = tx.send(Msg::Engine(engine::probe()));
        });
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Job(id, update) => {
                    let mut log_line = None;
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                        match update {
                            JobUpdate::Title(t) => j.title = t,
                            JobUpdate::Progress { overall, stage } => {
                                j.progress = overall;
                                if j.stage != "Cancelling…" {
                                    j.stage = stage;
                                }
                            }
                            JobUpdate::Log(l) => log_line = Some(l),
                        }
                    }
                    if let Some(l) = log_line {
                        self.log(l);
                    }
                }
                Msg::JobDone(id, res) => {
                    self.running = None;
                    let mut line = String::new();
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                        match res {
                            Ok(r) => {
                                line = format!("Done: {} -> {}", r.title, r.folder.display());
                                j.title = r.title.clone();
                                j.status = JobStatus::Done;
                                j.progress = 1.0;
                                j.stage = format!("{} stems", r.stems.len());
                                j.result = Some(r);
                            }
                            Err(e) if e.contains("Cancelled") => {
                                j.status = JobStatus::Cancelled;
                                j.stage = "Cancelled".into();
                            }
                            Err(e) => {
                                line = format!("Failed: {}: {e}", j.title);
                                j.stage = "Failed".into();
                                j.status = JobStatus::Failed(e);
                            }
                        }
                    }
                    if !line.is_empty() {
                        self.log(line);
                    }
                }
                Msg::Engine(info) => {
                    if let Some(err) = &info.error
                        && !info.ready
                    {
                        self.log(format!("Engine: {err}"));
                    } else if info.ready {
                        self.log(format!(
                            "Engine ready · {} {}",
                            info.device,
                            if info.cuda { "(CUDA)" } else { "" }
                        ));
                    }
                    self.engine = info;
                    if self.engine_state != EngineState::Installing {
                        self.engine_state = EngineState::Known;
                    }
                }
                Msg::InstallLog(l) => self.log(l),
                Msg::InstallDone(res) => {
                    self.engine_state = EngineState::Known;
                    match res {
                        Ok(()) => self.toast = Some(("AI engine installed.".into(), OK)),
                        Err(e) => {
                            self.log(format!("Install failed: {e}"));
                            self.toast = Some(("Engine install failed — see log.".into(), DANGER));
                        }
                    }
                }
            }
        }
    }

    fn ensure_player(&mut self, id: u64) {
        if self.player.as_ref().is_some_and(|(pid, _)| *pid == id) {
            return;
        }
        self.player = None;
        self.player_error = None;
        let Some(r) = self
            .jobs
            .iter()
            .find(|j| j.id == id)
            .and_then(|j| j.result.as_ref())
        else {
            return;
        };
        let paths = r.stems.iter().map(|s| s.path.clone()).collect();
        match StemPlayer::load(paths, r.duration) {
            Ok(p) => {
                p.set_master(self.master);
                self.player = Some((id, p));
            }
            Err(e) => self.player_error = Some(e),
        }
    }

    // ── UI ─────────────────────────────────────────────────────────────────

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            if let Some(tex) = &self.logo {
                ui.add(egui::Image::new((tex.id(), Vec2::splat(26.0))));
            }
            ui.label(RichText::new("Music Shredder").size(FS_TITLE).strong());
            ui.label(caption(format!("v{}", env!("CARGO_PKG_VERSION"))));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let log_label = if self.config.show_log {
                    "Hide log"
                } else {
                    "Log"
                };
                if ghost_button(ui, log_label).clicked() {
                    self.config.show_log = !self.config.show_log;
                    self.config.save();
                }
                ui.add_space(SP_2);
                self.engine_badge(ui);
                tool_badge(ui, "yt-dlp", self.has_ytdlp);
                tool_badge(ui, "FFmpeg", self.has_ffmpeg);
            });
        });
    }

    fn engine_badge(&mut self, ui: &mut egui::Ui) {
        match self.engine_state {
            EngineState::Probing => {
                ui.spinner();
                ui.label(caption("Checking AI engine…"));
            }
            EngineState::Installing => {
                ui.spinner();
                ui.label(
                    RichText::new("Installing AI engine…")
                        .size(FS_CAPTION)
                        .color(WARN),
                );
            }
            EngineState::Known if self.engine.ready => {
                let (txt, col) = if self.engine.cuda {
                    (format!("{} · CUDA", short_gpu(&self.engine.device)), OK)
                } else {
                    ("CPU mode (slow)".to_string(), WARN)
                };
                ui.label(RichText::new(txt).size(FS_CAPTION).color(col))
                    .on_hover_text("AI engine: audio-separator (RoFormer + Demucs)");
                status_dot(ui, col);
            }
            EngineState::Known => {
                if primary_button(ui, "Install AI engine", true, 150.0)
                    .on_hover_text(
                        "Creates an isolated Python env and downloads models on first use (up to ~3.5 GB)",
                    )
                    .clicked()
                {
                    self.start_install();
                }
                ui.label(RichText::new("Engine missing").size(FS_CAPTION).color(WARN));
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, hovering_files: bool) {
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = SP_2;

        section_label(ui, "Source");
        // Drop zone
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 104.0), Sense::click());
        let hot = hovering_files || resp.hovered();
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(R_CARD),
            if hot {
                ACCENT.gamma_multiply(0.08)
            } else {
                BG_SUNKEN
            },
            Stroke::NONE,
            StrokeKind::Inside,
        );
        dashed_rect(p, rect.shrink(0.5), if hot { ACCENT } else { LINE_STRONG });
        p.text(
            rect.center() - Vec2::new(0.0, 10.0),
            egui::Align2::CENTER_CENTER,
            if hovering_files {
                "Release to add"
            } else {
                "Drop songs or videos here"
            },
            egui::FontId::proportional(FS_BODY),
            if hot { TEXT } else { TEXT_DIM },
        );
        p.text(
            rect.center() + Vec2::new(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            "or click to browse · batch supported",
            egui::FontId::proportional(FS_CAPTION),
            TEXT_FAINT,
        );
        if resp.clicked()
            && let Some(files) = rfd::FileDialog::new()
                .add_filter("Audio / Video", &MEDIA_EXTS)
                .pick_files()
        {
            self.add_paths(files);
        }

        ui.horizontal(|ui| {
            let edit = ui.add(
                TextEdit::singleline(&mut self.url_input)
                    .hint_text("Paste a YouTube / SoundCloud link")
                    .margin(Margin::symmetric(SP_2 as i8, 7))
                    .desired_width(w - 64.0),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ghost_button(ui, "Add").clicked() || enter {
                self.add_url();
            }
        });

        ui.add_space(SP_3);
        section_label(ui, "Quality");
        for q in Quality::ALL {
            if option_card(ui, q.title(), q.blurb(), self.config.quality == q, w).clicked() {
                self.config.quality = q;
                self.config.save();
            }
        }

        ui.add_space(SP_3);
        section_label(ui, "Stems");
        if segmented(
            ui,
            &mut self.config.stems,
            &StemSet::ALL.map(|s| (s, s.title())),
            true,
        ) {
            self.config.save();
        }
        ui.label(caption(self.config.stems.blurb()));

        ui.add_space(SP_3);
        section_label(ui, "Export");
        if segmented(
            ui,
            &mut self.config.output_format,
            &AudioFormat::ALL.map(|f| (f, f.ext())),
            true,
        ) {
            self.config.save();
        }
        ui.label(caption(self.config.output_format.detail()));

        ui.horizontal(|ui| {
            let folder = PathBuf::from(&self.config.output_dir);
            let short = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.config.output_dir.clone());
            ui.label(
                RichText::new(format!("Output: {short}"))
                    .size(FS_CAPTION)
                    .color(TEXT_DIM),
            )
            .on_hover_text(&self.config.output_dir);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_button(ui, "Change").clicked()
                    && let Some(f) = rfd::FileDialog::new()
                        .set_directory(&self.config.output_dir)
                        .pick_folder()
                {
                    self.config.output_dir = f.to_string_lossy().into_owned();
                    self.config.save();
                }
                if ghost_button(ui, "Open").clicked() {
                    let _ = std::fs::create_dir_all(&folder);
                    open_in_file_manager(&folder);
                }
            });
        });

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let queued = self
                .jobs
                .iter()
                .filter(|j| j.status == JobStatus::Queued)
                .count();
            let hint = if self.engine_state == EngineState::Probing {
                "Checking the AI engine…"
            } else if !self.engine.ready {
                "Install the AI engine to start."
            } else if self.running.is_some() {
                "Processing — new songs join the queue."
            } else if queued == 0 {
                "Settings apply to songs you add next."
            } else {
                "Queued songs start automatically."
            };
            ui.label(caption(hint));
        });
    }

    fn queue_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Queue").size(FS_TITLE).strong());
            let done = self
                .jobs
                .iter()
                .filter(|j| j.status == JobStatus::Done)
                .count();
            ui.label(caption(format!(
                "{} songs · {} done",
                self.jobs.len(),
                done
            )));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let finished = self
                    .jobs
                    .iter()
                    .any(|j| !matches!(j.status, JobStatus::Queued | JobStatus::Running));
                if finished && ghost_button(ui, "Clear finished").clicked() {
                    self.jobs
                        .retain(|j| matches!(j.status, JobStatus::Queued | JobStatus::Running));
                    if let Some(sel) = self.selected
                        && !self.jobs.iter().any(|j| j.id == sel)
                    {
                        self.selected = None;
                        self.player = None;
                    }
                }
            });
        });

        let mut action: Option<(u64, &'static str)> = None;
        ScrollArea::vertical()
            .id_salt("queue")
            .max_height(ui.available_height())
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for job in &self.jobs {
                    let selected = self.selected == Some(job.id);
                    // The row's own click sense is registered before its children,
                    // so the Cancel / Folder / Retry buttons stay clickable on top.
                    let resp = ui
                        .scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
                            card_frame()
                                .fill(if selected { BG_RAISED } else { BG_PANEL })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if selected { LINE_STRONG } else { LINE },
                                ))
                                .inner_margin(Margin::symmetric(SP_3 as i8, SP_2 as i8 + 2))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (col, label) = match &job.status {
                                            JobStatus::Queued => (TEXT_FAINT, "Queued".to_string()),
                                            JobStatus::Running => (ACCENT, job.stage.clone()),
                                            JobStatus::Done => (OK, job.stage.clone()),
                                            JobStatus::Failed(_) => (DANGER, "Failed".to_string()),
                                            JobStatus::Cancelled => {
                                                (TEXT_FAINT, "Cancelled".to_string())
                                            }
                                        };
                                        status_dot(ui, col);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&job.title)
                                                        .size(FS_BODY)
                                                        .strong(),
                                                )
                                                .truncate(),
                                            );
                                            ui.label(caption(format!(
                                                "{} · {} · .{}",
                                                job.req.quality.title(),
                                                job.req.stems.title(),
                                                job.req.output_format.ext()
                                            )));
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                match job.status {
                                                    JobStatus::Queued | JobStatus::Running => {
                                                        if ghost_button(ui, "Cancel").clicked() {
                                                            action = Some((job.id, "cancel"));
                                                        }
                                                    }
                                                    JobStatus::Done => {
                                                        if ghost_button(ui, "Folder").clicked() {
                                                            action = Some((job.id, "open"));
                                                        }
                                                    }
                                                    _ => {
                                                        if ghost_button(ui, "Retry").clicked() {
                                                            action = Some((job.id, "retry"));
                                                        }
                                                    }
                                                }
                                                let right = if job.status == JobStatus::Running {
                                                    format!("{:.0}%", job.progress * 100.0)
                                                } else {
                                                    String::new()
                                                };
                                                ui.label(
                                                    RichText::new(right)
                                                        .size(FS_CAPTION)
                                                        .monospace()
                                                        .color(TEXT_DIM),
                                                );
                                                ui.label(
                                                    RichText::new(label)
                                                        .size(FS_CAPTION)
                                                        .color(col),
                                                );
                                            },
                                        );
                                    });
                                    if job.status == JobStatus::Running {
                                        thin_progress(ui, job.progress, ACCENT);
                                    }
                                    if let JobStatus::Failed(e) = &job.status {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(e).size(FS_CAPTION).color(DANGER),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(e);
                                    }
                                })
                        })
                        .response;
                    if resp.clicked() {
                        action = Some((job.id, "select"));
                    }
                    ui.add_space(SP_1);
                }
            });

        if let Some((id, what)) = action {
            match what {
                "cancel" => self.cancel_job(id),
                "open" => {
                    if let Some(r) = self
                        .jobs
                        .iter()
                        .find(|j| j.id == id)
                        .and_then(|j| j.result.as_ref())
                    {
                        open_in_file_manager(&r.folder);
                    }
                }
                "retry" => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                        j.status = JobStatus::Queued;
                        j.progress = 0.0;
                        j.stage = "Queued".into();
                    }
                }
                _ => self.selected = Some(id),
            }
        }
    }

    fn mixer_panel(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected else {
            return;
        };
        let has_result = self.jobs.iter().any(|j| j.id == id && j.result.is_some());
        if !has_result {
            return;
        }
        self.ensure_player(id);
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        let Some(result) = job.result.as_ref() else {
            return;
        };

        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Transport
            ui.horizontal(|ui| {
                let playing = self.player.as_ref().is_some_and(|(_, p)| p.is_playing());
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                ui.painter().circle_filled(
                    rect.center(),
                    18.0,
                    if resp.hovered() {
                        ACCENT.gamma_multiply(0.85)
                    } else {
                        ACCENT
                    },
                );
                draw_play_icon(ui.painter(), rect.center(), playing);
                if resp.on_hover_text("Play / pause (Space)").clicked()
                    && let Some((_, p)) = &mut self.player
                {
                    p.toggle();
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        egui::Label::new(RichText::new(&result.title).size(FS_TITLE).strong())
                            .truncate(),
                    );
                    let pos = self.player.as_ref().map_or(0.0, |(_, p)| p.position());
                    ui.label(
                        RichText::new(format!("{} / {}", fmt_time(pos), fmt_time(result.duration)))
                            .size(FS_CAPTION)
                            .monospace()
                            .color(TEXT_DIM),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, "Open folder").clicked() {
                        open_in_file_manager(&result.folder);
                    }
                    let resp = ui.add(
                        egui::Slider::new(&mut self.master, 0.0..=1.0)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if resp.changed()
                        && let Some((_, p)) = &self.player
                    {
                        p.set_master(self.master);
                    }
                    ui.label(caption("Master"));
                });
            });
            if let Some(err) = &self.player_error {
                ui.label(
                    RichText::new(format!("Playback unavailable: {err}"))
                        .size(FS_CAPTION)
                        .color(WARN),
                );
            }
            ui.add_space(SP_2);

            // Stem rows
            let pos = self.player.as_ref().map_or(0.0, |(_, p)| p.position());
            let dur = result.duration.max(0.001);
            let mut seek_to = None;
            let mut mix_changed = false;
            ScrollArea::vertical().id_salt("stems").show(ui, |ui| {
                for (i, stem) in result.stems.iter().enumerate() {
                    let color = stem_color(&stem.name);
                    ui.horizontal(|ui| {
                        ui.set_height(STEM_ROW_H);
                        // Label column
                        ui.allocate_ui_with_layout(
                            Vec2::new(150.0, STEM_ROW_H),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.add_space(SP_1);
                                ui.horizontal(|ui| {
                                    let (r, _) = ui
                                        .allocate_exact_size(Vec2::new(3.0, 14.0), Sense::hover());
                                    ui.painter().rect_filled(r, CornerRadius::same(1), color);
                                    ui.label(
                                        RichText::new(capitalize(&stem.name))
                                            .size(FS_BODY)
                                            .strong(),
                                    );
                                });
                                if let Some((_, p)) = &mut self.player
                                    && let Some(ch) = p.channels.get_mut(i)
                                {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = SP_1;
                                        if toggle_chip(ui, "M", ch.mute, DANGER, "Mute").clicked() {
                                            ch.mute = !ch.mute;
                                            mix_changed = true;
                                        }
                                        if toggle_chip(ui, "S", ch.solo, WARN, "Solo").clicked() {
                                            ch.solo = !ch.solo;
                                            mix_changed = true;
                                        }
                                        ui.spacing_mut().slider_width = 70.0;
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut ch.volume, 0.0..=1.5)
                                                    .show_value(false),
                                            )
                                            .on_hover_text("Stem volume")
                                            .changed()
                                        {
                                            mix_changed = true;
                                        }
                                    });
                                }
                            },
                        );
                        // Waveform
                        let w = ui.available_width() - 52.0;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(w.max(80.0), STEM_ROW_H - 6.0),
                            Sense::click_and_drag(),
                        );
                        let muted = self.player.as_ref().is_some_and(|(_, p)| {
                            let any_solo = p.channels.iter().any(|c| c.solo);
                            p.channels
                                .get(i)
                                .is_some_and(|c| if any_solo { !c.solo } else { c.mute })
                        });
                        draw_waveform(ui.painter(), rect, &stem.peaks, color, muted, pos / dur);
                        if (resp.clicked() || resp.dragged())
                            && let Some(pt) = resp.interact_pointer_pos()
                        {
                            seek_to =
                                Some(((pt.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * dur);
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Show").size(FS_BODY)).frame(false),
                            )
                            .on_hover_text(format!("Show in folder: {}", stem.path.display()))
                            .clicked()
                        {
                            reveal_in_file_manager(&stem.path);
                        }
                    });
                }
            });
            if let Some((_, p)) = &mut self.player {
                if mix_changed {
                    p.apply_mix();
                }
                if let Some(t) = seek_to {
                    p.seek(t);
                }
            }
        });
    }

    fn empty_state(&self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.22);
            ui.label(
                RichText::new("Split any song into studio stems")
                    .size(FS_DISPLAY)
                    .strong(),
            );
            ui.add_space(SP_2);
            ui.label(
                RichText::new(
                    "Drop audio or video files on the window, or paste a link on the left.",
                )
                .color(TEXT_DIM),
            );
            ui.add_space(SP_5);
            for (head, body) in [
                (
                    "RoFormer vocals",
                    "The models that top community leaderboards, not just Demucs.",
                ),
                (
                    "Lossless chain",
                    "32-bit float processing, 24-bit FLAC/WAV or 320 kbps export.",
                ),
                (
                    "Built-in mixer",
                    "Audition stems with solo, mute and per-stem volume.",
                ),
            ] {
                ui.label(RichText::new(head).size(FS_BODY).strong().color(TEXT));
                ui.label(caption(body));
                ui.add_space(SP_2);
            }
        });
    }
}

impl eframe::App for MusicShredderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.logo.is_none() {
            let icon = generate_window_icon();
            let image = ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            self.logo = Some(ctx.load_texture("logo", image, TextureOptions::LINEAR));
        }
        self.poll();
        self.pump_queue(ctx);

        let (dropped, hovering) = ctx.input(|i| {
            (
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>(),
                !i.raw.hovered_files.is_empty(),
            )
        });
        if !dropped.is_empty() {
            self.add_paths(dropped);
        }
        // Space = play/pause. Consume the key before any widget sees it, so it
        // never also "presses" the last clicked button (Cancel, Retry, ...).
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space))
            && let Some((_, p)) = &mut self.player
        {
            p.toggle();
        }

        let playing = self.player.as_ref().is_some_and(|(_, p)| p.is_playing());
        if self.running.is_some() || self.engine_state != EngineState::Known || playing {
            ctx.request_repaint_after(Duration::from_millis(if playing { 33 } else { 150 }));
        } else if self.player.is_some() {
            // Paused mixer: seeks and mute/solo land on the audio thread a few
            // ms after the click, so keep the transport display fresh.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        // A click changes state while this frame is already being drawn; paint
        // once more so the result shows immediately even when the app is idle.
        if ctx
            .input(|i| i.pointer.any_released() || i.pointer.any_pressed() || !i.events.is_empty())
        {
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("top")
            .exact_height(52.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_PANEL)
                    .inner_margin(Margin::symmetric(SP_4 as i8, 0))
                    .stroke(Stroke::new(1.0_f32, LINE)),
            )
            .show(ctx, |ui| self.top_bar(ui));

        if self.config.show_log {
            egui::TopBottomPanel::bottom("log")
                .resizable(true)
                .default_height(170.0)
                .frame(
                    egui::Frame::NONE
                        .fill(BG_SUNKEN)
                        .inner_margin(Margin::same(SP_3 as i8))
                        .stroke(Stroke::new(1.0_f32, LINE)),
                )
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .monospace()
                                        .size(FS_CAPTION)
                                        .color(TEXT_DIM),
                                );
                            }
                        });
                });
        }

        egui::SidePanel::left("side")
            .exact_width(SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(BG_PANEL)
                    .inner_margin(Margin::same(SP_4 as i8))
                    .stroke(Stroke::new(1.0_f32, LINE)),
            )
            .show(ctx, |ui| self.sidebar(ui, hovering));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_APP)
                    .inner_margin(Margin::same(SP_4 as i8)),
            )
            .show(ctx, |ui| {
                if let Some((msg, col)) = self.toast.clone() {
                    ui.horizontal(|ui| {
                        status_dot(ui, col);
                        ui.label(RichText::new(msg).size(FS_CAPTION).color(col));
                        if ui.small_button("×").clicked() {
                            self.toast = None;
                        }
                    });
                }
                if self.jobs.is_empty() {
                    self.empty_state(ui);
                    return;
                }
                let has_mixer = self
                    .selected
                    .and_then(|id| self.jobs.iter().find(|j| j.id == id))
                    .is_some_and(|j| j.result.is_some());
                let queue_h = if has_mixer {
                    (ui.available_height() * 0.36).max(140.0)
                } else {
                    ui.available_height()
                };
                ui.allocate_ui(Vec2::new(ui.available_width(), queue_h), |ui| {
                    self.queue_panel(ui);
                });
                if has_mixer {
                    ui.add_space(SP_3);
                    self.mixer_panel(ui);
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some((_, c)) = &self.running {
            c.store(true, Ordering::Relaxed);
        }
        self.config.save();
    }
}

// ── Painting helpers ─────────────────────────────────────────────────────

fn tool_badge(ui: &mut egui::Ui, name: &str, ok: bool) {
    let col = if ok { TEXT_DIM } else { WARN };
    ui.label(RichText::new(name).size(FS_CAPTION).color(col))
        .on_hover_text(if ok { "Found" } else { "Not found on PATH" });
    status_dot(ui, if ok { OK } else { WARN });
}

fn short_gpu(name: &str) -> String {
    name.replace("NVIDIA ", "")
        .replace("GeForce ", "")
        .replace(" Laptop GPU", " Laptop")
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn dashed_rect(p: &egui::Painter, r: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    for w in corners.windows(2) {
        p.extend(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 6.0, 4.0));
    }
}

fn draw_play_icon(p: &egui::Painter, c: egui::Pos2, playing: bool) {
    if playing {
        for dx in [-4.0, 4.0] {
            p.rect_filled(
                egui::Rect::from_center_size(c + Vec2::new(dx, 0.0), Vec2::new(4.0, 13.0)),
                CornerRadius::same(1),
                ACCENT_TEXT,
            );
        }
    } else {
        p.add(egui::Shape::convex_polygon(
            vec![
                c + Vec2::new(-4.0, -7.0),
                c + Vec2::new(7.0, 0.0),
                c + Vec2::new(-4.0, 7.0),
            ],
            ACCENT_TEXT,
            Stroke::NONE,
        ));
    }
}

fn draw_waveform(
    p: &egui::Painter,
    rect: egui::Rect,
    peaks: &[(f32, f32)],
    color: Color32,
    muted: bool,
    playhead: f32,
) {
    p.rect_filled(rect, CornerRadius::same(R_CONTROL), BG_SUNKEN);
    if peaks.is_empty() {
        return;
    }
    let cols = rect.width().max(1.0) as usize;
    let mid = rect.center().y;
    let half = rect.height() * 0.46;
    let played_x = rect.left() + rect.width() * playhead.clamp(0.0, 1.0);
    let base = if muted {
        TEXT_FAINT.gamma_multiply(0.5)
    } else {
        color
    };
    for x in 0..cols {
        let a = x * peaks.len() / cols;
        let b = ((x + 1) * peaks.len() / cols).max(a + 1).min(peaks.len());
        let (mut lo, mut hi) = (0.0_f32, 0.0_f32);
        for &(l, h) in &peaks[a..b] {
            lo = lo.min(l);
            hi = hi.max(h);
        }
        let px = rect.left() + x as f32 + 0.5;
        let col = if px <= played_x {
            base
        } else {
            base.gamma_multiply(0.45)
        };
        let top = mid - hi.clamp(0.0, 1.0) * half;
        let bot = mid - lo.clamp(-1.0, 0.0) * half;
        p.line_segment(
            [egui::pos2(px, top), egui::pos2(px, bot.max(top + 1.0))],
            Stroke::new(1.0_f32, col),
        );
    }
    if playhead > 0.0 {
        p.line_segment(
            [
                egui::pos2(played_x, rect.top()),
                egui::pos2(played_x, rect.bottom()),
            ],
            Stroke::new(1.5_f32, TEXT),
        );
    }
}
