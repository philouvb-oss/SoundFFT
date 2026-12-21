use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Vec2};

use crate::dsp::pipeline::{BANDS, SpectrumPipeline};
use crate::settings::{FrequencyScale, Settings};

use super::colormap;

const DB_FLOOR: f32 = -120.0;

/// Spectre instantané en barres, avec maintien des pics et axes gradués.
pub fn show(ui: &mut egui::Ui, pipeline: &SpectrumPipeline, settings: &Settings) {
    let available = ui.available_rect_before_wrap();
    let size = Vec2::new(available.width().max(320.0), available.height().max(200.0));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }

    let panel_fill = ui.visuals().panel_fill;
    let text_color = ui.visuals().text_color();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, panel_fill);

    let plot = Rect::from_min_max(
        rect.min + Vec2::new(56.0, 10.0),
        rect.max - Vec2::new(10.0, 30.0),
    );
    if plot.width() <= 1.0 || plot.height() <= 1.0 {
        return;
    }

    painter.rect_filled(plot, 0.0, Color32::from_rgb(8, 10, 18));
    draw_grid(painter, plot, pipeline, settings, text_color);

    let values = pipeline.latest();
    let peaks = pipeline.peaks();
    let band_width = plot.width() / BANDS as f32;
    for (band, &db) in values.iter().enumerate().take(BANDS) {
        let x = plot.min.x + band as f32 * band_width;
        let top = y_for_db(plot, db);
        let color = colormap::sample(settings.colormap, normalize(db));
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(x, top),
                Pos2::new((x + band_width + 0.5).min(plot.max.x), plot.max.y),
            ),
            0.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 200),
        );
    }

    let peak_stroke = Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 255, 255, 180));
    for (band, &db) in peaks.iter().enumerate().take(BANDS) {
        let y = y_for_db(plot, db);
        let x = plot.min.x + band as f32 * band_width;
        painter.line_segment(
            [
                Pos2::new(x, y),
                Pos2::new((x + band_width).min(plot.max.x), y),
            ],
            peak_stroke,
        );
    }

    painter.rect_stroke(
        plot,
        0.0,
        Stroke::new(1.0, text_color),
        egui::StrokeKind::Inside,
    );
}

fn normalize(db: f32) -> f32 {
    ((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0)
}

fn y_for_db(plot: Rect, db: f32) -> f32 {
    plot.max.y - normalize(db) * plot.height()
}

fn draw_grid(
    painter: &Painter,
    plot: Rect,
    pipeline: &SpectrumPipeline,
    settings: &Settings,
    text_color: Color32,
) {
    let font = FontId::proportional(11.0);
    let grid = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 48));

    for db in [-120.0, -90.0, -60.0, -30.0, 0.0] {
        let y = y_for_db(plot, db);
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], grid);
        painter.text(
            Pos2::new(plot.min.x - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{db:.0} dB"),
            font.clone(),
            text_color,
        );
    }

    let low = pipeline.center_frequency(0);
    let high = pipeline.center_frequency(BANDS - 1);
    for frequency in frequency_ticks(low, high) {
        let fraction = frequency_fraction(frequency, low, high, settings.scale);
        if !(0.0..=1.0).contains(&fraction) {
            continue;
        }
        let x = plot.min.x + fraction * plot.width();
        painter.line_segment([Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)], grid);
        painter.text(
            Pos2::new(x, plot.max.y + 6.0),
            Align2::CENTER_TOP,
            format_frequency(frequency),
            font.clone(),
            text_color,
        );
    }
}

fn frequency_ticks(low: f32, high: f32) -> Vec<f32> {
    [
        20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
    ]
    .into_iter()
    .filter(|&frequency| frequency >= low && frequency <= high)
    .collect()
}

fn frequency_fraction(frequency: f32, low: f32, high: f32, scale: FrequencyScale) -> f32 {
    let low = low.max(1.0);
    let high = high.max(low + 1.0);
    match scale {
        FrequencyScale::Linear => (frequency - low) / (high - low),
        FrequencyScale::Logarithmic => (frequency / low).log2() / (high / low).log2(),
    }
}

fn format_frequency(frequency: f32) -> String {
    if frequency >= 1_000.0 {
        format!("{}k", (frequency / 1_000.0) as u32)
    } else {
        format!("{}", frequency as u32)
    }
}
