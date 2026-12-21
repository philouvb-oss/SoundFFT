// Pas de fenêtre console à côté de l'application sous Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
        event_loop_builder: event_loop_builder(),
        ..Default::default()
    };

    eframe::run_native(
        "SoundFFT",
        options,
        Box::new(|_cc| Ok(Box::new(SoundFftApp::default()))),
    )
}

/// Contournement : winit 0.30 ne gère pas le glisser-déposer de fichiers sous
/// Wayland. On passe donc par X11 (XWayland) quand un serveur X est disponible.
/// À retirer lorsque winit/eframe prendront en charge le dépôt sous Wayland.
#[cfg(target_os = "linux")]
fn event_loop_builder() -> Option<eframe::EventLoopBuilderHook> {
    use winit::platform::x11::EventLoopBuilderExtX11;

    // Sans serveur X, on laisse winit démarrer en Wayland natif.
    if std::env::var_os("DISPLAY").is_none_or(|display| display.is_empty()) {
        return None;
    }
    Some(Box::new(|builder| {
        builder.with_x11();
    }))
}

#[cfg(not(target_os = "linux"))]
fn event_loop_builder() -> Option<eframe::EventLoopBuilderHook> {
    None
}
