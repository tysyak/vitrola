pub mod audio;
pub mod commands;
pub mod db;
pub mod error;
pub mod importer;
pub mod mpd;
pub mod path_router;
pub mod state;
pub mod sync;
pub mod tagging;
#[cfg(test)]
pub mod test_support;
pub mod transcode;
pub mod usb;
pub mod youtube;

use tauri::Manager;

use path_router::AppConfig;
use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_fs::init())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      let data_dir = app.path().app_data_dir()?;
      std::fs::create_dir_all(&data_dir)?;
      let conn = db::open(data_dir.join("vitrola.db"))?;

      let config_path = app.path().app_config_dir()?.join("config.toml");
      let config = AppConfig::load_or_create(&config_path)?;

      app.manage(AppState::new(conn, config, app.handle().clone())?);

      // Restaura el volumen guardado en la sesión anterior (module 11:
      // `app_settings` es donde se persisten preferencias de usuario
      // independientes de los `.toml` del sistema). Si no hay nada
      // guardado todavía (primer arranque), se queda en el 1.0 por
      // defecto de `AudioPlayer::spawn`.
      let state = app.state::<AppState>();
      if let Some(volume) = db::queries::get_setting(&state.db(), "volume")?
        .and_then(|v| v.parse::<f32>().ok())
      {
        state.audio.set_volume(volume);
      }

      // Restaura el dispositivo de salida elegido en la sesión anterior;
      // si ya no está conectado, `resolve_output_device` (module 5) cae al
      // default del sistema sola, así que no hace falta validarlo aquí.
      if let Some(device_id) = db::queries::get_setting(&state.db(), "output_device")? {
        state.audio.set_output_device(Some(device_id));
      }

      // La conexión MPD configurada (module MPD) ya NO se restaura acá al
      // arrancar la app entera: hacerlo en este punto competía con Tauri
      // terminando de crear la ventana/WebView (el hilo de `MpdClient`
      // conecta y emite el primer `status`/cola casi de inmediato, y esa
      // carrera contra la creación de la ventana la dejaba sin pintar
      // nada). Ahora se conecta recién cuando el usuario entra a la
      // sección MPD (ver `ensure_mpd_connected` / `Mpd.svelte`), momento en
      // el que la ventana ya está completamente creada e interactiva.

      // Servicio MPRIS (D-Bus): expone lo que está sonando al widget de
      // medios del escritorio/playerctl/teclas multimedia. Corre en su
      // propio hilo (ver audio::mpris) y nunca bloquea el arranque de la
      // app si el bus de sesión no está disponible. Es exclusivo de Linux
      // (D-Bus no existe en Windows/macOS); un futuro port a Windows usaría
      // SMTC en su lugar, detrás del mismo cfg.
      #[cfg(target_os = "linux")]
      {
        let audio = app.state::<AppState>().audio.clone();
        audio::mpris::spawn(audio, app.handle().clone());
      }

      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      commands::settings_commands::get_locale,
      commands::settings_commands::set_locale,
      commands::settings_commands::get_theme,
      commands::settings_commands::set_theme,
      commands::importer_commands::import_library,
      commands::importer_commands::rescan_library,
      commands::importer_commands::get_tracks,
      commands::importer_commands::get_albums,
      commands::importer_commands::get_artists,
      commands::importer_commands::get_tracks_by_album,
      commands::importer_commands::get_tracks_by_artist,
      commands::path_router_commands::get_path_config,
      commands::path_router_commands::set_path_config,
      commands::path_router_commands::preview_path_template,
      commands::path_router_commands::get_default_templates,
      commands::usb_commands::list_usb_devices,
      commands::usb_commands::generate_udev_rule,
      commands::sync_commands::list_sync_targets,
      commands::sync_commands::preview_sync_plan,
      commands::sync_commands::sync_device,
      commands::sync_commands::list_mtp_devices,
      commands::sync_commands::register_sync_device,
      commands::sync_commands::identify_detected_device,
      commands::sync_commands::list_mtp_folders,
      commands::sync_commands::create_mtp_folder,
      commands::sync_commands::list_adb_devices,
      commands::sync_commands::list_adb_folders,
      commands::sync_commands::create_adb_folder,
      commands::sync_commands::list_device_folders,
      commands::sync_commands::create_device_folder,
      commands::sync_commands::adopt_existing_files,
      commands::sync_commands::get_cached_device_scan,
      commands::sync_commands::unregister_sync_device,
      commands::sync_commands::update_device_transcode_profile,
      commands::transcode_commands::transcode_track,
      commands::audio_commands::play_track,
      commands::audio_commands::pause_playback,
      commands::audio_commands::resume_playback,
      commands::audio_commands::stop_playback,
      commands::audio_commands::get_playback_state,
      commands::audio_commands::get_audio_spectrum,
      commands::audio_commands::seek_playback,
      commands::audio_commands::get_playback_position,
      commands::audio_commands::get_playback_duration,
      commands::audio_commands::get_volume,
      commands::audio_commands::set_volume,
      commands::audio_commands::get_output_devices,
      commands::audio_commands::get_output_device,
      commands::audio_commands::set_output_device,
      commands::tagging_commands::write_tags,
      commands::tagging_commands::fetch_musicbrainz_metadata,
      commands::tagging_commands::fetch_cover_art,
      commands::youtube_commands::probe_youtube_url,
      commands::youtube_commands::cancel_youtube_probe,
      commands::youtube_commands::get_youtube_preview_url,
      commands::youtube_commands::download_youtube_track,
      commands::youtube_commands::get_youtube_tracks,
      commands::youtube_commands::get_youtube_download_dir,
      commands::youtube_commands::delete_youtube_track,
      commands::youtube_commands::check_youtube_track_availability,
      commands::youtube_commands::get_video_tags,
      commands::youtube_commands::set_video_tags,
      commands::playlist_commands::create_playlist,
      commands::playlist_commands::get_playlists,
      commands::playlist_commands::get_playlist,
      commands::playlist_commands::get_playlist_tracks,
      commands::playlist_commands::get_playlist_items,
      commands::playlist_commands::add_track_to_playlist,
      commands::playlist_commands::remove_playlist_item,
      commands::playlist_commands::reorder_playlist_items,
      commands::playlist_commands::set_playlist_tags,
      commands::playlist_commands::delete_playlist,
      commands::mpd_commands::get_mpd_config,
      commands::mpd_commands::set_mpd_config,
      commands::mpd_commands::disconnect_mpd,
      commands::mpd_commands::get_mpd_connection_state,
      commands::mpd_commands::get_mpd_status,
      commands::mpd_commands::get_mpd_current_song,
      commands::mpd_commands::get_mpd_queue,
      commands::mpd_commands::mpd_play,
      commands::mpd_commands::mpd_play_id,
      commands::mpd_commands::mpd_pause,
      commands::mpd_commands::mpd_resume,
      commands::mpd_commands::mpd_stop,
      commands::mpd_commands::mpd_next,
      commands::mpd_commands::mpd_previous,
      commands::mpd_commands::mpd_seek,
      commands::mpd_commands::mpd_set_volume,
      commands::mpd_commands::mpd_set_random,
      commands::mpd_commands::mpd_set_repeat,
      commands::mpd_commands::mpd_search,
      commands::mpd_commands::mpd_add_to_queue,
      commands::mpd_commands::mpd_remove_from_queue,
      commands::mpd_commands::mpd_clear_queue,
      commands::mpd_commands::mpd_add_all,
      commands::mpd_commands::mpd_shuffle,
      commands::mpd_commands::get_mpd_art,
      commands::mpd_commands::get_mpd_albums,
      commands::mpd_commands::get_mpd_artists,
      commands::mpd_commands::get_mpd_album_songs,
      commands::mpd_commands::get_mpd_artist_songs,
      commands::mpd_commands::ensure_mpd_connected,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
