use std::fs::File;
use std::io::ErrorKind;
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use rodio::{SampleRate, Source};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::ring::SpscRing;

/// Source audio décodée à la volée, sans charger le fichier entier en mémoire.
///
/// Les trames sont mixées en mono. La fréquence d'échantillonnage est celle du
/// flux ; rodio se charge du rééchantillonnage vers le périphérique de sortie.
pub struct FileSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    sample_rate: SampleRate,
    channels: NonZeroU16,
    total_duration: Option<Duration>,
    samples: Vec<f32>,
    cursor: usize,
    finished: bool,
    analysis: Option<Arc<SpscRing>>,
}

impl FileSource {
    pub fn open(path: &Path, analysis: Option<Arc<SpscRing>>) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;

        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
            hint.with_extension(extension);
        }

        Self::from_media(Box::new(file), hint, analysis)
    }

    /// Construit une source depuis n'importe quel `MediaSource` Symphonia.
    pub fn from_media(
        media: Box<dyn MediaSource>,
        hint: Hint,
        analysis: Option<Arc<SpscRing>>,
    ) -> Result<Self> {
        let stream = MediaSourceStream::new(media, Default::default());
        let probed = symphonia::default::get_probe().format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )?;

        let format = probed.format;
        let params = format
            .default_track()
            .ok_or_else(|| anyhow!("aucune piste audio par défaut"))?
            .codec_params
            .clone();

        let sample_rate = params
            .sample_rate
            .and_then(SampleRate::new)
            .ok_or_else(|| anyhow!("fréquence d'échantillonnage inconnue"))?;
        let channels = params
            .channels
            .and_then(|channels| NonZeroU16::new(channels.count() as u16))
            .unwrap_or_else(|| NonZeroU16::new(1).expect("1 est non nul"));

        let decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default())?;

        let total_duration = params
            .n_frames
            .map(|frames| Duration::from_secs_f64(frames as f64 / f64::from(sample_rate.get())));

        Ok(Self {
            format,
            decoder,
            sample_rate,
            channels,
            total_duration,
            samples: Vec::new(),
            cursor: 0,
            finished: false,
            analysis,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.get()
    }

    fn next_sample(&mut self) -> Option<f32> {
        loop {
            if self.cursor < self.samples.len() {
                let sample = self.samples[self.cursor];
                self.cursor += 1;
                // Ne jamais bloquer le thread audio : si l'analyse prend du
                // retard (fenêtre masquée, dialogue ouvert), on perd
                // l'échantillon pour l'affichage, pas pour l'écoute.
                if let Some(ring) = &self.analysis {
                    let _ = ring.push(sample);
                }
                return Some(sample);
            }

            if self.finished {
                return None;
            }

            match self.format.next_packet() {
                Ok(packet) => match self.decoder.decode(&packet) {
                    Ok(decoded) => {
                        let mono = Self::mono_samples(&decoded, usize::from(self.channels.get()));
                        self.samples = mono;
                        self.cursor = 0;
                    }
                    Err(SymphoniaError::ResetRequired) => {
                        self.decoder.reset();
                    }
                    Err(error) => {
                        eprintln!("paquet audio ignoré : {error}");
                    }
                },
                Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                    self.finished = true;
                    return None;
                }
                Err(error) => {
                    eprintln!("fin de lecture : {error}");
                    self.finished = true;
                    return None;
                }
            }
        }
    }

    fn mono_samples(decoded: &AudioBufferRef<'_>, channels: usize) -> Vec<f32> {
        let mut buffer = decoded.make_equivalent::<f32>();
        decoded.convert(&mut buffer);
        let frames = buffer.frames();
        let mut samples = Vec::with_capacity(frames);

        for frame in 0..frames {
            let mut sum = 0.0;
            for channel in 0..channels {
                sum += buffer.chan(channel)[frame];
            }
            samples.push(sum / channels as f32);
        }
        samples
    }
}

impl Iterator for FileSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_sample()
    }
}

