use std::collections::VecDeque;

use crate::audio::SpscRing;
use crate::settings::{FrequencyScale, Overlap, Settings, WindowKind};

use super::fft::FftAnalyzer;
use super::scale::FrequencyMapper;
use super::smoothing::Smoother;

/// Nombre de bandes affichées (largeur d'une colonne du spectrogramme).
pub const BANDS: usize = 512;
/// Nombre de colonnes conservées dans l'historique.
pub const HISTORY: usize = 768;

const DB_FLOOR: f32 = -120.0;

#[derive(Clone, Debug, PartialEq)]
struct Config {
    sample_rate: u32,
    size: usize,
    window: WindowKind,
    scale: FrequencyScale,
    min_hz: f32,
    max_hz: f32,
}

impl Config {
    fn from_settings(settings: &Settings, sample_rate: u32) -> Self {
        Self {
            sample_rate,
            size: settings.fft_size.samples(),
            window: settings.window,
            scale: settings.scale,
            min_hz: settings.freq_min,
            max_hz: settings.freq_max,
        }
    }
}

/// Tube complet : échantillons → FFT → bandes → lissage → historique.
pub struct SpectrumPipeline {
    config: Config,
    analyzer: FftAnalyzer,
    mapper: FrequencyMapper,
    smoother: Smoother,
    pending: VecDeque<f32>,
    frame: Vec<f32>,
    raw_bands: Vec<f32>,
    history: Vec<f32>,
    #[allow(dead_code)]
    zeros: Vec<f32>,
    head: usize,
    filled: usize,
    latest: Vec<f32>,
    peaks: Vec<f32>,
}

impl SpectrumPipeline {
    pub fn new(settings: &Settings) -> Self {
        let config = Config::from_settings(settings, 48_000);
        let analyzer = FftAnalyzer::new(config.size, config.window);
        let mapper = FrequencyMapper::new(
            BANDS,
            config.sample_rate,
            config.size,
            config.min_hz,
            config.max_hz,
            config.scale,
        );

        Self {
            config: config.clone(),
            analyzer,
            mapper,
            smoother: Smoother::new(BANDS),
            pending: VecDeque::new(),
            frame: vec![0.0; config.size],
            raw_bands: vec![DB_FLOOR; BANDS],
            history: vec![DB_FLOOR; HISTORY * BANDS],
            zeros: vec![DB_FLOOR; BANDS],
            head: 0,
            filled: 0,
            latest: vec![DB_FLOOR; BANDS],
            peaks: vec![DB_FLOOR; BANDS],
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        if self.config.sample_rate != sample_rate {
            self.config.sample_rate = sample_rate;
            self.reconfigure();
        }
    }

    /// Vide l'historique lors d'un changement de source.
    pub fn reset(&mut self) {
        self.pending.clear();
        self.history.fill(DB_FLOOR);
        self.raw_bands.fill(DB_FLOOR);
        self.latest.fill(DB_FLOOR);
        self.peaks.fill(DB_FLOOR);
        self.head = 0;
        self.filled = 0;
    }

    pub fn sample_rate(&self) -> u32 {
        self.config.sample_rate
    }

    pub fn size(&self) -> usize {
        self.config.size
    }

    pub fn head(&self) -> usize {
        self.head
    }

    pub fn update(&mut self, ring: &SpscRing, settings: &Settings) {
        while let Some(sample) = ring.pop() {
            self.pending.push_back(sample);
        }

        let config = Config::from_settings(settings, self.config.sample_rate);
        if config != self.config {
            self.config = config;
            self.reconfigure();
        }

        let hop = match settings.overlap {
            Overlap::Half => self.config.size / 2,
            Overlap::ThreeQuarters => self.config.size / 4,
        };
        let needed = self.config.size + hop;

        while self.pending.len() > needed * 2 {
            self.pending.pop_front();
        }

        while self.pending.len() >= needed {
            for slot in &mut self.frame {
                *slot = self.pending.pop_front().expect("échantillon présent");
            }

            let bins = self.analyzer.process(&self.frame);
            self.mapper.map(bins, &mut self.raw_bands);
            self.smoother.update(&self.raw_bands);
            self.latest.copy_from_slice(self.smoother.values());
            self.peaks.copy_from_slice(self.smoother.peaks());
            self.push_history();

            for _ in 0..hop {
                self.pending.pop_front();
            }
        }
    }

    fn reconfigure(&mut self) {
        self.analyzer = FftAnalyzer::new(self.config.size, self.config.window);
        self.mapper = FrequencyMapper::new(
            BANDS,
            self.config.sample_rate,
            self.config.size,
            self.config.min_hz,
            self.config.max_hz,
            self.config.scale,
        );
        self.smoother = Smoother::new(BANDS);
        self.frame = vec![0.0; self.config.size];
        self.raw_bands.fill(DB_FLOOR);
        self.history.fill(DB_FLOOR);
        self.latest.fill(DB_FLOOR);
        self.peaks.fill(DB_FLOOR);
        self.pending.clear();
        self.head = 0;
        self.filled = 0;
    }

    fn push_history(&mut self) {
        let start = self.head * BANDS;
        self.history[start..start + BANDS].copy_from_slice(&self.latest);
        self.head = (self.head + 1) % HISTORY;
        self.filled = self.filled.saturating_add(1).min(HISTORY);
    }

    pub fn latest(&self) -> &[f32] {
        &self.latest
    }

    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }

    pub fn filled(&self) -> usize {
        self.filled
    }

    /// Colonne d'historique, `age = 0` étant la plus récente.
    pub fn column(&self, age: usize) -> &[f32] {
        if age >= self.filled {
            return &self.zeros;
        }
        let index = (self.head + HISTORY - 1 - age) % HISTORY;
        &self.history[index * BANDS..(index + 1) * BANDS]
    }

    pub fn center_frequency(&self, band: usize) -> f32 {
        self.mapper.center_frequency(band)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::{BANDS, SpectrumPipeline};
    use crate::audio::SpscRing;
    use crate::settings::Settings;

    #[test]
    fn produces_history_from_sine() {
        let settings = Settings::default();
        let ring = SpscRing::new(1 << 16);
        let sample_rate = 48_000.0;
        let samples: Vec<f32> = (0..12_288)
            .map(|index| (2.0 * PI * 440.0 * index as f32 / sample_rate).sin() * 0.5)
            .collect();
        for &sample in &samples {
            assert!(ring.push(sample));
        }

        let mut pipeline = SpectrumPipeline::new(&settings);
        pipeline.set_sample_rate(48_000);
        pipeline.update(&ring, &settings);

        assert_eq!(pipeline.filled(), 2);
        assert_eq!(pipeline.latest().len(), BANDS);
        assert_eq!(pipeline.column(0).len(), BANDS);

        let peak_band = pipeline
            .latest()
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(band, _)| band)
            .expect("spectre non vide");
        let frequency = pipeline.center_frequency(peak_band);
        assert!((frequency / 440.0).is_finite() && frequency > 300.0 && frequency < 650.0);
    }

    #[test]
    fn reconfigures_on_fft_size_change() {
        let mut settings = Settings::default();
        let ring = SpscRing::new(1 << 16);
        let mut pipeline = SpectrumPipeline::new(&settings);
        assert_eq!(pipeline.size(), 4096);

        settings.fft_size = crate::settings::FftSize::N1024;
        pipeline.update(&ring, &settings);
        assert_eq!(pipeline.size(), 1024);
        assert_eq!(pipeline.filled(), 0);
    }
}
