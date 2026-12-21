mod app;
mod audio;
mod dsp;
mod render;
mod settings;
mod ui;

use eframe::egui;

use crate::app::SoundFftApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SoundFFT")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SoundFFT",
        options,
        Box::new(|_cc| Ok(Box::new(SoundFftApp::default()))),
    )
}
