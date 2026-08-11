//! Motor de Plantillas y Rutas (module 9): `config.toml` (rutas globales +
//! plantillas + delimitadores), renderizado de plantillas y saneamiento de
//! nombres de archivo antes de escribir en el host o en el dispositivo.

pub mod config;
pub mod sanitize;
pub mod template;

pub use config::AppConfig;
pub use template::{
    render_album_path, render_mix_path, render_playlist_path, render_template, render_track_path,
    TrackContext,
};
