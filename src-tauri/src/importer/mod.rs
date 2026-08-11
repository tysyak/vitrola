//! Módulo de Auto-Descubrimiento / Library Importer (module 8): escaneo de
//! la jerarquía Artista/Álbum/Pista existente, con fallback a metadatos de
//! carpeta cuando los tags internos vienen vacíos, hashing blake3 y batch
//! insert transaccional en SQLite.

pub mod cover;
pub mod hasher;
pub mod scanner;

pub use scanner::{
    count_audio_files, import_library, insert_scanned_tracks, scan_library,
    scan_library_with_progress, ImportSummary, ScanProgress, ScannedTrack,
};
