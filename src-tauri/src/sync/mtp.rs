//! Vía MTP (module 2). Implementación real para Linux usando `libmtp`
//! (dependencia de sistema ya declarada en `packaging/{arch,debian,fedora}`,
//! crate `libmtp-rs` — ver `Cargo.toml`, sección de target de Linux).
//! Windows queda como stub hasta abordarse aparte con la API nativa
//! (WPD/`winmtp`), que no tiene nada que ver con `libmtp` — de ahí el
//! `cfg(target_os = "linux")` aislando todo lo real en este archivo, tal
//! como pide la nota de portabilidad de `CLAUDE.md`.
//!
//! **La conexión es persistente y la maneja `sync::session`**, no este
//! módulo: las funciones de acá reciben un `MtpDevice` ya abierto y jamás
//! lo abren por su cuenta (salvo `open_device_at`, que es justamente lo
//! que usa la sesión). El motivo es empírico: en un teléfono real, abrir
//! una segunda sesión MTP después de cerrar la primera falla con
//! `PTP_ERROR_IO` y `libmtp` responde reseteando el USB, lo que tumba el
//! dispositivo entero — ver el encabezado de `sync::session`.

use std::path::Path;

use crate::error::SyncError;

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::path::Path;

    use libmtp_rs::device::raw::detect_raw_devices;
    use libmtp_rs::device::{MtpDevice, StorageSort};
    use libmtp_rs::error::{Error as MtpRsError, MtpErrorKind};
    use libmtp_rs::object::filetypes::Filetype;
    use libmtp_rs::object::Object;
    use libmtp_rs::storage::{files::FileMetadata, Parent, Storage};
    use libmtp_rs::util::CallbackReturn;

    use crate::error::SyncError;

    fn map_error(err: MtpRsError) -> SyncError {
        match &err {
            MtpRsError::MtpError { kind: MtpErrorKind::NoDeviceAttached, .. } => SyncError::DeviceNotFound,
            MtpRsError::MtpError { kind: MtpErrorKind::StorageFull, .. } => SyncError::StorageFull,
            _ => SyncError::Mtp(err.to_string()),
        }
    }

    #[derive(serde::Serialize)]
    pub struct MtpDeviceSummary {
        pub index: usize,
        pub friendly_name: String,
        /// Número de serie real (`MtpDevice::serial_number`) — para que el
        /// frontend pueda ocultar de "para registrar" los dispositivos que
        /// ya tienen un `Device.hw_id` igual a este (evita mostrar de
        /// nuevo un teléfono que ya se registró).
        pub hw_id: Option<String>,
        /// Ids USB del descriptor — los mismos que ve ADB para el mismo
        /// teléfono, así que sirven para reconocer un dispositivo ya
        /// registrado sin abrir una sesión (ver `Device.adb_vendor_id`).
        pub vendor_id: u16,
        pub product_id: u16,
    }

    /// `libmtp` enumera por su cuenta — es una detección aparte de la
    /// detección USB genérica (`usb::detect`, `rusb`); cruzarlas por índice
    /// sería frágil si un dispositivo es USB-visible pero no habla MTP.
    ///
    /// **No abre ninguna sesión MTP.** Antes sí lo hacía, para poder leer
    /// el nombre amigable y el serial de cada dispositivo, y esa era la
    /// causa raíz del bug que dejaba la sincronización inservible: la
    /// vista de Dispositivos llama a esta función en cada refresco, así
    /// que quemaba la primera sesión y la siguiente acción del usuario
    /// —registrar, explorar, sincronizar— era la segunda, que falla
    /// siempre y termina con `libmtp` reseteando el USB (ver el encabezado
    /// de `sync::session`). Todo lo que se muestra acá sale ahora de los
    /// descriptores, sin hablar PTP con el dispositivo.
    pub fn list_devices() -> Result<Vec<MtpDeviceSummary>, SyncError> {
        let raw_devices = detect_raw_devices().map_err(map_error)?;
        Ok(raw_devices
            .into_iter()
            .enumerate()
            .map(|(index, raw)| {
                let entry = raw.device_entry();
                let friendly_name = usb_product_name(entry.vendor_id, entry.product_id)
                    .unwrap_or_else(|| format!("{} {}", entry.vendor, entry.product).trim().to_string());
                // El serial real solo se puede leer con una sesión abierta.
                // No hace falta: la identidad de un dispositivo registrado
                // se resuelve por el marcador de `sync::marker`, que es
                // justamente independiente del transporte.
                MtpDeviceSummary {
                    index,
                    friendly_name,
                    hw_id: None,
                    vendor_id: entry.vendor_id,
                    product_id: entry.product_id,
                }
            })
            .collect())
    }

    /// Nombre de producto del descriptor USB (lo que muestra `lsusb`:
    /// "Armor 28 Ultra"), bastante más útil que el nombre genérico de la
    /// base de datos de `libmtp` ("MT65xx/67xx (MTP + ADB mode)"). Es una
    /// lectura de descriptor por el endpoint de control: no abre sesión
    /// PTP ni reclama la interfaz MTP, así que no arrastra el problema que
    /// documenta `list_devices`. Si falla por lo que sea, se cae al nombre
    /// de `libmtp`.
    fn usb_product_name(vendor_id: u16, product_id: u16) -> Option<String> {
        let devices = rusb::devices().ok()?;
        for device in devices.iter() {
            let descriptor = device.device_descriptor().ok()?;
            if descriptor.vendor_id() != vendor_id || descriptor.product_id() != product_id {
                continue;
            }
            let handle = device.open().ok()?;
            let name = handle.read_product_string_ascii(&descriptor).ok()?;
            let name = name.trim().to_string();
            return (!name.is_empty()).then_some(name);
        }
        None
    }

    /// Abre el dispositivo y carga su info de storage **una sola vez** — el
    /// resto de las funciones de este módulo reciben el `MtpDevice` ya
    /// listo y no vuelven a llamar `update_storage`. Antes cada
    /// `push_file` de un lote de sincronización la volvía a pedir por su
    /// cuenta (un viaje USB de más por canción), y en la práctica una de
    /// esas llamadas repetidas se quedó colgada en
    /// `libusb_bulk_transfer` (confirmado con gdb) a mitad de un lote de
    /// 17 pistas — no hacerlo de más es lo que evita el problema.
    fn open_at(index: usize) -> Result<MtpDevice, SyncError> {
        let raw_devices = detect_raw_devices().map_err(map_error)?;
        let raw = raw_devices.get(index).ok_or(SyncError::DeviceNotFound)?;
        let mut device = raw.open_uncached().ok_or(SyncError::DeviceNotFound)?;
        device.update_storage(StorageSort::ByFreeSpace).map_err(map_error)?;
        Ok(device)
    }

    pub fn open_device_at(index: usize) -> Result<MtpDevice, SyncError> {
        open_at(index)
    }

    pub fn open_first_device() -> Result<MtpDevice, SyncError> {
        open_at(0)
    }

    pub fn serial_number(device: &MtpDevice) -> Result<String, SyncError> {
        device.serial_number().map_err(map_error)
    }

    fn filetype_for_extension(ext: &str) -> Filetype {
        match ext.to_ascii_lowercase().as_str() {
            "flac" => Filetype::Flac,
            "wav" => Filetype::Wav,
            "mp3" => Filetype::Mp3,
            "ogg" => Filetype::Ogg,
            "m4a" => Filetype::M4a,
            "aac" => Filetype::Aac,
            // No es audio, pero es lo que se sube como marcador de
            // identidad (`sync::marker`): sin esto caería en
            // `UndefAudio` y el escaneo de "adoptar" lo ofrecería como
            // una canción huérfana más.
            "txt" => Filetype::Text,
            // ALAC/DSD y cualquier otro formato sin variante propia en
            // libmtp: mejor "audio sin definir" que fallar la sincronización
            // por un tipo que el propio `libmtp` no distingue.
            _ => Filetype::UndefAudio,
        }
    }

    /// Si `libmtp` clasifica el archivo como algún tipo de audio — usado
    /// para que el escaneo de "adoptar música existente" no traiga
    /// carátulas (`cover.jpg`), listas `.m3u`, `.directory` u otros
    /// archivos sueltos que suelen convivir con la música en una carpeta:
    /// son basura para este propósito, no canciones "huérfanas".
    fn is_audio_filetype(ftype: &Filetype) -> bool {
        matches!(
            ftype,
            Filetype::Wav
                | Filetype::Mp3
                | Filetype::Wma
                | Filetype::Ogg
                | Filetype::Audible
                | Filetype::UndefAudio
                | Filetype::Aac
                | Filetype::Flac
                | Filetype::Mp2
                | Filetype::M4a
        )
    }

    /// Crea (si hace falta) la cadena de carpetas de `remote_dir` (path
    /// relativo, segmentos separados por `/`, ya saneados por
    /// `path_router::sanitize`) y devuelve el `Parent` de la última.
    fn ensure_folder_path(storage: &Storage, remote_dir: &str) -> Result<Parent, SyncError> {
        let mut parent = Parent::Root;
        for segment in remote_dir.split('/').filter(|s| !s.is_empty()) {
            let existing = storage
                .files_and_folders(parent)
                .into_iter()
                .find(|f| matches!(f.ftype(), Filetype::Folder) && f.name() == segment)
                .map(|f| f.id());
            let id = match existing {
                Some(id) => id,
                None => storage.create_folder(segment, parent).map_err(map_error)?.0,
            };
            parent = Parent::Folder(id);
        }
        Ok(parent)
    }

    /// Resuelve `path_segments` a un `Parent` sin crear nada — a diferencia
    /// de `ensure_folder_path`, usada por `push_file`. Si algún segmento no
    /// existe, `SyncError::RemotePathNotFound`: es un error *lógico* (no
    /// hay una carpeta con ese nombre), no una falla del enlace, y la
    /// distinción importa porque `sync::session` suelta y reabre la
    /// conexión ante un error de enlace — cosa que en MTP cuesta varios
    /// segundos y no tendría ningún sentido pagar por una ruta mal
    /// tipeada.
    fn resolve_folder_path(storage: &Storage, path_segments: &[String]) -> Result<Parent, SyncError> {
        let mut parent = Parent::Root;
        for segment in path_segments {
            let id = storage
                .files_and_folders(parent)
                .into_iter()
                .find(|f| matches!(f.ftype(), Filetype::Folder) && f.name() == segment)
                .map(|f| f.id())
                .ok_or(SyncError::RemotePathNotFound)?;
            parent = Parent::Folder(id);
        }
        Ok(parent)
    }

    /// Nombres de las subcarpetas directas de `path_segments` (vacío =
    /// raíz del primer storage) — para que el usuario pueda explorar el
    /// árbol real del dispositivo al elegir dónde sincronizar en vez de
    /// escribir una ruta a mano.
    pub fn list_folders(device: &mut MtpDevice, path_segments: &[String]) -> Result<Vec<String>, SyncError> {
        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().ok_or(SyncError::DeviceNotFound)?;

        let parent = resolve_folder_path(storage, path_segments)?;
        let mut names: Vec<String> = storage
            .files_and_folders(parent)
            .into_iter()
            .filter(|f| matches!(f.ftype(), Filetype::Folder))
            .map(|f| f.name().to_string())
            .collect();
        names.sort();
        Ok(names)
    }

    /// Crea `name` dentro de `path_segments` (que debe existir) y devuelve
    /// la lista de subcarpetas resultante — mismo criterio que
    /// `list_folders`, para que el frontend pueda refrescar la vista sin un
    /// segundo viaje.
    pub fn create_folder_at(
        device: &mut MtpDevice,
        path_segments: &[String],
        name: &str,
    ) -> Result<Vec<String>, SyncError> {
        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().ok_or(SyncError::DeviceNotFound)?;

        let parent = resolve_folder_path(storage, path_segments)?;
        storage.create_folder(name, parent).map_err(map_error)?;

        let mut names: Vec<String> = storage
            .files_and_folders(parent)
            .into_iter()
            .filter(|f| matches!(f.ftype(), Filetype::Folder))
            .map(|f| f.name().to_string())
            .collect();
        names.sort();
        Ok(names)
    }

    pub struct RemoteFileInfo {
        pub name: String,
        pub size: u64,
        /// Ruta completa dentro del storage, relativa a la raíz (no a
        /// `path_segments` de entrada) — lo que se guarda en
        /// `sync_ledger.device_file_path` si se adopta.
        pub path: String,
    }

    /// Recorre `path_segments` recursivamente y devuelve todos los archivos
    /// (no carpetas) que encuentra — para "adoptar" música que ya estaba en
    /// el teléfono antes de usar Vitrola (nunca pasó por `sync_ledger`, así
    /// que el plan de sincronización la vería como pendiente sin esto).
    ///
    /// Un viaje de red por *carpeta*, no por archivo: `LIBMTP_Get_Files_And_Folders`
    /// devuelve todos los hijos directos de una carpeta (miles de archivos,
    /// si los hay) en una sola respuesta — lo que escala mal es la cantidad
    /// de carpetas anidadas, no la cantidad de canciones. Para una
    /// biblioteca real de miles de temas organizada en Artista/Álbum, son
    /// cientos de viajes, no miles.
    pub fn list_files_recursive(
        device: &mut MtpDevice,
        path_segments: &[String],
        mut on_progress: impl FnMut(usize, usize),
    ) -> Result<Vec<RemoteFileInfo>, SyncError> {
        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().ok_or(SyncError::DeviceNotFound)?;

        let start = resolve_folder_path(storage, path_segments)?;
        let mut out = Vec::new();
        let mut stack = vec![(start, path_segments.join("/"))];
        let mut folders_scanned = 0usize;

        while let Some((parent, prefix)) = stack.pop() {
            for entry in storage.files_and_folders(parent) {
                let full_path = if prefix.is_empty() {
                    entry.name().to_string()
                } else {
                    format!("{prefix}/{}", entry.name())
                };
                if matches!(entry.ftype(), Filetype::Folder) {
                    stack.push((Parent::Folder(entry.id()), full_path));
                } else if is_audio_filetype(&entry.ftype()) {
                    out.push(RemoteFileInfo { name: entry.name().to_string(), size: entry.size(), path: full_path });
                }
            }
            folders_scanned += 1;
            on_progress(folders_scanned, out.len());
        }

        Ok(out)
    }

    /// Sube `local` al dispositivo ya abierto, en `remote_path` (path
    /// relativo dentro del primer storage del dispositivo — un teléfono
    /// normal tiene uno solo; ver `Device.target_dir` en `sync_commands`).
    pub fn push_file(local: &Path, device: &mut MtpDevice, remote_path: &str) -> Result<(), SyncError> {
        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().ok_or(SyncError::DeviceNotFound)?;

        let (dir, file_name) = remote_path.rsplit_once('/').unwrap_or(("", remote_path));
        let parent = ensure_folder_path(storage, dir)?;

        // MTP no sobrescribe: mandar un archivo sobre una ruta que ya
        // existe falla con `PTP General Error` (2002), no con un error que
        // se entienda. Hay que borrar primero. Sin esto fallaban dos cosas
        // muy visibles: volver a registrar un dispositivo (el marcador de
        // identidad ya estaba escrito) y, sobre todo, re-sincronizar una
        // pista cuyo hash cambió — que es justamente para lo que existe el
        // motor delta (module 4, "si el hash de origen cambia se invalida
        // el estado y se sincroniza nuevamente").
        let existing = storage
            .files_and_folders(parent)
            .into_iter()
            .find(|f| !matches!(f.ftype(), Filetype::Folder) && f.name() == file_name);
        if let Some(file) = existing {
            file.delete().map_err(map_error)?;
        }

        let fs_metadata = std::fs::metadata(local).map_err(|e| SyncError::Mtp(e.to_string()))?;
        let extension = local.extension().and_then(|e| e.to_str()).unwrap_or("");
        let modified: chrono::DateTime<chrono::Utc> = fs_metadata
            .modified()
            .map_err(|e| SyncError::Mtp(e.to_string()))?
            .into();

        let file_metadata = FileMetadata {
            file_size: fs_metadata.len(),
            file_name,
            file_type: filetype_for_extension(extension),
            modification_date: modified,
        };

        // `send_file_from_path` (sin callback) tiene un genérico que
        // `libmtp-rs` 0.7.7 no logra inferir solo (bug del crate: el tipo
        // `C` del bound no aparece en ningún parámetro); se usa la variante
        // con callback con un no-op para no depender de un turbofish frágil
        // contra una versión futura del crate.
        storage
            .send_file_from_path_with_callback(local, parent, file_metadata, |_sent, _total| {
                CallbackReturn::Continue
            })
            .map_err(map_error)?;
        Ok(())
    }

    /// Descarga `remote_path` (relativo al primer storage) a `local`.
    ///
    /// Antes buscaba el archivo por nombre en la **raíz** del storage,
    /// ignorando su directorio: con eso, leer el marcador de identidad de
    /// un dispositivo registrado (`Music/vitrola-device.txt`) fallaba
    /// siempre, y por lo tanto MTP nunca llegaba a reconocer un teléfono
    /// ya dado de alta.
    pub fn pull_file(device: &mut MtpDevice, remote_path: &str, local: &Path) -> Result<(), SyncError> {
        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().ok_or(SyncError::DeviceNotFound)?;

        let (dir, file_name) = remote_path.rsplit_once('/').unwrap_or(("", remote_path));
        let segments: Vec<String> = dir.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect();
        let parent = resolve_folder_path(storage, &segments)?;

        let file = storage
            .files_and_folders(parent)
            .into_iter()
            .find(|f| f.name() == file_name)
            .ok_or(SyncError::RemotePathNotFound)?;

        storage.get_file_to_path(&file, local).map_err(map_error)?;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use linux_impl::{
    create_folder_at, list_devices, list_files_recursive, list_folders, open_device_at, open_first_device,
    pull_file as pull_file_from_device, push_file as push_file_to_device, serial_number, MtpDeviceSummary,
    RemoteFileInfo,
};

/// Atajo de un solo archivo sin reutilizar una conexión ya abierta — pensado
/// para pruebas/uso puntual. `sync_device` (module 2) abre el dispositivo
/// una sola vez y usa `push_file_to_device` directamente para no reabrirlo
/// por cada pista del lote.
#[cfg(target_os = "linux")]
pub fn push_file(local: &Path, remote_path: &str) -> Result<(), SyncError> {
    let mut device = linux_impl::open_first_device()?;
    linux_impl::push_file(local, &mut device, remote_path)
}

#[cfg(target_os = "linux")]
pub fn pull_file(remote_path: &str, local: &Path) -> Result<(), SyncError> {
    let mut device = linux_impl::open_first_device()?;
    linux_impl::pull_file(&mut device, remote_path, local)
}

#[cfg(not(target_os = "linux"))]
pub fn push_file(_local: &Path, _remote_path: &str) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::mtp::push_file"))
}

