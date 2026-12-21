use std::path::Path;

use anyhow::{Context, Result};
use eframe::egui;
use eframe::egui::{
    Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};

use crate::dsp::pipeline::{BANDS, HISTORY, SpectrumPipeline};
use crate::settings::{Colormap, FrequencyScale, Overlap, Settings};

use super::colormap;

const DB_FLOOR: f32 = -120.0;
const TEXTURE_OPTIONS: TextureOptions = TextureOptions::LINEAR;

/// Rendu du spectrogramme dans une texture egui mise à jour incrémentalement.
pub struct SpectrogramRenderer {
    texture: TextureHandle,
    values: Vec<f32>,
    pixels: Vec<Color32>,
    colormap: Colormap,
    last_head: usize,
    last_filled: usize,
}

impl SpectrogramRenderer {
    pub fn new(ctx: &egui::Context, colormap: Colormap) -> Self {
        let image = ColorImage::filled([HISTORY, BANDS], Color32::from_rgb(8, 10, 18));
        let texture = ctx.load_texture("soundfft-spectrogram", image, TEXTURE_OPTIONS);

        Self {
            texture,
            values: vec![DB_FLOOR; HISTORY * BANDS],
            pixels: vec![Color32::from_rgb(8, 10, 18); HISTORY * BANDS],
            colormap,
            last_head: 0,
            last_filled: 0,
        }
    }

    /// Exporte le spectrogramme courant en PNG (largeur = historique, hauteur = bandes).
    pub fn export_png(&self, path: &Path) -> Result<()> {
        let rgba: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|color| [color.r(), color.g(), color.b(), color.a()])
            .collect();
        let buffer = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
            HISTORY as u32,
            BANDS as u32,
            rgba,
        )
        .context("dimensions d'image invalides")?;
        buffer
            .save(path)
            .with_context(|| format!("écriture de {}", path.display()))
    }

    fn reset(&mut self, pipeline: &SpectrumPipeline) {
        self.values.fill(DB_FLOOR);
        self.pixels.fill(Color32::from_rgb(8, 10, 18));
        self.last_head = pipeline.head();
        self.last_filled = 0;
    }

    fn sync(&mut self, pipeline: &SpectrumPipeline, settings: &Settings) {
        let head = pipeline.head();
        let filled = pipeline.filled();

        if filled == 0 || filled < self.last_filled {
            self.reset(pipeline);
        }

        let new_columns = if filled == HISTORY {
            (head + HISTORY - self.last_head) % HISTORY
        } else {
            filled.saturating_sub(self.last_filled)
        };

        let colormap_changed = self.colormap != settings.colormap;
        if new_columns > 0 {
            for age in (0..new_columns).rev() {
                self.push_column(pipeline.column(age));
            }
            self.last_head = head;
            self.last_filled = filled;
        }

        if colormap_changed || new_columns > 0 || filled == 0 {
            self.colormap = settings.colormap;
            if colormap_changed {
                self.recolor_all();
            } else {
                for (index, &db) in self.values.iter().enumerate() {
                    self.pixels[index] = colormap::sample(settings.colormap, normalize(db));
                }
            }
            let image = ColorImage::new([HISTORY, BANDS], self.pixels.clone());
            self.texture.set(image, TEXTURE_OPTIONS);
        }
    }

    fn push_column(&mut self, column: &[f32]) {
        debug_assert_eq!(column.len(), BANDS);
        for y in 0..BANDS {
            let row = y * HISTORY;
            self.values.copy_within(row + 1..row + HISTORY, row);
            self.values[row + HISTORY - 1] = column[BANDS - 1 - y];
        }
    }

    fn recolor_all(&mut self) {
        for (index, &db) in self.values.iter().enumerate() {
            self.pixels[index] = colormap::sample(self.colormap, normalize(db));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, pipeline: &SpectrumPipeline, settings: &Settings) {
        self.sync(pipeline, settings);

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

        let margin = Vec2::new(64.0, 28.0);
        let image_rect = Rect::from_min_max(
            rect.min + Vec2::new(margin.x, 10.0),
            rect.max - Vec2::new(10.0, margin.y),
        );
        if image_rect.width() <= 1.0 || image_rect.height() <= 1.0 {
            return;
        }

        painter.rect_filled(image_rect, 0.0, Color32::BLACK);
        painter.image(
            self.texture.id(),
            image_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        self.draw_axes(painter, image_rect, pipeline, settings, text_color);
    }

    fn draw_axes(
        &self,
        painter: &Painter,
        image_rect: Rect,
        pipeline: &SpectrumPipeline,
        settings: &Settings,
        text_color: Color32,
    ) {
        let font = FontId::proportional(11.0);
        let grid = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 48));
        let low = pipeline.center_frequency(0);
        let high = pipeline.center_frequency(BANDS - 1);

        for frequency in frequency_ticks(low, high) {
            let fraction = frequency_fraction(frequency, low, high, settings.scale);
            if !(0.0..=1.0).contains(&fraction) {
                continue;
            }
            let y = image_rect.max.y - fraction * image_rect.height();
            painter.line_segment(
                [
                    Pos2::new(image_rect.min.x, y),
                    Pos2::new(image_rect.max.x, y),
                ],
                grid,
            );
            painter.text(
                Pos2::new(image_rect.min.x - 6.0, y),
                Align2::RIGHT_CENTER,
                format_frequency(frequency),
                font.clone(),
                text_color,
            );
        }

        for step in 1..4 {
            let x = image_rect.min.x + image_rect.width() * step as f32 / 4.0;
            painter.line_segment(
                [
                    Pos2::new(x, image_rect.min.y),
                    Pos2::new(x, image_rect.max.y),
                ],
                grid,
            );
        }

        let span = history_span(pipeline, settings);
        painter.text(
            Pos2::new(image_rect.min.x, image_rect.max.y + 6.0),
            Align2::LEFT_TOP,
            format!("-{span:.1} s"),
            font.clone(),
            text_color,
        );
        painter.text(
            Pos2::new(image_rect.max.x, image_rect.max.y + 6.0),
            Align2::RIGHT_TOP,
            "0 s",
            font,
            text_color,
        );

        painter.rect_stroke(
            image_rect,
            0.0,
            Stroke::new(1.0, text_color),
            StrokeKind::Inside,
        );
    }
}

fn normalize(db: f32) -> f32 {
    ((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0)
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
        format!("{} kHz", (frequency / 1_000.0) as u32)
    } else {
        format!("{} Hz", frequency as u32)
    }
}

fn history_span(pipeline: &SpectrumPipeline, settings: &Settings) -> f32 {
    let divisor = match settings.overlap {
        Overlap::Half => 2.0,
        Overlap::ThreeQuarters => 4.0,
    };
    let hop = pipeline.size() as f32 / divisor;
    HISTORY as f32 * hop / pipeline.sample_rate().max(1) as f32
}
