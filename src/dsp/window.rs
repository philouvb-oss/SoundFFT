use std::f32::consts::PI;

use crate::settings::WindowKind;

/// Coefficients de fenêtrage, de taille `n`.
pub fn coefficients(kind: WindowKind, n: usize) -> Vec<f32> {
    if n <= 1 {
        return vec![1.0; n];
    }

    match kind {
        WindowKind::Hann => (0..n)
            .map(|index| 0.5 - 0.5 * (2.0 * PI * index as f32 / (n - 1) as f32).cos())
            .collect(),
        WindowKind::BlackmanHarris => (0..n)
            .map(|index| {
                let phase = 2.0 * PI * index as f32 / (n - 1) as f32;
                0.35875 - 0.48829 * phase.cos() + 0.14128 * (2.0 * phase).cos()
                    - 0.01168 * (3.0 * phase).cos()
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::coefficients;
    use crate::settings::WindowKind;

    #[test]
    fn hann_fades_at_edges() {
        let window = coefficients(WindowKind::Hann, 8);
        assert!(window[0].abs() < 1e-6);
        assert!(window[7].abs() < 1e-6);
        assert!(window[4] > 0.9);
    }

    #[test]
    fn blackman_harris_fades_at_edges() {
        let window = coefficients(WindowKind::BlackmanHarris, 17);
        assert!(window[0].abs() < 1e-3);
        assert!(window[16].abs() < 1e-3);
        assert!((window[8] - 1.0).abs() < 0.02);
    }
}
