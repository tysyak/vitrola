pub mod audio;
pub mod commands;
pub mod db;
pub mod error;
pub mod importer;
pub mod path_router;
pub mod state;
pub mod sync;
pub mod tagging;
#[cfg(test)]
pub mod test_support;
pub mod transcode;
pub mod usb;

use tauri::Manager;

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
      let conn = db::open(data_dir.join("furina.db"))?;
      app.manage(AppState::new(conn));

      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      commands::settings_commands::get_locale,
      commands::settings_commands::set_locale,
      commands::settings_commands::get_theme,
      commands::settings_commands::set_theme,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