#[cfg(not(target_os = "linux"))]
pub fn pull_file(_remote_path: &str, _local: &Path) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::mtp::pull_file"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_os = "linux"))]
    use crate::error::ErrorCode;

    // En Linux `push_file`/`pull_file` ya son reales — su resultado sin
    // `#[ignore]` depende de si hay o no un teléfono conectado a la máquina
    // que corre el test (`SyncError::DeviceNotFound` sin nada enchufado,
    // otra cosa si hay un dispositivo real pero `local` no existe, etc.),
    // así que no hay una aserción determinista posible sin hardware fijo.
    // Los tests reales contra un dispositivo de verdad viven en `#[ignore]`
    // más abajo.

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn push_and_pull_are_not_implemented_yet_outside_linux() {
        assert_eq!(
            push_file(Path::new("/tmp/a.flac"), "/Music/a.flac")
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
        assert_eq!(
            pull_file("/Music/a.flac", Path::new("/tmp/a.flac"))
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
    }

    /// Requiere un teléfono Android conectado por USB con MTP habilitado
    /// (no solo "cargar") — no corre en CI. Verificado a mano contra un
    /// MediaTek Cyrus Technology CS 24 real. Los tests `#[ignore]` de este
    /// módulo abren el dispositivo en exclusiva vía `libusb`: si se corren
    /// los dos a la vez (`cargo test -- --ignored`, que por defecto
    /// paraleliza), compiten por el mismo dispositivo y uno falla con
    /// "device is busy" — correrlos de a uno
    /// (`cargo test --lib <nombre> -- --ignored --test-threads=1`).
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn detects_and_opens_a_real_device_and_reads_its_serial() {
        let device = open_first_device().expect("ningún dispositivo MTP detectado");
        let serial = serial_number(&device).expect("no se pudo leer el número de serie");
        assert!(!serial.trim().is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn pushes_a_small_test_file_and_it_shows_up_on_the_device() {
        use libmtp_rs::storage::Parent;
        use std::io::Write;

        let mut tmp = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        tmp.write_all(b"vitrola mtp test").unwrap();

        let mut device = open_first_device().expect("ningún dispositivo MTP detectado");
        push_file_to_device(tmp.path(), &mut device, "VitrolaTest/probe.txt")
            .expect("push_file_to_device falló");

        let storage_pool = device.storage_pool();
        let (_, storage) = storage_pool.iter().next().expect("sin storage");
        let root = storage.files_and_folders(Parent::Root);
        assert!(root.iter().any(|f| f.name() == "VitrolaTest"));
    }

    /// Regresión: MTP no sobrescribe, así que subir a una ruta que ya
    /// existe fallaba con `PTP General Error`. Rompía re-registrar un
    /// dispositivo y re-sincronizar una pista editada.
    ///
    /// Mismas condiciones que los otros tests `#[ignore]` de este módulo:
    /// teléfono real en modo MTP, y de a uno.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn pushing_twice_to_the_same_path_overwrites_instead_of_failing() {
        use std::io::Write;

        let mut primero = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        primero.write_all(b"primera version").unwrap();
        let mut segundo = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        segundo.write_all(b"segunda version, mas larga").unwrap();

        let mut device = open_first_device().expect("ningún dispositivo MTP detectado");
        push_file_to_device(primero.path(), &mut device, "VitrolaTest/sobrescribir/x.txt")
            .expect("el primer push falló");
        push_file_to_device(segundo.path(), &mut device, "VitrolaTest/sobrescribir/x.txt")
            .expect("el segundo push al mismo destino debería sobrescribir, no fallar");

        let destino = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        pull_file_from_device(&mut device, "VitrolaTest/sobrescribir/x.txt", destino.path())
            .expect("pull_file_from_device falló");
        assert_eq!(std::fs::read(destino.path()).unwrap(), b"segunda version, mas larga");
    }

    /// Regresión de `pull_file`: buscaba el archivo por nombre en la raíz
    /// del storage ignorando su directorio, así que leer algo que vive en
    /// una subcarpeta —como el marcador de identidad,
    /// `Music/.vitrola-device`— fallaba siempre, y con eso MTP nunca
    /// llegaba a reconocer un teléfono ya registrado.
    ///
    /// Mismas condiciones que los otros tests `#[ignore]` de este módulo:
    /// teléfono real en modo MTP, y de a uno (`--test-threads=1`).
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn pulls_back_a_file_that_lives_in_a_subfolder() {
        use std::io::Write;

        const CONTENIDO: &[u8] = b"vitrola marker round trip";
        let mut tmp = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        tmp.write_all(CONTENIDO).unwrap();

        let mut device = open_first_device().expect("ningún dispositivo MTP detectado");
        push_file_to_device(tmp.path(), &mut device, "VitrolaTest/anidado/probe.txt")
            .expect("push_file_to_device falló");

        let destino = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        pull_file_from_device(&mut device, "VitrolaTest/anidado/probe.txt", destino.path())
            .expect("pull_file_from_device falló para un archivo en una subcarpeta");

        assert_eq!(std::fs::read(destino.path()).unwrap(), CONTENIDO);
    }
}
