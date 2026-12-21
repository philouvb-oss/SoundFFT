use eframe::egui;

use crate::settings::{Colormap, FftSize, FrequencyScale, Overlap, Settings, WindowKind};

/// Contenu du panneau latéral de configuration.
pub fn show(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.heading("Source");
    ui.label("Glissez un fichier audio dans la fenêtre.");
    ui.add_space(4.0);

    ui.separator();
    ui.heading("Analyse FFT");

    egui::ComboBox::from_label("Taille")
        .selected_text(settings.fft_size.to_string())
        .show_ui(ui, |ui| {
            for size in FftSize::ALL {
                ui.selectable_value(&mut settings.fft_size, size, size.to_string());
            }
        });

    egui::ComboBox::from_label("Fenêtrage")
        .selected_text(settings.window.to_string())
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut settings.window,
                WindowKind::Hann,
                WindowKind::Hann.to_string(),
            );
            ui.selectable_value(
                &mut settings.window,
                WindowKind::BlackmanHarris,
                WindowKind::BlackmanHarris.to_string(),
            );
        });

    egui::ComboBox::from_label("Recouvrement")
        .selected_text(settings.overlap.to_string())
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut settings.overlap,
                Overlap::Half,
                Overlap::Half.to_string(),
            );
            ui.selectable_value(
                &mut settings.overlap,
                Overlap::ThreeQuarters,
                Overlap::ThreeQuarters.to_string(),
            );
        });

    ui.separator();
    ui.heading("Fréquences");

    ui.horizontal(|ui| {
        ui.radio_value(
            &mut settings.scale,
            FrequencyScale::Linear,
            FrequencyScale::Linear.to_string(),
        );
        ui.radio_value(
            &mut settings.scale,
            FrequencyScale::Logarithmic,
            FrequencyScale::Logarithmic.to_string(),
        );
    });

    let range = settings.frequency_range();
    ui.horizontal(|ui| {
        ui.label("Min");
        ui.add(
            egui::DragValue::new(&mut settings.freq_min)
                .suffix(" Hz")
                .speed(5.0)
                .range(0.0..=range.max),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Max");
        ui.add(
            egui::DragValue::new(&mut settings.freq_max)
                .suffix(" Hz")
                .speed(50.0)
                .range(0.0..=20_000.0),
        );
    });

    ui.separator();
    ui.heading("Affichage");

    egui::ComboBox::from_label("Palette")
        .selected_text(settings.colormap.to_string())
        .show_ui(ui, |ui| {
            for palette in Colormap::ALL {
                ui.selectable_value(&mut settings.colormap, palette, palette.to_string());
            }
        });

    ui.add(egui::Slider::new(&mut settings.volume, 0.0..=1.0).text("Volume"));
}
