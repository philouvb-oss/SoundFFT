use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;

use crate::audio::{AudioPlayer, SpscRing};
use crate::dsp::SpectrumPipeline;
use crate::render::SpectrogramRenderer;
use crate::settings::Settings;
use crate::ui::{controls, theme};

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
    audio: Option<AudioPlayer>,
    analysis_ring: Arc<SpscRing>,
    pipeline: SpectrumPipeline,
    spectrogram: Option<SpectrogramRenderer>,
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
            settings,
            view: ViewMode::default(),
            source_label: String::new(),
            loaded_file: None,
            audio,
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
            self.playing = !self.playing;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            let path = file.path();
            self.source_label = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());

            let result: Result<u32, String> = match &self.audio {
                Some(player) => player
                    .play_file(path, Some(Arc::clone(&self.analysis_ring)))
                    .map_err(|error| format!("{error:#}")),
                None => Err("Aucun périphérique de sortie audio disponible".to_owned()),
            };

            match result {
                Ok(sample_rate) => {
                    self.pipeline.set_sample_rate(sample_rate);
                    self.loaded_file = Some(path.to_path_buf());
                    self.error_message = None;
                    self.playing = true;
                }
                Err(error) => {
                    self.error_message = Some(error);
                    self.playing = false;
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fichier", |ui| {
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
                ui.label("SoundFFT 0.1.0-dev");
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
            ViewMode::Spectrum | ViewMode::Surface3d => {
                let message = match self.view {
                    ViewMode::Spectrum => "Le spectre instantané sera affiché ici.",
                    ViewMode::Surface3d => "La surface 3D sera affichée ici.",
                    ViewMode::Spectrogram => unreachable!(),
                };
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.30);
                    ui.heading(self.view.label());
                    ui.label(message);
                    if self.loaded_file.is_none() {
                        ui.add_space(12.0);
                        ui.label("Aucune source chargée — déposez un fichier audio.");
                    }
                });
            }
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let play_text = if self.playing {
                "⏸ Pause"
            } else {
                "▶ Lecture"
            };
            if ui.button(play_text).clicked()
                && let Some(player) = &self.audio
            {
                player.toggle();
                self.playing = !self.playing;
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
                ui.label("Version 0.1.0 — développement en cours.");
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

        egui::Panel::top("top_bar").show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("settings_panel")
            .resizable(true)
            .default_size(280.0)
            .min_size(220.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| controls::show(ui, &mut self.settings));
            });
        egui::Panel::bottom("transport").show(ui, |ui| self.bottom_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| self.center_view(ui));

        if let Some(player) = &self.audio {
            player.set_volume(self.settings.volume);
        }

        self.about_window(&ctx);
    }
}
