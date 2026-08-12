//! Edición de Metadatos / Tagging API (module 6): I/O nativo de tags con
//! `lofty`, más clientes de MusicBrainz y Cover Art Archive con rate
//! limiting compartido (1 req/seg).

pub mod cover_art_archive;
pub mod lofty_io;
pub mod musicbrainz;
pub mod rate_limiter;

pub(crate) const USER_AGENT: &str = concat!(
    "Vitrola/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/vitrola-app/vitrola)"
);

pub use cover_art_archive::CoverArtArchiveClient;
pub use lofty_io::{copy_tags, read_tags, write_tags, TagSnapshot};
pub use musicbrainz::{MusicBrainzClient, MusicBrainzRecording};
