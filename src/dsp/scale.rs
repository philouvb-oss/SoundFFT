use crate::settings::FrequencyScale;

/// Répartit les bins FFT sur un nombre fixe de bandes d'affichage.
pub struct FrequencyMapper {
    bands: usize,
    min_hz: f32,
    max_hz: f32,
    scale: FrequencyScale,
    sample_rate: u32,
    fft_size: usize,
    ranges: Vec<(usize, usize)>,
}

impl FrequencyMapper {
    pub fn new(
        bands: usize,
        sample_rate: u32,
        fft_size: usize,
        min_hz: f32,
        max_hz: f32,
        scale: FrequencyScale,
    ) -> Self {
        let mut mapper = Self {
            bands,
            min_hz,
            max_hz,
            scale,
            sample_rate,
            fft_size,
            ranges: Vec::with_capacity(bands),
        };
        mapper.rebuild();
        mapper
    }

    fn rebuild(&mut self) {
        self.ranges.clear();
        let min = self.min_hz.max(0.0);
        let max = min.max(self.max_hz);
        let max_bin = self.fft_size / 2;
        let bin_count = max_bin + 1;
        let nyquist = self.sample_rate as f32 / 2.0;
        let cap = max.min(nyquist).max(min + 1.0);
        let ratio = cap / min.max(1.0);
        let sample_rate = self.sample_rate as f32;

        for band in 0..self.bands {
            let t0 = band as f32 / self.bands as f32;
            let t1 = (band + 1) as f32 / self.bands as f32;
            let (from, to) = match self.scale {
                FrequencyScale::Linear => (min + (cap - min) * t0, min + (cap - min) * t1),
                FrequencyScale::Logarithmic => (min * ratio.powf(t0), min * ratio.powf(t1)),
            };

            let start = (from * self.fft_size as f32 / sample_rate).floor() as usize;
            let end = (to * self.fft_size as f32 / sample_rate).ceil() as usize;
            let start = start.min(max_bin);
            let end = end.max(start + 1).min(bin_count);
            self.ranges.push((start, end));
        }
    }

    /// Écrit dans `out` l'amplitude maximale de chaque bande.
    pub fn map(&self, bins_db: &[f32], out: &mut [f32]) {
        debug_assert_eq!(out.len(), self.bands);
        for (band, &(start, end)) in self.ranges.iter().enumerate() {
            let mut peak = f32::NEG_INFINITY;
            for &db in &bins_db[start..end] {
                if db > peak {
                    peak = db;
                }
            }
            out[band] = if peak.is_finite() { peak } else { -120.0 };
        }
    }

    /// Fréquence centrale d'une bande, pour les axes et les infobulles.
    #[allow(dead_code)]
    pub fn center_frequency(&self, band: usize) -> f32 {
        let t = (band as f32 + 0.5) / self.bands as f32;
        match self.scale {
            FrequencyScale::Linear => self.min_hz + (self.max_hz - self.min_hz).max(1.0) * t,
            FrequencyScale::Logarithmic => {
                let min = self.min_hz.max(1.0);
                let max = self.max_hz.max(min + 1.0);
                min * (max / min).powf(t)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FrequencyMapper;
    use crate::settings::FrequencyScale;

    #[test]
    fn log_bands_are_increasing() {
        let mapper = FrequencyMapper::new(
            32,
            48_000,
            2048,
            20.0,
            20_000.0,
            FrequencyScale::Logarithmic,
        );
        let mut previous = 0.0;
        for band in 0..32 {
            let frequency = mapper.center_frequency(band);
            assert!(frequency > previous);
            previous = frequency;
        }
    }

    #[test]
    fn maps_bins_to_bands() {
        let mapper = FrequencyMapper::new(8, 48_000, 1024, 0.0, 24_000.0, FrequencyScale::Linear);
        let bins = vec![-120.0; 513];
        let mut out = vec![0.0; 8];
        mapper.map(&bins, &mut out);
        assert!(out.iter().all(|&value| value == -120.0));
    }
}
