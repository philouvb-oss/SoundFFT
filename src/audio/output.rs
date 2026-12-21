use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use cpal::traits::HostTrait;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};

use super::device;
use super::file_source::FileSource;
use super::ring::SpscRing;

/// Sortie audio et contrôle de lecture.
pub struct AudioPlayer {
    // Maintenir le sink en vie est nécessaire : sa destruction arrête la lecture.
    _sink: MixerDeviceSink,
    player: Player,
}

impl AudioPlayer {
    pub fn new() -> Result<Self> {
        let server = cpal::default_host()
            .output_devices()
            .ok()
            .and_then(device::sound_server)
            .and_then(|device| DeviceSinkBuilder::from_device(device).ok())
            .and_then(|builder| builder.open_stream().ok());
        let mut sink = match server {
            Some(sink) => sink,
            None => DeviceSinkBuilder::open_default_sink()?,
        };
        // La fermeture du sink à la sortie de l'application est voulue.
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        Ok(Self {
            _sink: sink,
            player,
        })
    }

    /// Remplace la source courante et démarre la lecture d'un fichier.
    /// Retourne la fréquence d'échantillonnage native de la source.
    pub fn play_file(&self, path: &Path, analysis: Option<Arc<SpscRing>>) -> Result<u32> {
        let source = FileSource::open(path, analysis)?;
        self.play_source(source)
    }

    /// Décode un flux HTTP(S) et retourne sa fréquence d'échantillonnage native.
    pub fn play_http(&self, url: &str, analysis: Option<Arc<SpscRing>>) -> Result<u32> {
        let (media, hint) = super::http::open(url)?;
        let source = FileSource::from_media(media, hint, analysis)?;
        self.play_source(source)
    }

    fn play_source(&self, source: FileSource) -> Result<u32> {
        let sample_rate = source.sample_rate();
        self.player.stop();
        self.player.append(source);
        self.player.play();
        Ok(sample_rate)
    }

    pub fn toggle(&self) {
        if self.player.is_paused() {
            self.player.play();
        } else {
            self.player.pause();
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.player.set_volume(volume.clamp(0.0, 1.0));
    }

    pub fn stop(&self) {
        self.player.stop();
    }
}