impl Source for FileSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    /// Toujours 1 : les échantillons produits sont déjà mixés en mono.
    fn channels(&self) -> NonZeroU16 {
        NonZeroU16::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;
    use std::path::Path;

    use super::*;

    fn write_sine_wav(path: &Path, sample_rate: u32, frequency: f32, seconds: f32) -> usize {
        let frames = (sample_rate as f32 * seconds) as usize;
        let mut bytes = Vec::with_capacity(44 + frames * 2);
        let data_len = (frames * 2) as u32;

        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());

        for frame in 0..frames {
            let phase = 2.0 * PI * frequency * frame as f32 / sample_rate as f32;
            let value = (phase.sin() * 0.5 * i16::MAX as f32) as i16;
            bytes.extend_from_slice(&value.to_le_bytes());
        }

        std::fs::write(path, bytes).expect("écriture du WAV de test");
        frames
    }

    fn power_at(samples: &[f32], frequency: f32, sample_rate: u32) -> f32 {
        let mut real = 0.0;
        let mut imaginary = 0.0;
        for (index, &sample) in samples.iter().enumerate() {
            let phase = 2.0 * PI * frequency * index as f32 / sample_rate as f32;
            real += sample * phase.cos();
            imaginary += sample * phase.sin();
        }
        real * real + imaginary * imaginary
    }

    #[test]
    fn decodes_streaming_wav_to_mono() {
        let dir = tempfile::tempdir().expect("répertoire temporaire");
        let path = dir.path().join("sine.wav");
        let sample_rate = 44_100;
        let frames = write_sine_wav(&path, sample_rate, 440.0, 0.25);

        let source = FileSource::open(&path, None).expect("ouverture du WAV");
        assert_eq!(source.sample_rate(), sample_rate);
        assert_eq!(source.channels().get(), 1);

        let samples: Vec<f32> = source.collect();
        assert_eq!(samples.len(), frames);
        assert!(
            power_at(&samples, 440.0, sample_rate)
                > power_at(&samples, 1_000.0, sample_rate) * 10.0
        );
    }

    #[test]
    fn stereo_file_is_played_as_mono() {
        let dir = tempfile::tempdir().expect("répertoire temporaire");
        let path = dir.path().join("stereo.wav");
        let frames = write_sine_wav(&path, 8_000, 440.0, 0.1) / 2;
        // Réinterprète le WAV mono comme un WAV stéréo (canaux, débit, bloc).
        let mut bytes = std::fs::read(&path).expect("lecture du WAV de test");
        bytes[22..24].copy_from_slice(&2_u16.to_le_bytes());
        bytes[28..32].copy_from_slice(&32_000_u32.to_le_bytes());
        bytes[32..34].copy_from_slice(&4_u16.to_le_bytes());
        std::fs::write(&path, bytes).expect("écriture du WAV stéréo");

        let source = FileSource::open(&path, None).expect("ouverture du WAV");
        assert_eq!(source.channels().get(), 1);
        assert_eq!(source.count(), frames);
    }

    #[test]
    fn full_analysis_ring_does_not_block_playback() {
        let dir = tempfile::tempdir().expect("répertoire temporaire");
        let path = dir.path().join("sine.wav");
        let frames = write_sine_wav(&path, 8_000, 440.0, 0.1);

        let ring = Arc::new(SpscRing::new(16));
        let source = FileSource::open(&path, Some(Arc::clone(&ring))).expect("ouverture du WAV");
        assert_eq!(source.count(), frames);
        assert_eq!(ring.len(), 16);
    }

    #[test]
    fn feeds_analysis_ring() {
        let dir = tempfile::tempdir().expect("répertoire temporaire");
        let path = dir.path().join("sine.wav");
        let frames = write_sine_wav(&path, 8_000, 440.0, 0.1);

        let ring = Arc::new(SpscRing::new(1 << 16));
        let source = FileSource::open(&path, Some(Arc::clone(&ring))).expect("ouverture du WAV");
        assert_eq!(source.count(), frames);
        assert_eq!(ring.len(), frames);
    }
}
