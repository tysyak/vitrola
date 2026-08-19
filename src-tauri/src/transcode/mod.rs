//! Transcodificación y Perfiles / On-the-fly Transcoding (module 3):
//! invocación asíncrona de ffmpeg con caché en `~/.cache/vitrola/transcode`
//! e integridad de tags (se copian los del original al destino).

pub mod cache;
pub mod ffmpeg;
pub mod policy;

pub use ffmpeg::transcode_track;
