use std::fmt;

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FftSize {
    N1024,
    N2048,
    N4096,
    N8192,
    N16384,
}

impl FftSize {
    pub const ALL: [Self; 5] = [
        Self::N1024,
        Self::N2048,
        Self::N4096,
        Self::N8192,
        Self::N16384,
    ];

    pub const fn samples(self) -> usize {
        match self {
            Self::N1024 => 1024,
            Self::N2048 => 2048,
            Self::N4096 => 4096,
            Self::N8192 => 8192,
            Self::N16384 => 16384,
        }
    }
}

impl fmt::Display for FftSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} points", self.samples())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKind {
    Hann,
    BlackmanHarris,
}

impl fmt::Display for WindowKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Hann => "Hann",
            Self::BlackmanHarris => "Blackman-Harris",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    Half,
    ThreeQuarters,
}

impl fmt::Display for Overlap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Half => "50 %",
            Self::ThreeQuarters => "75 %",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrequencyScale {
    Linear,
    Logarithmic,
}

impl fmt::Display for FrequencyScale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Linear => "Linéaire",
            Self::Logarithmic => "Logarithmique",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colormap {
    Viridis,
    Inferno,
    Turbo,
    Magma,
    Gray,
}

impl Colormap {
    pub const ALL: [Self; 5] = [
        Self::Viridis,
        Self::Inferno,
        Self::Turbo,
        Self::Magma,
        Self::Gray,
    ];
}

impl fmt::Display for Colormap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Viridis => "Viridis",
            Self::Inferno => "Inferno",
            Self::Turbo => "Turbo",
            Self::Magma => "Magma",
            Self::Gray => "Niveaux de gris",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub fft_size: FftSize,
    pub window: WindowKind,
    pub overlap: Overlap,
    pub scale: FrequencyScale,
    pub freq_min: f32,
    pub freq_max: f32,
    pub colormap: Colormap,
    pub theme: Theme,
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fft_size: FftSize::N4096,
            window: WindowKind::Hann,
            overlap: Overlap::Half,
            scale: FrequencyScale::Logarithmic,
            freq_min: 20.0,
            freq_max: 20_000.0,
            colormap: Colormap::Viridis,
            theme: Theme::Dark,
            volume: 0.8,
        }
    }
}

impl Settings {
    /// bornes de fréquence ordonnées, pour éviter un axe inversé.
    pub fn frequency_range(&self) -> egui::Rangef {
        let lo = self.freq_min.min(self.freq_max).max(0.0);
        let hi = self.freq_min.max(self.freq_max).max(lo + 1.0);
        egui::Rangef::new(lo, hi)
    }
}
