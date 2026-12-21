use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Sense, Stroke, Vec2};

use crate::dsp::pipeline::{BANDS, HISTORY, SpectrumPipeline};
use crate::settings::Settings;

use super::colormap;

const DB_FLOOR: f32 = -120.0;
const TIME_STEP: usize = 16;
const FREQ_STEP: usize = 12;

/// Surface 3D en fil de fer, controllable à la souris.
pub struct Surface3dRenderer {
    yaw: f32,
    pitch: f32,
    zoom: f32,
}

impl Default for Surface3dRenderer {
    fn default() -> Self {
        Self {
            yaw: 0.35,
            pitch: 0.48,
            zoom: 1.0,
        }
    }
}

impl Surface3dRenderer {
    pub fn show(&mut self, ui: &mut egui::Ui, pipeline: &SpectrumPipeline, settings: &Settings) {
        let available = ui.available_rect_before_wrap();
        let size = Vec2::new(available.width().max(320.0), available.height().max(200.0));
        let rect = egui::Rect::from_min_size(available.min, size);
        let response = ui.allocate_rect(rect, Sense::drag());

        if response.dragged() {
            let delta = response.drag_delta();
            self.yaw += delta.x * 0.006;
            self.pitch = (self.pitch + delta.y * 0.004).clamp(0.12, 0.9);
        }
        if response.hovered() {
            let zoom_delta = response.ctx.input(|input| input.zoom_delta());
            self.zoom = (self.zoom * zoom_delta).clamp(0.5, 2.0);
        }

        let panel_fill = ui.visuals().panel_fill;
        let text_color = ui.visuals().text_color();
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, panel_fill);
        if rect.width() <= 1.0 || rect.height() <= 1.0 {
            return;
        }

        let center = rect.center() + Vec2::new(0.0, 12.0);
        let half_w = rect.width() * 0.36 * self.zoom;
        let half_h = rect.height() * 0.26 * self.zoom;
        let height = rect.height() * 0.34 * self.zoom;

        painter.rect_filled(rect, 0.0, Color32::from_rgb(8, 10, 18));
        self.draw_floor(painter, center, half_w, half_h);
        self.draw_surface(painter, center, half_w, half_h, height, pipeline, settings);

        painter.text(
            rect.min + Vec2::new(8.0, 6.0),
            Align2::LEFT_TOP,
            "Glisser : rotation · Molette : zoom",
            FontId::proportional(11.0),
            text_color,
        );
    }

    fn draw_floor(&self, painter: &Painter, center: Pos2, half_w: f32, half_h: f32) {
        let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 32));
        for band in (0..BANDS).step_by(FREQ_STEP) {
            let f = axis(band, BANDS);
            let points: Vec<Pos2> = [0.0, 1.0]
                .into_iter()
                .map(|t| {
                    project(
                        t * 2.0 - 1.0,
                        f,
                        0.0,
                        center,
                        half_w,
                        half_h,
                        0.0,
                        self.yaw,
                        self.pitch,
                    )
                })
                .collect();
            painter.line(points, stroke);
        }
        for step in (0..=8).step_by(2) {
            let t = step as f32 / 4.0 - 1.0;
            let points: Vec<Pos2> = [0.0, 1.0]
                .into_iter()
                .map(|f| {
                    project(
                        t,
                        f * 2.0 - 1.0,
                        0.0,
                        center,
                        half_w,
                        half_h,
                        0.0,
                        self.yaw,
                        self.pitch,
                    )
                })
                .collect();
            painter.line(points, stroke);
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn draw_surface(
        &self,
        painter: &Painter,
        center: Pos2,
        half_w: f32,
        half_h: f32,
        height: f32,
        pipeline: &SpectrumPipeline,
        settings: &Settings,
    ) {
        let filled = pipeline.filled();
        if filled == 0 {
            return;
        }

        for band in (0..BANDS).step_by(FREQ_STEP) {
            let f = axis(band, BANDS);
            let mut previous = None;
            for age in (0..filled).rev().step_by(TIME_STEP) {
                let t = 1.0 - age as f32 / (HISTORY - 1) as f32;
                let db = pipeline.column(age)[BANDS - 1 - band];
                let point = project(
                    t,
                    f,
                    normalize(db),
                    center,
                    half_w,
                    half_h,
                    height,
                    self.yaw,
                    self.pitch,
                );
                if let Some((previous_point, previous_db)) = previous {
                    let intensity = (normalize(previous_db) + normalize(db)) * 0.5;
                    painter.line_segment(
                        [previous_point, point],
                        Stroke::new(1.2, colormap::sample(settings.colormap, intensity)),
                    );
                }
                previous = Some((point, db));
            }
        }

        for age in (0..filled).rev().step_by(TIME_STEP) {
            let t = 1.0 - age as f32 / (HISTORY - 1) as f32;
            let column = pipeline.column(age);
            let mut previous = None;
            for band in (0..BANDS).step_by(FREQ_STEP) {
                let db = column[BANDS - 1 - band];
                let point = project(
                    t,
                    axis(band, BANDS),
                    normalize(db),
                    center,
                    half_w,
                    half_h,
                    height,
                    self.yaw,
                    self.pitch,
                );
                if let Some((previous_point, previous_db)) = previous {
                    let intensity = (normalize(previous_db) + normalize(db)) * 0.5;
                    painter.line_segment(
                        [previous_point, point],
                        Stroke::new(1.2, colormap::sample(settings.colormap, intensity)),
                    );
                }
                previous = Some((point, db));
            }
        }
    }
}

fn normalize(db: f32) -> f32 {
    ((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0)
}

fn axis(index: usize, count: usize) -> f32 {
    if count <= 1 {
        return -1.0;
    }
    index as f32 * 2.0 / (count - 1) as f32 - 1.0
}

#[expect(clippy::too_many_arguments)]
fn project(
    t: f32,
    f: f32,
    h: f32,
    center: Pos2,
    half_w: f32,
    half_h: f32,
    height: f32,
    yaw: f32,
    pitch: f32,
) -> Pos2 {
    let turned_t = t * yaw.cos() - f * yaw.sin();
    let depth = t * yaw.sin() + f * yaw.cos();
    Pos2::new(
        center.x + turned_t * half_w,
        center.y + depth * half_h * pitch.sin() - h * height * pitch.cos(),
    )
}

#[cfg(test)]
mod tests {
    use super::{axis, normalize, project};
    use eframe::egui::Pos2;

    #[test]
    fn axis_spans_minus_one_to_one() {
        assert_eq!(axis(0, 5), -1.0);
        assert_eq!(axis(4, 5), 1.0);
        assert_eq!(axis(2, 5), 0.0);
    }

    #[test]
    fn amplitude_raises_point_on_screen() {
        let center = Pos2::new(100.0, 100.0);
        let low = project(0.0, 0.0, 0.0, center, 50.0, 50.0, 40.0, 0.0, 0.5);
        let high = project(0.0, 0.0, 1.0, center, 50.0, 50.0, 40.0, 0.0, 0.5);
        assert!(high.y < low.y);
        assert_eq!(high.x, low.x);
    }

    #[test]
    fn normalize_covers_db_range() {
        assert_eq!(normalize(-120.0), 0.0);
        assert_eq!(normalize(0.0), 1.0);
        assert_eq!(normalize(-60.0), 0.5);
    }
}
