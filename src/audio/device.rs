//! Choix du périphérique audio.

use cpal::traits::DeviceTrait;

/// Retourne le périphérique ALSA `pulse` s'il figure dans la liste.
///
/// Sous Linux, le `default` d'ALSA peut désigner directement la carte interne
/// lorsque `pipewire-alsa` n'est pas installé : le son contourne alors le
/// serveur audio et la sortie choisie par l'utilisateur. Sur les autres
/// systèmes, aucun périphérique ne porte cet identifiant.
pub fn sound_server(mut devices: impl Iterator<Item = cpal::Device>) -> Option<cpal::Device> {
    devices.find(|device| device.id().is_ok_and(|id| id.id() == "pulse"))
}
