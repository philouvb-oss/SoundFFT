# SoundFFT

Visualiseur **FFT temps réel** écrit en Rust, avec une interface **egui**.

## Objectif

Afficher, pendant la lecture ou la capture, l'analyse spectrale d'un son :

- **spectrogramme** défilant,
- **spectre instantané** (barres + pics maintenus),
- **vue 3D** (surface temps / fréquence / amplitude, rotation et zoom à la souris).

## Sources

| Source | Détail |
| --- | --- |
| Fichiers audio | Décodage en flux via Symphonia (WAV, FLAC, MP3, Ogg, AAC/M4A, ALAC selon features) |
| Microphone | Capture en direct via `cpal` (périphérique par défaut) |
| Flux HTTP(S) | Flux audio progressifs via `reqwest` + Symphonia |

Déposez un fichier dans la fenêtre ou utilisez le bouton « Ouvrir un fichier… » (aussi dans le menu Fichier). Le panneau de gauche permet également de choisir le microphone ou saisir une URL audio. Les canaux sont mixés en mono et la fréquence d'échantillonnage native est conservée pour l'analyse ; rodio gère le rééchantillonnement de la sortie.

Sous Linux, l'application s'exécute via X11 (XWayland sur une session Wayland) lorsque `DISPLAY` est défini, car winit 0.30 ne gère pas le glisser-déposer sous Wayland. Le rendu peut alors être légèrement flou avec une mise à l'échelle fractionnaire.

## Fonctionnalités

- Taille FFT configurable : 1024 → 16384 points, fenêtrage Hann / Blackman-Harris, recouvrement 50 / 75 %.
- Échelle de fréquences linéaire ou logarithmique, plage ajustable.
- Colormaps (viridis, inferno, turbo, magma, gris), thèmes clair / sombre.
- Lecture / pause / volume, plein écran (`F11`), raccourci lecture (`Espace`).
- Export du spectrogramme en PNG (chemin configurable dans le panneau de gauche).
- Interface redimensionnable sur Linux, Windows et macOS.

## Téléchargement

Les binaires Linux (x86_64), Windows (x86_64) et macOS (Intel et Apple Silicon) sont joints à chaque [release](https://github.com/philouvb-oss/SoundFFT/releases). Ils ne sont pas signés : Windows SmartScreen et macOS Gatekeeper affichent un avertissement au premier lancement.

## Construction

```bash
cargo build --release
cargo run
```

Vérifications :

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

La CI exécute ces vérifications et un build release sur Linux, Windows et macOS.

## Organisation Git

Le dépôt suit un **Git Flow** :

- `main` : versions stables, tags `v0.x.y` ;
- `develop` : branche d'intégration ;
- `feature/*` : une branche par lot de travail, intégrée via PR vers `develop` ;
- `release/*` et `hotfix/*` : stabilisation et corrections urgentes.

Dépôt : <https://github.com/philouvb-oss/SoundFFT>

## Licence

À définir.
