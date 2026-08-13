//! Motor de Audio / Hi-Fi Core (module 5): decodificación en memoria con
//! `symphonia` (FLAC, WAV, ALAC, MP3, OGG...) y salida RAW bit-perfect con
//! `cpal`, orquestadas desde un hilo dedicado controlado por `mpsc`.

pub mod decoder;
#[cfg(target_os = "linux")]
pub mod mpris;
pub mod output;
pub mod player;
pub mod spectrum;

pub use decoder::{decode_file, AudioSpec, DecodedAudio};
pub use player::{AudioPlayer, PlaybackState, TrackMetadata};
pub use spectrum::BAR_COUNT;
