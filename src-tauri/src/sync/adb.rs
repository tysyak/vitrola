//! Vía ADB (module 2, "rápida"). Implementación real para Linux con el
//! crate `adb_client` (Rust puro, backend USB sobre `rusb` — el mismo
//! crate del que ya depende el proyecto para USB genérico), sin invocar el
//! binario `adb` como proceso externo. Mismo criterio de aislamiento por
//! plataforma que `sync::mtp` (`cfg(target_os = "linux")`, ver nota de
//! portabilidad de `CLAUDE.md`).
//!
//! A diferencia de MTP (árbol de carpetas relativo al storage), ADB ve el
//! sistema de archivos real del teléfono — las rutas que arma este módulo
//! son siempre relativas a `ANDROID_STORAGE_ROOT`, el mismo criterio que
//! usa `target_dir` para MTP (relativo a la raíz del storage), así que
//! `sync_commands.rs` arma `device_file_path` igual para los dos
//! transportes sin distinguir cuál es.

use std::path::Path;

use crate::error::SyncError;

/// Raíz del almacenamiento compartido en cualquier Android moderno
/// (`/sdcard` es un symlink a esto). `target_dir` elegido por el usuario
/// (vía el explorador de carpetas ADB) es siempre relativo a esta raíz.
pub const ANDROID_STORAGE_ROOT: &str = "/storage/emulated/0";

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::fs::File;
    use std::path::Path;

    use adb_client::usb::ADBUSBDevice;
    use adb_client::{ADBDeviceExt, ADBListItemType, RustADBError};

    use crate::error::SyncError;

    use super::ANDROID_STORAGE_ROOT;

    /// `adb_client` reclama la interfaz USB en exclusiva, así que si hay
    /// un servidor `adb` del sistema corriendo (Android Studio, Flutter o
    /// `scrcpy` lo levantan solos) la apertura falla con "Device is busy".
    /// Es un caso con solución concreta del lado del usuario, así que se
    /// distingue de un error de comunicación cualquiera para que el
    /// frontend pueda decir qué hacer en vez de mostrar "no se encontró el
    /// dispositivo".
    fn map_error(err: RustADBError) -> SyncError {
        let text = err.to_string();
        if text.contains("Device is busy") {
            return SyncError::AdbServerBusy;
        }
        SyncError::Adb(text)
    }

    /// Reimplementa la resolución de ruta que hace `adb_client` internamente
    /// (el helper real, `get_default_adb_key_path`, no es público) — mismo
    /// criterio: `$ANDROID_USER_HOME/android/adbkey` o, si no está seteada,
    /// `~/.android/adbkey` (el mismo archivo que ya usa el `adb` real).
    fn default_adb_key_path() -> Result<std::path::PathBuf, SyncError> {
        let android_user_home =
            std::env::var("ANDROID_USER_HOME").ok().map(|home| std::path::PathBuf::from(home).join("android"));
        let dot_android = std::env::home_dir().map(|home| home.join(".android"));
        android_user_home
            .or(dot_android)
            .map(|dir| dir.join("adbkey"))
            .ok_or_else(|| SyncError::Adb("no se pudo determinar el directorio de usuario para la clave ADB".into()))
    }

    fn absolute(path_segments: &[String]) -> String {
        if path_segments.is_empty() {
            ANDROID_STORAGE_ROOT.to_string()
        } else {
            format!("{ANDROID_STORAGE_ROOT}/{}", path_segments.join("/"))
        }
    }

    #[derive(Clone, serde::Serialize)]
    pub struct AdbDeviceSummary {
        pub vendor_id: u16,
        pub product_id: u16,
        pub description: String,
    }

    /// Detección sin conectar — análoga a `mtp::list_devices`.
    pub fn list_devices() -> Result<Vec<AdbDeviceSummary>, SyncError> {
        Ok(adb_client::usb::find_all_connected_adb_devices()
            .map_err(map_error)?
            .into_iter()
            .map(|d| AdbDeviceSummary { vendor_id: d.vendor_id, product_id: d.product_id, description: d.device_description })
            .collect())
    }

    /// Conecta con el dispositivo `(vendor_id, product_id)`. Usa
    /// `~/.android/adbkey` (el mismo archivo y formato que ya genera el
    /// `adb` real) — si no existe, se pide correr `adb devices` una vez en
    /// vez de generar y persistir una clave propia (ver plan: evita sumar
    /// una dependencia de cifrado nueva solo para esto). Sin ese archivo,
    /// el crate igual conectaría con una clave aleatoria nueva en cada
    /// llamada, pidiendo re-autorizar el teléfono cada vez — mejor fallar
    /// con un mensaje claro que dejar eso pasar silenciosamente.
    pub fn open_at(vendor_id: u16, product_id: u16) -> Result<ADBUSBDevice, SyncError> {
        let key_path = default_adb_key_path()?;
        if !key_path.exists() {
            return Err(SyncError::Adb(format!(
                "no se encontró una clave ADB en {} — corre `adb devices` una vez desde una terminal para generarla y autorizar este equipo en el teléfono",
                key_path.display()
            )));
        }
        ADBUSBDevice::new(vendor_id, product_id).map_err(map_error)
    }

    pub fn serial_number(device: &mut ADBUSBDevice) -> Result<String, SyncError> {
        let mut stdout = Vec::new();
        device
            .shell_command(&"getprop ro.serialno", Some(&mut stdout), None)
            .map_err(map_error)?;
        Ok(String::from_utf8_lossy(&stdout).trim().to_string())
    }

    fn is_directory(item: &ADBListItemType) -> Option<&str> {
        match item {
            ADBListItemType::Directory(entry) => Some(&entry.name),
            _ => None,
        }
    }

    /// A diferencia de MTP (`is_audio_filetype`, clasificado por `libmtp` a
    /// partir del propio archivo), ADB solo expone el nombre — así que acá
    /// el filtro es por extensión. Sin esto, "Escanear teléfono" traía
    /// carátulas (`cover.jpg`/`folder.jpg`), playlists (`.m3u`), metadata de
    /// escritorio (`.directory`, `.database_uuid`) e incluso el propio
    /// marcador de identidad (`.vitrola-device`, sin extensión reconocida)
    /// como si fueran canciones huérfanas.
    fn is_audio_extension(name: &str) -> bool {
        const AUDIO_EXTENSIONS: &[&str] = &[
            "flac", "wav", "alac", "ape", "aiff", "aif", "mp3", "aac", "m4a", "ogg", "opus", "wma", "mp2", "dsf",
            "dff",
        ];
        Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
    }

    /// Nombres de las subcarpetas directas de `path_segments` (vacío = raíz
    /// del storage) — mismo criterio que `mtp::list_folders`.
    pub fn list_folders(device: &mut ADBUSBDevice, path_segments: &[String]) -> Result<Vec<String>, SyncError> {
        let entries = device.list(&absolute(path_segments)).map_err(map_error)?;
        let mut names: Vec<String> = entries.iter().filter_map(|e| is_directory(e).map(str::to_string)).collect();
        names.sort();
        Ok(names)
    }

    /// Crea `name` dentro de `path_segments` (vía `mkdir -p`, no hay
    /// comando nativo de creación de carpetas en el protocolo ADB) y
    /// devuelve la lista de subcarpetas resultante.
    pub fn create_folder_at(
        device: &mut ADBUSBDevice,
        path_segments: &[String],
        name: &str,
    ) -> Result<Vec<String>, SyncError> {
        let parent = absolute(path_segments);
        device
            .shell_command(&format!("mkdir -p '{parent}/{name}'"), None, None)
            .map_err(map_error)?;
        list_folders(device, path_segments)
    }

    pub struct RemoteFileInfo {
        pub name: String,
        pub size: u64,
        pub path: String,
    }

    /// Recorre `path_segments` recursivamente listando archivos — mismo
    /// criterio y misma forma de progreso que `mtp::list_files_recursive`
    /// (un viaje por carpeta, no por archivo) para que
    /// `adopt_existing_files` no tenga que distinguir el transporte.
    pub fn list_files_recursive(
        device: &mut ADBUSBDevice,
        path_segments: &[String],
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<Vec<RemoteFileInfo>, SyncError> {
        let mut out = Vec::new();
        let mut stack = vec![(absolute(path_segments), path_segments.join("/"))];
        let mut folders_scanned = 0usize;

        while let Some((abs_path, prefix)) = stack.pop() {
            for entry in device.list(&abs_path).map_err(map_error)? {
                match entry {
                    ADBListItemType::Directory(item) if item.name != "." && item.name != ".." => {
                        let full_path =
                            if prefix.is_empty() { item.name.clone() } else { format!("{prefix}/{}", item.name) };
                        stack.push((format!("{abs_path}/{}", item.name), full_path));
                    }
                    ADBListItemType::File(item) if is_audio_extension(&item.name) => {
                        let full_path =
                            if prefix.is_empty() { item.name.clone() } else { format!("{prefix}/{}", item.name) };
                        out.push(RemoteFileInfo { name: item.name, size: u64::from(item.size), path: full_path });
                    }
                    _ => {}
                }
            }
            folders_scanned += 1;
            on_progress(folders_scanned, out.len());
        }

        Ok(out)
    }

    /// Sube `local` al dispositivo ya conectado, en `remote_path` (relativo
    /// a `ANDROID_STORAGE_ROOT`) — crea el directorio destino primero (a
    /// diferencia de MTP, el `push` de ADB no crea carpetas intermedias).
    pub fn push_file(local: &Path, device: &mut ADBUSBDevice, remote_path: &str) -> Result<(), SyncError> {
        let full_remote = format!("{ANDROID_STORAGE_ROOT}/{remote_path}");
        if let Some((dir, _)) = full_remote.rsplit_once('/') {
            device.shell_command(&format!("mkdir -p '{dir}'"), None, None).map_err(map_error)?;
        }
        let mut file = File::open(local).map_err(|e| SyncError::Adb(e.to_string()))?;
        device.push(&mut file, &full_remote).map_err(map_error)
    }

    pub fn pull_file(device: &mut ADBUSBDevice, remote_path: &str, local: &Path) -> Result<(), SyncError> {
        let full_remote = format!("{ANDROID_STORAGE_ROOT}/{remote_path}");
        let mut file = File::create(local).map_err(|e| SyncError::Adb(e.to_string()))?;
        device.pull(&full_remote, &mut file).map_err(map_error)
    }
}

