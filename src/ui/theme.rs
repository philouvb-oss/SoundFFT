use eframe::egui;

use crate::settings::Theme;

/// Applique le thème choisi au contexte egui.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    match theme {
        Theme::Dark => {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = egui::Color32::from_gray(16);
            visuals.extreme_bg_color = egui::Color32::from_gray(10);
            ctx.set_visuals(visuals);
        }
        Theme::Light => {
            let mut visuals = egui::Visuals::light();
            visuals.panel_fill = egui::Color32::from_gray(240);
            ctx.set_visuals(visuals);
        }
    }
}
