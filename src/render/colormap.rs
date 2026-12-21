use eframe::egui::Color32;

use crate::settings::Colormap;

type Stop = [u8; 3];

const VIRIDIS: &[Stop] = &[
    [68, 1, 84],
    [72, 40, 120],
    [62, 74, 137],
    [49, 104, 142],
    [38, 130, 142],
    [31, 158, 137],
    [53, 183, 121],
    [110, 206, 88],
    [181, 222, 43],
    [253, 231, 37],
];

const INFERNO: &[Stop] = &[
    [0, 0, 4],
    [27, 12, 65],
    [74, 12, 107],
    [120, 28, 109],
    [165, 44, 96],
    [207, 68, 70],
    [237, 105, 37],
    [251, 155, 6],
    [247, 209, 61],
    [252, 255, 164],
];

const TURBO: &[Stop] = &[
    [48, 18, 59],
    [70, 98, 215],
    [26, 159, 240],
    [36, 209, 184],
    [147, 231, 91],
    [209, 233, 53],
    [248, 192, 51],
    [248, 121, 34],
    [207, 50, 23],
    [122, 4, 3],
];

const MAGMA: &[Stop] = &[
    [0, 0, 4],
    [20, 14, 54],
    [59, 15, 112],
    [100, 26, 128],
    [140, 41, 129],
    [182, 55, 106],
    [222, 73, 104],
    [246, 110, 92],
    [254, 159, 109],
    [252, 253, 191],
];

const GRAY: &[Stop] = &[[0, 0, 0], [255, 255, 255]];

fn stops(colormap: Colormap) -> &'static [Stop] {
    match colormap {
        Colormap::Viridis => VIRIDIS,
        Colormap::Inferno => INFERNO,
        Colormap::Turbo => TURBO,
        Colormap::Magma => MAGMA,
        Colormap::Gray => GRAY,
    }
}

/// Échantillonne une colormap à `t` ∈ [0, 1] avec interpolation linéaire.
pub fn sample(colormap: Colormap, t: f32) -> Color32 {
    let palette = stops(colormap);
    let scaled = t.clamp(0.0, 1.0) * (palette.len() - 1) as f32;
    let lower = (scaled as usize).min(palette.len() - 2);
    let fraction = scaled - lower as f32;
    let a = palette[lower];
    let b = palette[lower + 1];

    let channel = |index: usize| {
        let value = a[index] as f32 + (b[index] as f32 - a[index] as f32) * fraction;
        value.round().clamp(0.0, 255.0) as u8
    };

    Color32::from_rgb(channel(0), channel(1), channel(2))
}

#[cfg(test)]
mod tests {
    use super::sample;
    use crate::settings::Colormap;

    #[test]
    fn endpoints_are_distinct() {
        for colormap in Colormap::ALL {
            assert_ne!(sample(colormap, 0.0), sample(colormap, 1.0));
        }
    }

    #[test]
    fn clamps_out_of_range() {
        for colormap in Colormap::ALL {
            assert_eq!(sample(colormap, -1.0), sample(colormap, 0.0));
            assert_eq!(sample(colormap, 2.0), sample(colormap, 1.0));
        }
    }

    #[test]
    fn gray_is_monotonic() {
        let mut previous = 0;
        for step in 0..=255 {
            let value = sample(Colormap::Gray, step as f32 / 255.0).r();
            assert!(value >= previous);
            previous = value;
        }
    }
}
