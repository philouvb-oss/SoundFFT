use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;

use crate::audio::{AudioPlayer, MicrophoneCapture, SpscRing};
use crate::dsp::SpectrumPipeline;
use crate::render::{SpectrogramRenderer, Surface3dRenderer, spectrum};
use crate::settings::Settings;
use crate::ui::{controls, theme};

const AUDIO_EXTENSIONS: [&str; 9] = [
    "wav", "flac", "mp3", "ogg", "aac", "m4a", "mp4", "aif", "aiff",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Spectrogram,
    Spectrum,
    Surface3d,
}

impl ViewMode {
    fn label(self) -> &'static str {
        match self {
            Self::Spectrogram => "Spectrogramme",
            Self::Spectrum => "Spectre",
            Self::Surface3d => "3D",
        }
    }
}

pub struct SoundFftApp {
    settings: Settings,
    view: ViewMode,
    source_label: String,
    loaded_file: Option<PathBuf>,
    http_url: String,
    export_path: String,
    audio: Option<AudioPlayer>,
    microphone: Option<MicrophoneCapture>,
    analysis_ring: Arc<SpscRing>,
    pipeline: SpectrumPipeline,
    spectrogram: Option<SpectrogramRenderer>,
    surface: Surface3dRenderer,
    error_message: Option<String>,
    playing: bool,
    fullscreen: bool,
    show_about: bool,
    last_frame: Option<Instant>,
    fps: f32,
}

impl Default for SoundFftApp {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundFftApp {
    pub fn new() -> Self {
        let audio = match AudioPlayer::new() {
            Ok(player) => Some(player),
            Err(error) => {
                eprintln!("Sortie audio indisponible : {error:#}");
                None
            }
        };

        let settings = Settings::default();
        Self {
            pipeline: SpectrumPipeline::new(&settings),
            spectrogram: None,
            surface: Surface3dRenderer::default(),
            settings,
            view: ViewMode::default(),
            source_label: String::new(),
            loaded_file: None,
            http_url: String::new(),
            export_path: "soundfft.png".to_owned(),
            audio,
            microphone: None,
            analysis_ring: Arc::new(SpscRing::new(1 << 16)),
            error_message: None,
            playing: false,
            fullscreen: false,
            show_about: false,
            last_frame: None,
            fps: 0.0,
        }
    }

