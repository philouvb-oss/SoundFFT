use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, anyhow};
use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::device;
use super::ring::SpscRing;

/// Capture microphone alimentant directement le ring d'analyse.
pub struct MicrophoneCapture {
    // Le stream doit rester vivant pour continuer à capturer.
    _stream: cpal::Stream,
    sample_rate: u32,
    name: String,
    dropped: Arc<AtomicU64>,
}

impl MicrophoneCapture {
    pub fn start(ring: Arc<SpscRing>) -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .input_devices()
            .ok()
            .and_then(device::sound_server)
            .or_else(|| host.default_input_device())
            .ok_or_else(|| anyhow!("aucun microphone par défaut"))?;
        let supported = device.default_input_config()?;
        let config = supported.config();
        let sample_rate = supported.sample_rate();
        let name = device.to_string();
        let dropped = Arc::new(AtomicU64::new(0));

        let stream = match supported.sample_format() {
            SampleFormat::F32 => build_stream::<f32>(&device, &config, &ring, &dropped)?,
            SampleFormat::I16 => build_stream::<i16>(&device, &config, &ring, &dropped)?,
            SampleFormat::U16 => build_stream::<u16>(&device, &config, &ring, &dropped)?,
            SampleFormat::I32 => build_stream::<i32>(&device, &config, &ring, &dropped)?,
            SampleFormat::U32 => build_stream::<u32>(&device, &config, &ring, &dropped)?,
            SampleFormat::I8 => build_stream::<i8>(&device, &config, &ring, &dropped)?,
            SampleFormat::U8 => build_stream::<u8>(&device, &config, &ring, &dropped)?,
            format => return Err(anyhow!("format microphone non pris en charge : {format}")),
        };
        stream.play()?;

        Ok(Self {
            _stream: stream,
            sample_rate,
            name,
            dropped,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    #[allow(dead_code)]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    ring: &Arc<SpscRing>,
    dropped: &Arc<AtomicU64>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::Sample,
    f32: cpal::FromSample<T>,
{
    let channels = usize::from(config.channels);
    let callback_ring = Arc::clone(ring);
    let callback_dropped = Arc::clone(dropped);
    let stream = device.build_input_stream::<T, _, _>(
        *config,
        move |data, _| push_samples(data, channels, &callback_ring, &callback_dropped),
        |error| eprintln!("erreur de capture microphone : {error}"),
        None,
    )?;
    Ok(stream)
}

fn push_samples<T>(data: &[T], channels: usize, ring: &SpscRing, dropped: &AtomicU64)
where
    T: cpal::Sample,
    f32: cpal::FromSample<T>,
{
    let channels = channels.max(1);
    for frame in data.chunks(channels) {
        let sum: f32 = frame.iter().map(|&sample| sample.to_sample::<f32>()).sum();
        if !ring.push(sum / frame.len().max(1) as f32) {
            dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::push_samples;
    use crate::audio::SpscRing;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    #[test]
    fn mixes_channels_to_mono() {
        let ring = Arc::new(SpscRing::new(4));
        let dropped = AtomicU64::new(0);
        push_samples(&[0.0_f32, 1.0, -1.0, 0.5], 2, &ring, &dropped);
        assert_eq!(ring.pop(), Some(0.5));
        assert_eq!(ring.pop(), Some(-0.25));
        assert_eq!(dropped.load(std::sync::atomic::Ordering::Relaxed), 0);
    }

    #[test]
    fn counts_dropped_samples_when_full() {
        let ring = Arc::new(SpscRing::new(2));
        let dropped = AtomicU64::new(0);
        push_samples(&[1.0_f32, 1.0, 1.0], 1, &ring, &dropped);
        assert_eq!(dropped.load(std::sync::atomic::Ordering::Relaxed), 1);
    }
}
