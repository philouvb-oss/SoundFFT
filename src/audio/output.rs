use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};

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
        let sink = DeviceSinkBuilder::open_default_sink()?;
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