    fn track_fps(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last_frame {
            let delta = now.duration_since(last).as_secs_f32();
            if delta > 0.0 {
                self.fps = 1.0 / delta;
            }
        }
        self.last_frame = Some(now);
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        let (f11, space) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::F11),
                input.key_pressed(egui::Key::Space),
            )
        });

        if f11 {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }
        if space {
            self.toggle_playback();
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            self.open_path(file.path());
        }
    }

    fn open_file_dialog(&mut self) {
        let file = rfd::FileDialog::new()
            .set_title("Ouvrir un fichier audio")
            .add_filter("Fichiers audio", &AUDIO_EXTENSIONS)
            .add_filter("Tous les fichiers", &["*"])
            .pick_file();
        // Annulation : la source en cours reste inchangée.
        if let Some(path) = file {
            self.open_path(&path);
        }
    }

    fn open_path(&mut self, path: &Path) {
        let label = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.start_file(path, label);
    }

    fn prepare_new_source(&mut self) -> Arc<SpscRing> {
        if let Some(player) = &self.audio {
            player.stop();
        }
        self.microphone = None;
        self.analysis_ring = Arc::new(SpscRing::new(1 << 16));
        self.pipeline.reset();
        self.playing = false;
        Arc::clone(&self.analysis_ring)
    }

    fn start_file(&mut self, path: &Path, label: String) {
        let ring = self.prepare_new_source();
        self.source_label = label;
        self.loaded_file = Some(path.to_path_buf());

        let result: Result<u32, String> = match &self.audio {
            Some(player) => player
                .play_file(path, Some(ring))
                .map_err(|error| format!("{error:#}")),
            None => Err("Aucun périphérique de sortie audio disponible".to_owned()),
        };
        self.finish_source(result);
    }

    fn start_http(&mut self) {
        let url = self.http_url.trim().to_owned();
        if url.is_empty() {
            self.error_message = Some("Saisissez une URL audio".to_owned());
            self.playing = false;
            return;
        }

        let ring = self.prepare_new_source();
        self.source_label = url.clone();
        self.loaded_file = None;

        let result: Result<u32, String> = match &self.audio {
            Some(player) => player
                .play_http(&url, Some(ring))
                .map_err(|error| format!("{error:#}")),
            None => Err("Aucun périphérique de sortie audio disponible".to_owned()),
        };
        self.finish_source(result);
    }

    fn start_microphone(&mut self) {
        let ring = self.prepare_new_source();
        match MicrophoneCapture::start(ring) {
            Ok(capture) => {
                self.pipeline.set_sample_rate(capture.sample_rate());
                self.source_label = format!("Microphone : {}", capture.name());
                self.loaded_file = None;
                self.error_message = None;
                self.microphone = Some(capture);
                self.playing = true;
            }
            Err(error) => {
                self.error_message = Some(format!("{error:#}"));
                self.source_label.clear();
                self.playing = false;
            }
        }
    }

    fn finish_source(&mut self, result: Result<u32, String>) {
        match result {
            Ok(sample_rate) => {
                self.pipeline.set_sample_rate(sample_rate);
                self.error_message = None;
                self.playing = true;
            }
            Err(error) => {
                self.error_message = Some(error);
                self.playing = false;
            }
        }
    }

    fn toggle_playback(&mut self) {
        if self.microphone.is_some() {
            self.microphone = None;
            self.playing = false;
            return;
        }
        if let Some(player) = &self.audio {
            player.toggle();
            self.playing = !self.playing;
        }
    }

    fn sources_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sources");
        if ui.button("📂 Ouvrir un fichier…").clicked() {
            self.open_file_dialog();
        }
        ui.label("ou glissez un fichier audio dans la fenêtre.");
        ui.add_space(6.0);
        if ui.button("🎤 Microphone").clicked() {
            self.start_microphone();
        }
        ui.add_space(6.0);
        ui.label("Flux HTTP(S) audio");
        ui.text_edit_singleline(&mut self.http_url);
        if ui.button("Charger le flux").clicked() {
            self.start_http();
        }

        ui.separator();
        ui.heading("Export");
        ui.text_edit_singleline(&mut self.export_path);
        if ui.button("Exporter le spectrogramme (PNG)").clicked() {
            self.export_png();
        }
        ui.separator();
        controls::show(ui, &mut self.settings);
    }

    fn export_png(&mut self) {
        let path = Path::new(&self.export_path);
        let result: Result<(), String> = match &self.spectrogram {
            Some(renderer) => renderer
                .export_png(path)
                .map_err(|error| format!("{error:#}")),
            None => Err("Affichez le spectrogramme avant de l'exporter".to_owned()),
        };
        match result {
            Ok(()) => self.error_message = None,
            Err(error) => self.error_message = Some(error),
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fichier", |ui| {
                if ui.button("Ouvrir un fichier…").clicked() {
                    ui.close();
                    self.open_file_dialog();
                }
                ui.label("Glissez un fichier dans la fenêtre");
                ui.separator();
                if ui.button("Quitter").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.menu_button("Vue", |ui| {
                for view in [
                    ViewMode::Spectrogram,
                    ViewMode::Spectrum,
                    ViewMode::Surface3d,
                ] {
                    ui.selectable_value(&mut self.view, view, view.label());
                }
                ui.separator();
                if ui.button("Plein écran (F11)").clicked() {
                    self.fullscreen = !self.fullscreen;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
            });

            ui.menu_button("Paramètres", |ui| {
                ui.radio_value(
                    &mut self.settings.theme,
                    crate::settings::Theme::Dark,
                    "Sombre",
                );
                ui.radio_value(
                    &mut self.settings.theme,
                    crate::settings::Theme::Light,
                    "Clair",
                );
            });

            ui.menu_button("Aide", |ui| {
                if ui.button("À propos").clicked() {
                    self.show_about = true;
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(concat!("SoundFFT ", env!("CARGO_PKG_VERSION")));
            });
        });
    }

    fn center_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for view in [
                ViewMode::Spectrogram,
                ViewMode::Spectrum,
                ViewMode::Surface3d,
            ] {
                ui.selectable_value(&mut self.view, view, view.label());
            }
        });
        ui.separator();

        if let Some(error) = &self.error_message {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }

        match self.view {
            ViewMode::Spectrogram => {
                let renderer = self.spectrogram.get_or_insert_with(|| {
                    SpectrogramRenderer::new(ui.ctx(), self.settings.colormap)
                });
                renderer.show(ui, &self.pipeline, &self.settings);
            }
            ViewMode::Spectrum => spectrum::show(ui, &self.pipeline, &self.settings),
            ViewMode::Surface3d => self.surface.show(ui, &self.pipeline, &self.settings),
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let play_text = if self.microphone.is_some() {
                "⏹ Arrêter"
            } else if self.playing {
                "⏸ Pause"
            } else {
                "▶ Lecture"
            };
            if ui.button(play_text).clicked() {
                self.toggle_playback();
            }
            ui.label(format!(
                "Source : {}",
                if self.source_label.is_empty() {
                    "aucune"
                } else {
                    &self.source_label
                }
            ));
            ui.separator();
            ui.label(format!("FFT : {}", self.settings.fft_size));
            ui.label(format!("{} Hz", self.pipeline.sample_rate()));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{:.0} FPS", self.fps));
            });
        });
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("À propos")
            .open(&mut self.show_about)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("SoundFFT");
                ui.label("Visualiseur FFT temps réel basé sur egui.");
                ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
                ui.hyperlink("https://github.com/philouvb-oss/SoundFFT");
            });
    }
}

impl eframe::App for SoundFftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        theme::apply(&ctx, self.settings.theme);
        self.track_fps();
        self.handle_input(&ctx);
        self.handle_dropped_files(&ctx);
        self.pipeline.update(&self.analysis_ring, &self.settings);
        // egui ne redessine que sur événement : pendant la lecture ou la
        // capture, il faut le demander pour que l'affichage avance.
        if self.playing {
            ctx.request_repaint();
        }

        egui::Panel::top("top_bar").show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("settings_panel")
            .resizable(true)
            .default_size(280.0)
            .min_size(220.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.sources_panel(ui));
            });
        egui::Panel::bottom("transport").show(ui, |ui| self.bottom_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| self.center_view(ui));

        if let Some(player) = &self.audio {
            player.set_volume(self.settings.volume);
        }

        self.about_window(&ctx);
    }
}
