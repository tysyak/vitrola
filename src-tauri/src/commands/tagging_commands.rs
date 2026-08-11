use std::path::Path;

use lofty::picture::MimeType;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::tagging::{self, MusicBrainzRecording, TagSnapshot};

/// DTO de tags para el límite de IPC: `lofty::picture::MimeType` no
/// implementa `Serialize`/`Deserialize` (no tiene feature `serde`), así
/// que la portada cruza como `(bytes, "image/jpeg")` en vez del tipo
/// interno de lofty.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TagFields {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub picture: Option<(Vec<u8>, String)>,
}

impl From<TagFields> for TagSnapshot {
    fn from(dto: TagFields) -> Self {
        TagSnapshot {
            title: dto.title,
            artist: dto.artist,
            album: dto.album,
            genre: dto.genre,
            track: dto.track,
            year: dto.year,
            picture: dto
                .picture
                .map(|(bytes, mime)| (bytes, MimeType::from_str(&mime))),
        }
    }
}

#[tauri::command]
pub fn write_tags(file_path: String, tags: TagFields) -> Result<(), AppError> {
    Ok(tagging::write_tags(Path::new(&file_path), &tags.into())?)
}

#[tauri::command]
pub async fn fetch_musicbrainz_metadata(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<MusicBrainzRecording>, AppError> {
    Ok(state.musicbrainz.search_recordings(&query).await?)
}

#[tauri::command]
pub async fn fetch_cover_art(
    state: State<'_, AppState>,
    release_mbid: String,
) -> Result<Vec<u8>, AppError> {
    Ok(state
        .cover_art_archive
        .fetch_front_cover(&release_mbid)
        .await?)
}
