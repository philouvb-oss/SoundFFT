# SoundFFT

Visualiseur **FFT temps réel** écrit en Rust, avec une interface **egui**.

> ⚠️ Projet en cours de développement. La version `0.1.0` est en préparation.

## Objectif

Afficher, pendant la lecture, l'analyse spectrale d'un son :

- **spectrogramme** défilant,
- **spectre instantané** (courbe + pics maintenus),
- **vue 3D** (surface temps / fréquence / amplitude).

## Sources prévues

| Source | Détail |
| --- | --- |
| Fichiers audio | Décodage en flux via Symphonia (WAV, FLAC, MP3, Ogg, AAC/M4A, ALAC selon features) |
| Microphone | Capture en direct via `cpal` |
| Flux HTTP(S) | Flux audio progressifs type Icecast, via `reqwest` + Symphonia |

Les canaux sont mixés en mono et la fréquence d'échantillonnage native est conservée.

## Fonctionnalités prévues

- Taille FFT configurable : 1024 → 16384 points, fenêtrage Hann / Blackman-Harris, recouvrement 50 / 75 %.
- Échelle de fréquences linéaire ou logarithmique, plage ajustable.
- Colormaps (viridis, inferno, turbo, magma, gris), thèmes clair / sombre.
- Glisser-déposer de fichier, lecture / pause / seek / volume.
- Zoom, déplacement, survol avec valeurs, plein écran, export PNG.
- Interface redimensionnable sur Linux, Windows et macOS.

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

## Organisation Git

Le dépôt suit un **Git Flow** :

- `main` : versions stables, tags `v0.x.y` ;
- `develop` : branche d'intégration ;
- `feature/*` : une branche par lot de travail, intégrée via PR vers `develop` ;
- `release/*` et `hotfix/*` : stabilisation et corrections urgentes.

Dépôt : <https://github.com/philouvb-oss/SoundFFT> (privé).

## Licence

À définir.
