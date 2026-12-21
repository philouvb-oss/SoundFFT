use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::settings::WindowKind;

use super::window;

const DB_FLOOR: f32 = -120.0;

/// Analyse FFT d'un bloc de échantillons mono, avec fenêtrage et sortie en dBFS.
pub struct FftAnalyzer {
    size: usize,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    buffer: Vec<Complex<f32>>,
    magnitudes: Vec<f32>,
}

impl FftAnalyzer {
    pub fn new(size: usize, kind: WindowKind) -> Self {
        assert!(size >= 2 && size.is_power_of_two(), "taille FFT invalide");
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(size);
        let window = window::coefficients(kind, size);
        let window_sum = window.iter().sum::<f32>().max(1e-6);

        Self {
            size,
            fft,
            window,
            window_sum,
            buffer: vec![Complex::new(0.0, 0.0); size],
            magnitudes: vec![DB_FLOOR; size / 2 + 1],
        }
    }

    #[allow(dead_code)]
    pub fn size(&self) -> usize {
        self.size
    }

    /// Traite un bloc et retourne les amplitudes en dB, du bin 0 à Nyquist.
    pub fn process(&mut self, samples: &[f32]) -> &[f32] {
        debug_assert!(samples.len() <= self.size);
        for (index, slot) in self.buffer.iter_mut().enumerate() {
            let sample = samples.get(index).copied().unwrap_or(0.0);
            *slot = Complex::new(sample * self.window[index], 0.0);
        }

        self.fft.process(&mut self.buffer);

        for (index, slot) in self.magnitudes.iter_mut().enumerate() {
            let magnitude = self.buffer[index].norm() / self.window_sum;
            // Bins non-DC : l'énergie est répartie sur les côtés positif et négatif.
            let magnitude = if index == 0 || index == self.size / 2 {
                magnitude
            } else {
                magnitude * 2.0
            };
            *slot = if magnitude > 1e-9 {
                (20.0 * magnitude.log10()).max(DB_FLOOR)
            } else {
                DB_FLOOR
            };
        }

        &self.magnitudes
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::FftAnalyzer;
    use crate::settings::WindowKind;

    #[test]
    fn detects_440_hz_sine() {
        let sample_rate = 48_000.0;
        let size = 4096;
        let mut analyzer = FftAnalyzer::new(size, WindowKind::Hann);
        let samples: Vec<f32> = (0..size)
            .map(|index| (2.0 * PI * 440.0 * index as f32 / sample_rate).sin() * 0.5)
            .collect();

        let spectrum = analyzer.process(&samples);
        let peak = spectrum
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index)
            .expect("spectre non vide");
        let frequency = peak as f32 * sample_rate / size as f32;
        assert!((frequency - 440.0).abs() < 12.0, "pic à {frequency} Hz");
        assert!(spectrum[peak] > -12.0);
    }

    #[test]
    fn silence_is_at_floor() {
        let mut analyzer = FftAnalyzer::new(1024, WindowKind::Hann);
        let spectrum = analyzer.process(&[0.0; 1024]);
        assert!(spectrum.iter().all(|&db| db <= -120.0));
    }
}