#[cfg(target_os = "linux")]
pub use linux_impl::{
    create_folder_at, list_devices, list_files_recursive, list_folders, open_at, push_file as push_file_to_device,
    pull_file as pull_file_from_device, serial_number, AdbDeviceSummary, RemoteFileInfo,
};

/// Atajo de un solo archivo sin reutilizar una conexión ya abierta — mismo
/// criterio que `mtp::push_file`/`mtp::pull_file`.
#[cfg(target_os = "linux")]
pub fn push_file(local: &Path, vendor_id: u16, product_id: u16, remote_path: &str) -> Result<(), SyncError> {
    let mut device = linux_impl::open_at(vendor_id, product_id)?;
    linux_impl::push_file(local, &mut device, remote_path)
}

#[cfg(target_os = "linux")]
pub fn pull_file(vendor_id: u16, product_id: u16, remote_path: &str, local: &Path) -> Result<(), SyncError> {
    let mut device = linux_impl::open_at(vendor_id, product_id)?;
    linux_impl::pull_file(&mut device, remote_path, local)
}

#[cfg(not(target_os = "linux"))]
pub fn push_file(_local: &Path, _vendor_id: u16, _product_id: u16, _remote_path: &str) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::adb::push_file"))
}

#[cfg(not(target_os = "linux"))]
pub fn pull_file(_vendor_id: u16, _product_id: u16, _remote_path: &str, _local: &Path) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::adb::pull_file"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_os = "linux"))]
    use crate::error::ErrorCode;

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn push_and_pull_are_not_implemented_yet_outside_linux() {
        assert_eq!(
            push_file(Path::new("/tmp/a.flac"), 0, 0, "Music/a.flac").unwrap_err().code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
        assert_eq!(
            pull_file(0, 0, "Music/a.flac", Path::new("/tmp/a.flac")).unwrap_err().code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
    }

    /// Requiere un teléfono Android conectado por USB con depuración
    /// habilitada y ya autorizado (o `~/.android/adbkey` recién generada
    /// por el `adb` real) — no corre en CI.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn detects_and_opens_a_real_device_and_reads_its_serial() {
        let devices = list_devices().expect("fallo al enumerar dispositivos ADB");
        let first = devices.first().expect("ningún dispositivo ADB detectado");
        let mut device = open_at(first.vendor_id, first.product_id).expect("no se pudo conectar");
        let serial = serial_number(&mut device).expect("no se pudo leer el número de serie");
        assert!(!serial.trim().is_empty());
    }
}
