/// Lissage temporel et maintien des pics pour chaque bande.
pub struct Smoother {
    values: Vec<f32>,
    peaks: Vec<f32>,
    attack: f32,
    decay: f32,
    peak_decay: f32,
}

impl Smoother {
    pub fn new(bands: usize) -> Self {
        Self {
            values: vec![-120.0; bands],
            peaks: vec![-120.0; bands],
            attack: 0.55,
            decay: 0.16,
            peak_decay: 0.35,
        }
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }

    pub fn update(&mut self, input: &[f32]) {
        debug_assert_eq!(input.len(), self.values.len());
        for (index, &target) in input.iter().enumerate() {
            let coefficient = if target > self.values[index] {
                self.attack
            } else {
                self.decay
            };
            self.values[index] += (target - self.values[index]) * coefficient;

            if self.values[index] >= self.peaks[index] {
                self.peaks[index] = self.values[index];
            } else {
                self.peaks[index] = (self.peaks[index] - self.peak_decay).max(self.values[index]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Smoother;

    #[test]
    fn holds_then_decays_peak() {
        let mut smoother = Smoother::new(1);
        smoother.update(&[0.0]);
        for _ in 0..10 {
            smoother.update(&[-20.0]);
        }
        assert!((smoother.peaks()[0] - (-20.0)).abs() < 0.1);

        smoother.update(&[-120.0]);
        assert!(smoother.peaks()[0] > -120.0);
        for _ in 0..400 {
            smoother.update(&[-120.0]);
        }
        assert!((smoother.peaks()[0] + 120.0).abs() < 1e-3);
    }

    #[test]
    fn attack_is_faster_than_decay() {
        let mut up = Smoother::new(1);
        up.update(&[-120.0]);
        up.update(&[0.0]);
        let raised = up.values()[0] + 120.0;

        let mut down = Smoother::new(1);
        down.update(&[0.0]);
        down.update(&[-120.0]);
        let dropped = -down.values()[0];

        assert!(raised > dropped);
    }
}
