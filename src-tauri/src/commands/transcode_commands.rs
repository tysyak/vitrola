use std::path::Path;

use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::transcode;

#[tauri::command]
pub async fn transcode_track(
    state: State<'_, AppState>,
    source_path: String,
    source_hash: String,
    target_format: String,
    target_bitrate: Option<u32>,
) -> Result<String, AppError> {
    let ffmpeg_binary = state.config().paths.path_binary_ffmpeg.clone();

    let dest = transcode::transcode_track(
        Path::new(&ffmpeg_binary),
        Path::new(&source_path),
        &source_hash,
        &target_format,
        target_bitrate,
    )
    .await?;

    Ok(dest.to_string_lossy().into_owned())
}
