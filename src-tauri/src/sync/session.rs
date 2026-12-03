//! Sesión persistente con el dispositivo conectado (module 2).
//!
//! ## Por qué existe este módulo
//!
//! Hasta acá cada operación abría el dispositivo, hacía lo suyo y lo
//! soltaba. En hardware real eso **no funciona**: medido contra un Ulefone
//! Armor 28 Ultra (MediaTek, modo `mtp,adb`), abrir una segunda sesión MTP
//! después de cerrar la primera falla siempre con `PTP_ERROR_IO: failed to
//! open session`. `libmtp` reacciona haciendo un reset del USB, el
//! teléfono se re-enumera y desaparece del bus — con lo cual se cae
//! también el ADB que estuviera en curso. El teléfono necesita ~3 segundos
//! entre cerrar una sesión y abrir la siguiente (con 0 s falla, con 3 s
//! anda), y la vista de Dispositivos pedía la lista MTP en cada refresco,
//! así que la segunda operación del usuario —cualquiera— rompía el bus.
//!
//! ADB por USB tiene el problema hermano: `adb_client` reclama la interfaz
//! en exclusiva, así que dos conexiones simultáneas (o una conexión
//! mientras corre un servidor `adb` del sistema) dan `Device is busy`.
//!
//! La solución para los dos es la misma: **una sola conexión, abierta una
//! vez y reutilizada**, viviendo en un hilo propio. Mismo patrón que
//! `mpd::client` (hilo + canal `mpsc` + respuesta tipada por comando vía
//! `tokio::sync::oneshot`), y por el mismo motivo que ahí: a diferencia
//! del audio local, una operación contra un dispositivo sí puede fallar.
//!
//! El hilo propio además resuelve un problema de tipos: ni `MtpDevice`
//! (puntero crudo de `libmtp`) ni `ADBUSBDevice` son `Send`, así que no
//! pueden vivir en `AppState` ni cruzar un `spawn_blocking`. Acá nunca
//! salen del hilo que los creó.

use std::path::PathBuf;

/// Qué dispositivo se quiere del otro lado. `Registered` es un dispositivo
/// ya dado de alta (se resuelve por marcador de identidad, sin importar el
/// transporte); los otros dos son un dispositivo recién detectado y
/// todavía sin registrar, que solo se puede nombrar por su posición en la
/// enumeración del transporte con el que se lo detectó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceTarget {
    Registered { id: i64, hw_id: String, target_dir: String, marker_id: Option<String> },
    Mtp { index: usize },
    Adb { vendor_id: u16, product_id: u16 },
}

impl DeviceTarget {
    pub fn registered(device: &crate::db::models::Device) -> Self {
        DeviceTarget::Registered {
            id: device.id,
            hw_id: device.hw_id.clone(),
            target_dir: device.target_dir.clone(),
            marker_id: device.marker_id.clone(),
        }
    }
}

/// Resultado de una operación, más el marcador de identidad recién escrito
/// si hubo que generarlo durante la conexión (dispositivo registrado antes
/// de que existiera el marcador). El llamador lo persiste en
/// `devices.marker_id`; el hilo de sesión no toca la base de datos.
#[derive(Debug)]
pub struct Outcome<T> {
    pub value: T,
    pub fresh_marker: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RemoteFile {
    pub name: String,
    pub size: u64,
    pub path: String,
}

/// Una pista ya resuelta y lista para subir: la transcodificación (async,
/// module 3) ocurre antes, fuera del hilo de sesión.
#[derive(Debug, Clone)]
pub struct SyncItem {
    pub track_id: i64,
    pub file_hash: String,
    pub title: String,
    pub local_path: PathBuf,
    pub device_file_path: String,
}

/// Progreso de un escaneo del dispositivo. Se emite desde el hilo de
/// sesión, que es quien recorre el árbol remoto.
#[derive(Clone, serde::Serialize)]
pub struct ScanProgress {
    pub folders_scanned: u32,
    pub files_found: u32,
}

/// Progreso de una sincronización en curso — mismo criterio que
/// `vitrola://import-progress` (module 8): copiar varias pistas por USB
/// puede tardar, y dejar la UI sin señales sería una mala experiencia.
#[derive(Clone, serde::Serialize)]
pub struct SyncProgress {
    pub synced: u32,
    pub total: u32,
    pub current_file: String,
}

#[derive(Debug)]
pub struct SyncOutcome {
    /// `(track_id, file_hash, device_file_path, ok)` por pista — una que
    /// falla no aborta el lote (normativa del proyecto: el transporte debe
    /// recuperarse siempre).
    pub results: Vec<(i64, String, String, bool)>,
    /// Transporte que terminó usándose, para dejarlo informativo en
    /// `devices.sync_mode`.
    pub transport: &'static str,
}

/// Por dónde salen los avisos de progreso. Existe para que el hilo de
/// sesión no dependa de Tauri: en la app el sumidero es el `AppHandle`
/// (emite eventos al frontend), y una prueba contra hardware real puede
/// pasar uno que no haga nada, sin tener que levantar una app entera.
pub trait ProgressSink: Send + 'static {
    fn scan(&self, progress: ScanProgress);
    fn sync(&self, progress: SyncProgress);
}

impl ProgressSink for tauri::AppHandle {
    fn scan(&self, progress: ScanProgress) {
        use tauri::Emitter;
        let _ = self.emit("vitrola://adopt-progress", progress);
    }

    fn sync(&self, progress: SyncProgress) {
        use tauri::Emitter;
        let _ = self.emit("vitrola://sync-progress", progress);
    }
}

/// Sumidero que descarta el progreso — para pruebas.
pub struct SilentProgress;

impl ProgressSink for SilentProgress {
    fn scan(&self, _progress: ScanProgress) {}
    fn sync(&self, _progress: SyncProgress) {}
}

#[cfg(target_os = "linux")]
pub use linux_impl::DeviceSession;

#[cfg(not(target_os = "linux"))]
pub use stub_impl::DeviceSession;

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use crate::error::SyncError;
    use crate::sync::{adb, marker, mtp};

    use super::{DeviceTarget, Outcome, ProgressSink, RemoteFile, ScanProgress, SyncItem, SyncOutcome, SyncProgress};

    /// Espera mínima después de cerrar una sesión MTP antes de volver a
    /// abrir el dispositivo — **por cualquiera de los dos transportes**.
    /// Medido contra el teléfono de referencia: cerrar una sesión MTP hace
    /// que el teléfono se re-enumere en el bus (cambia su número de
    /// dispositivo), así que durante un instante no existe para nadie. Con
    /// 0 s de espera la reapertura MTP falla con `PTP_ERROR_IO` y `libmtp`
    /// responde reseteando el USB; una apertura ADB en ese momento falla
    /// con "cannot find USB device" porque enumeró la dirección vieja. Con
    /// 3 s funciona; se usan 4 de margen. Solo se paga cuando hay que
    /// reabrir, que es justamente lo que esta sesión persistente evita en
    /// el uso normal.
    const DEVICE_SETTLE: Duration = Duration::from_secs(4);

    /// Reintentos de apertura. Si el dispositivo se re-enumeró, tarda unos
    /// segundos en volver al bus; reintentar después de la espera lo
    /// recupera sin que el usuario tenga que desconectar el cable.
    const OPEN_ATTEMPTS: usize = 2;

    type Reply<T> = tokio::sync::oneshot::Sender<Result<T, SyncError>>;

    /// Dispositivo abierto, sea cual sea el transporte. Se resuelve con un
    /// `match` de dos brazos en vez de un trait porque `libmtp_rs` y
    /// `adb_client` no comparten forma alguna en su API real.
    enum ActiveDevice {
        Mtp(libmtp_rs::device::MtpDevice),
        Adb(adb_client::usb::ADBUSBDevice),
    }

    impl ActiveDevice {
        const fn transport(&self) -> &'static str {
            match self {
                ActiveDevice::Mtp(_) => "mtp",
                ActiveDevice::Adb(_) => "adb",
            }
        }
    }

    enum Request {
        ListFolders { target: DeviceTarget, path: Vec<String>, reply: Reply<Outcome<Vec<String>>> },
        CreateFolder { target: DeviceTarget, path: Vec<String>, name: String, reply: Reply<Outcome<Vec<String>>> },
        ScanFiles { target: DeviceTarget, path: Vec<String>, reply: Reply<Outcome<Vec<RemoteFile>>> },
        /// Escribe el marcador de identidad y devuelve el número de serie
        /// del transporte — el paso de alta de un dispositivo nuevo.
        Adopt { target: DeviceTarget, target_dir: String, marker_id: String, reply: Reply<String> },
        SyncBatch { target: DeviceTarget, items: Vec<SyncItem>, reply: Reply<Outcome<SyncOutcome>> },
        /// Lee el marcador de identidad en cada una de `target_dirs` y
        /// devuelve el primero que encuentre — para reconocer un
        /// dispositivo recién detectado como uno ya registrado.
        ReadMarker { target: DeviceTarget, target_dirs: Vec<String>, reply: Reply<Option<String>> },
        /// Suelta la conexión abierta (si hay). Lo usa "desregistrar" para
        /// no dejar tomada la interfaz de un dispositivo que ya no
        /// interesa.
        Release { reply: Reply<()> },
    }

    /// Handle clonable hacia el hilo de sesión — mismo rol que `MpdClient`
    /// para el hilo de MPD.
    #[derive(Clone)]
    pub struct DeviceSession {
        tx: mpsc::Sender<Request>,
    }

    impl DeviceSession {
        pub fn spawn(progress: impl ProgressSink) -> Self {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || run(&rx, &progress));
            Self { tx }
        }

        /// Encola el pedido y espera la respuesta. Que el hilo esté muerto
        /// (no debería mientras la app viva) se reporta como "no se
        /// encontró el dispositivo" en vez de entrar en pánico.
        async fn call<T>(&self, build: impl FnOnce(Reply<T>) -> Request) -> Result<T, SyncError> {
            let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
            if self.tx.send(build(reply_tx)).is_err() {
                return Err(SyncError::DeviceNotFound);
            }
            reply_rx.await.unwrap_or(Err(SyncError::DeviceNotFound))
        }

        pub async fn list_folders(
            &self,
            target: DeviceTarget,
            path: Vec<String>,
        ) -> Result<Outcome<Vec<String>>, SyncError> {
            self.call(|reply| Request::ListFolders { target, path, reply }).await
        }

        pub async fn create_folder(
            &self,
            target: DeviceTarget,
            path: Vec<String>,
            name: String,
        ) -> Result<Outcome<Vec<String>>, SyncError> {
            self.call(|reply| Request::CreateFolder { target, path, name, reply }).await
        }

        pub async fn scan_files(
            &self,
            target: DeviceTarget,
            path: Vec<String>,
        ) -> Result<Outcome<Vec<RemoteFile>>, SyncError> {
            self.call(|reply| Request::ScanFiles { target, path, reply }).await
        }

        pub async fn adopt(
            &self,
            target: DeviceTarget,
            target_dir: String,
            marker_id: String,
        ) -> Result<String, SyncError> {
            self.call(|reply| Request::Adopt { target, target_dir, marker_id, reply }).await
        }

        pub async fn sync_batch(
            &self,
            target: DeviceTarget,
            items: Vec<SyncItem>,
        ) -> Result<Outcome<SyncOutcome>, SyncError> {
            self.call(|reply| Request::SyncBatch { target, items, reply }).await
        }

        /// Primer marcador de identidad encontrado en alguna de
        /// `target_dirs` del dispositivo `target`, o `None` si no tiene.
        pub async fn read_marker(
            &self,
            target: DeviceTarget,
            target_dirs: Vec<String>,
        ) -> Result<Option<String>, SyncError> {
            self.call(|reply| Request::ReadMarker { target, target_dirs, reply }).await
        }

        pub async fn release(&self) -> Result<(), SyncError> {
            self.call(|reply| Request::Release { reply }).await
        }
    }

    /// Un error que indica que el enlace con el dispositivo se rompió (a
    /// diferencia de, por ejemplo, pedir una carpeta que no existe, que es
    /// un error lógico y no justifica tirar la conexión — reabrir cuesta
    /// `DEVICE_SETTLE`).
    const fn link_is_broken(err: &SyncError) -> bool {
        matches!(err, SyncError::DeviceNotFound | SyncError::Mtp(_) | SyncError::Adb(_) | SyncError::AdbServerBusy)
    }

    struct Session<'a, P: ProgressSink> {
        progress: &'a P,
        current: Option<(DeviceTarget, ActiveDevice)>,
        /// Cuándo se perturbó por última vez el dispositivo (cierre de
        /// una sesión MTP o apertura fallida), para respetar
        /// `DEVICE_SETTLE` antes de volver a abrirlo.
        disturbed_at: Option<Instant>,
    }

    impl<P: ProgressSink> Session<'_, P> {
        /// Suelta la conexión abierta, anotando el instante si era MTP.
        fn release(&mut self) {
            if let Some((_, active)) = self.current.take() {
                self.release_active(active);
            }
        }

        fn wait_for_settle(&self) {
            if let Some(disturbed_at) = self.disturbed_at {
                let elapsed = disturbed_at.elapsed();
                if elapsed < DEVICE_SETTLE {
                    std::thread::sleep(DEVICE_SETTLE - elapsed);
                }
            }
        }

        fn open_mtp(&mut self, index: usize) -> Result<libmtp_rs::device::MtpDevice, SyncError> {
            let mut last_err = SyncError::DeviceNotFound;
            for attempt in 1..=OPEN_ATTEMPTS {
                self.wait_for_settle();
                match mtp::open_device_at(index) {
                    Ok(device) => return Ok(device),
                    Err(err) => {
                        log::warn!("sesión MTP: intento {attempt} de apertura falló: {err}");
                        // Una apertura fallida puede haber disparado el
                        // reset de `libmtp`, así que el próximo intento
                        // tiene que esperar el asentamiento.
                        self.disturbed_at = Some(Instant::now());
                        last_err = err;
                    }
                }
            }
            Err(last_err)
        }

        /// Igual que `open_mtp`, pero para ADB: un cierre de MTP previo
        /// re-enumera el dispositivo, así que la enumeración que vio el
        /// llamador puede apuntar a una dirección que ya no existe. Lo que
        /// no se reintenta es que haya un servidor `adb` del sistema
        /// ocupando la interfaz: eso no se arregla esperando, y hacerlo
        /// solo demoraría el mensaje que le dice al usuario qué hacer.
        fn open_adb(
            &mut self,
            vendor_id: u16,
            product_id: u16,
        ) -> Result<adb_client::usb::ADBUSBDevice, SyncError> {
            let mut last_err = SyncError::DeviceNotFound;
            for attempt in 1..=OPEN_ATTEMPTS {
                self.wait_for_settle();
                match adb::open_at(vendor_id, product_id) {
                    Ok(device) => return Ok(device),
                    Err(SyncError::AdbServerBusy) => return Err(SyncError::AdbServerBusy),
                    Err(err) => {
                        log::warn!("sesión ADB: intento {attempt} de apertura falló: {err}");
                        self.disturbed_at = Some(Instant::now());
                        last_err = err;
                    }
                }
            }
            Err(last_err)
        }

        /// Conecta con un dispositivo ya registrado probando ADB primero
        /// (más rápido) y después MTP: gana el primero cuyo marcador
        /// coincida. Para un dispositivo dado de alta antes de que
        /// existiera el marcador (`marker_id: None`) cae a comparar por
        /// `hw_id` y aprovecha para escribirle uno nuevo, que se devuelve
        /// para persistir.
        ///
        /// A diferencia de la versión anterior, los errores de cada
        /// candidato **no se descartan**: si ninguno resultó, se propaga el
        /// último error real en vez de un "no se encontró el dispositivo"
        /// genérico que no le dice nada al usuario (el caso típico es un
        /// servidor `adb` del sistema ocupando la interfaz).
        fn connect_registered(
            &mut self,
            hw_id: &str,
            target_dir: &str,
            marker_id: Option<&str>,
        ) -> Result<(ActiveDevice, Option<String>), SyncError> {
            let mut last_err: Option<SyncError> = None;

            match adb::list_devices() {
                Ok(candidates) => {
                    for candidate in candidates {
                        match self.open_adb(candidate.vendor_id, candidate.product_id) {
                            Ok(device) => {
                                let mut active = ActiveDevice::Adb(device);
                                match self.match_device(&mut active, hw_id, target_dir, marker_id) {
                                    Ok(Some(fresh)) => return Ok((active, fresh)),
                                    Ok(None) => {}
                                    Err(err) => last_err = Some(err),
                                }
                            }
                            Err(err) => last_err = Some(err),
                        }
                    }
                }
                Err(err) => last_err = Some(err),
            }

            match mtp::list_devices() {
                Ok(candidates) => {
                    for candidate in candidates {
                        match self.open_mtp(candidate.index) {
                            Ok(device) => {
                                let mut active = ActiveDevice::Mtp(device);
                                match self.match_device(&mut active, hw_id, target_dir, marker_id) {
                                    Ok(Some(fresh)) => return Ok((active, fresh)),
                                    Ok(None) => self.release_active(active),
                                    Err(err) => {
                                        self.release_active(active);
                                        last_err = Some(err);
                                    }
                                }
                            }
                            Err(err) => last_err = Some(err),
                        }
                    }
                }
                Err(err) => last_err = Some(err),
            }

            Err(last_err.unwrap_or(SyncError::DeviceNotFound))
        }

        /// Cierra un `ActiveDevice`, anotando el instante si era MTP: ese
        /// cierre re-enumera el dispositivo, así que el próximo intento de
        /// abrirlo —por el transporte que sea— tiene que esperar a que
        /// vuelva al bus.
        fn release_active(&mut self, active: ActiveDevice) {
            if matches!(active, ActiveDevice::Mtp(_)) {
                self.disturbed_at = Some(Instant::now());
            }
            drop(active);
        }

        /// `Ok(Some(fresh_marker))` si este candidato es el dispositivo
        /// buscado (con `Some(id)` adentro solo si hubo que escribirle un
        /// marcador nuevo), `Ok(None)` si no lo es.
        fn match_device(
            &mut self,
            active: &mut ActiveDevice,
            hw_id: &str,
            target_dir: &str,
            marker_id: Option<&str>,
        ) -> Result<Option<Option<String>>, SyncError> {
            if let Some(expected) = marker_id {
                let found = read_marker(active, target_dir);
                return Ok((found.as_deref() == Some(expected)).then_some(None));
            }

            let serial = match active {
                ActiveDevice::Mtp(device) => mtp::serial_number(device).ok(),
                ActiveDevice::Adb(device) => adb::serial_number(device).ok(),
            };
            if serial.as_deref() != Some(hw_id) {
                return Ok(None);
            }
            let fresh = marker::generate_marker_id();
            write_marker(active, target_dir, &fresh)?;
            Ok(Some(Some(fresh)))
        }

        /// Garantiza que hay una conexión abierta contra `target`,
        /// reutilizando la que ya esté viva si es la misma. Devuelve el
        /// marcador recién escrito si la conexión fue nueva y hubo que
        /// generarlo.
        fn ensure(&mut self, target: &DeviceTarget) -> Result<Option<String>, SyncError> {
            if self.current.as_ref().is_some_and(|(current, _)| current == target) {
                return Ok(None);
            }

            // Un dispositivo recién dado de alta cambia de nombre —pasa de
            // `Mtp`/`Adb` (recién detectado) a `Registered`— sin cambiar de
            // teléfono: es exactamente el mismo del otro lado del cable.
            // Soltar la conexión para volver a abrirla sería pagar la
            // re-enumeración y los segundos de `DEVICE_SETTLE` al toque de
            // registrar, así que primero se comprueba si la conexión que ya
            // está abierta es la que se busca.
            let registered = matches!(target, DeviceTarget::Registered { .. });
            if let (true, DeviceTarget::Registered { hw_id, target_dir, marker_id, .. }, Some((_, mut active))) =
                (registered, target, self.current.take())
            {
                match self.match_device(&mut active, hw_id, target_dir, marker_id.as_deref()) {
                    Ok(Some(fresh_marker)) => {
                        self.current = Some((target.clone(), active));
                        return Ok(fresh_marker);
                    }
                    _ => self.release_active(active),
                }
            }

            self.release();

            let (active, fresh_marker) = match target {
                DeviceTarget::Registered { hw_id, target_dir, marker_id, .. } => {
                    self.connect_registered(hw_id, target_dir, marker_id.as_deref())?
                }
                DeviceTarget::Mtp { index } => (ActiveDevice::Mtp(self.open_mtp(*index)?), None),
                DeviceTarget::Adb { vendor_id, product_id } => {
                    (ActiveDevice::Adb(self.open_adb(*vendor_id, *product_id)?), None)
                }
            };

            log::info!("sesión de dispositivo abierta vía {}", active.transport());
            self.current = Some((target.clone(), active));
            Ok(fresh_marker)
        }

        /// Conecta si hace falta, corre `f` sobre el dispositivo abierto y
        /// suelta la conexión si el enlace se rompió (para que el próximo
        /// pedido reconecte en vez de insistir sobre un handle muerto).
        fn with<T>(
            &mut self,
            target: &DeviceTarget,
            f: impl FnOnce(&mut Self, &mut ActiveDevice) -> Result<T, SyncError>,
        ) -> Result<Outcome<T>, SyncError> {
            let fresh_marker = self.ensure(target)?;
            let Some((_, mut active)) = self.current.take() else {
                return Err(SyncError::DeviceNotFound);
            };

            let result = f(self, &mut active);

            match result {
                Ok(value) => {
                    self.current = Some((target.clone(), active));
                    Ok(Outcome { value, fresh_marker })
                }
                Err(err) => {
                    if link_is_broken(&err) {
                        log::warn!("sesión de dispositivo: se suelta la conexión tras un error de enlace: {err}");
                        self.release_active(active);
                    } else {
                        self.current = Some((target.clone(), active));
                    }
                    Err(err)
                }
            }
        }
    }

    fn temp_marker_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("vitrola-marker-{}-{:?}.txt", std::process::id(), Instant::now()))
    }

    /// Lee el marcador del dispositivo abierto vía un archivo temporal (ni
    /// MTP ni ADB exponen pull-a-buffer). `None` si no se pudo leer — un
    /// dispositivo sin marcador todavía no es un error, solo no es el que
    /// se busca.
    fn read_marker(active: &mut ActiveDevice, target_dir: &str) -> Option<String> {
        let remote = marker::marker_path(target_dir);
        let tmp = temp_marker_path();
        let pulled = match active {
            ActiveDevice::Mtp(device) => mtp::pull_file_from_device(device, &remote, &tmp).is_ok(),
            ActiveDevice::Adb(device) => adb::pull_file_from_device(device, &remote, &tmp).is_ok(),
        };
        let content = pulled.then(|| std::fs::read_to_string(&tmp).ok()).flatten();
        let _ = std::fs::remove_file(&tmp);
        content.map(|s| s.trim().to_string())
    }

    fn write_marker(active: &mut ActiveDevice, target_dir: &str, marker_id: &str) -> Result<(), SyncError> {
        let remote = marker::marker_path(target_dir);
        let tmp = temp_marker_path();
        std::fs::write(&tmp, marker_id).map_err(|e| SyncError::Mtp(e.to_string()))?;
        let result = match active {
            ActiveDevice::Mtp(device) => mtp::push_file_to_device(&tmp, device, &remote),
            ActiveDevice::Adb(device) => adb::push_file_to_device(&tmp, device, &remote),
        };
        let _ = std::fs::remove_file(&tmp);
        result
    }

    fn list_folders(active: &mut ActiveDevice, path: &[String]) -> Result<Vec<String>, SyncError> {
        match active {
            ActiveDevice::Mtp(device) => mtp::list_folders(device, path),
            ActiveDevice::Adb(device) => adb::list_folders(device, path),
        }
    }

    fn run<P: ProgressSink>(rx: &mpsc::Receiver<Request>, progress: &P) {
        let mut session = Session { progress, current: None, disturbed_at: None };

        while let Ok(request) = rx.recv() {
            match request {
                Request::ListFolders { target, path, reply } => {
                    let result = session.with(&target, |_, active| list_folders(active, &path));
                    let _ = reply.send(result);
                }

                Request::CreateFolder { target, path, name, reply } => {
                    let result = session.with(&target, |_, active| match active {
                        ActiveDevice::Mtp(device) => mtp::create_folder_at(device, &path, &name),
                        ActiveDevice::Adb(device) => adb::create_folder_at(device, &path, &name),
                    });
                    let _ = reply.send(result);
                }

                Request::ScanFiles { target, path, reply } => {
                    let result = session.with(&target, |session, active| {
                        let progress = session.progress;
                        let on_progress = |folders_scanned: usize, files_found: usize| {
                            progress.scan(ScanProgress {
                                folders_scanned: folders_scanned as u32,
                                files_found: files_found as u32,
                            });
                        };
                        let files = match active {
                            ActiveDevice::Mtp(device) => mtp::list_files_recursive(device, &path, on_progress)?
                                .into_iter()
                                .map(|f| RemoteFile { name: f.name, size: f.size, path: f.path })
                                .collect(),
                            ActiveDevice::Adb(device) => adb::list_files_recursive(device, &path, on_progress)?
                                .into_iter()
                                .map(|f| RemoteFile { name: f.name, size: f.size, path: f.path })
                                .collect(),
                        };
                        Ok(files)
                    });
                    let _ = reply.send(result);
                }

                Request::Adopt { target, target_dir, marker_id, reply } => {
                    let result = session
                        .with(&target, |_, active| {
                            let serial = match active {
                                ActiveDevice::Mtp(device) => mtp::serial_number(device)?,
                                ActiveDevice::Adb(device) => adb::serial_number(device)?,
                            };
                            write_marker(active, &target_dir, &marker_id)?;
                            Ok(serial)
                        })
                        .map(|outcome| outcome.value);
                    let _ = reply.send(result);
                }

                Request::SyncBatch { target, items, reply } => {
                    let result = session.with(&target, |session, active| {
                        let progress = session.progress;
                        let total = items.len() as u32;
                        let mut results = Vec::with_capacity(items.len());

                        for (i, item) in items.iter().enumerate() {
                            progress.sync(SyncProgress {
                                synced: i as u32,
                                total,
                                current_file: item.title.clone(),
                            });

                            let push = match active {
                                ActiveDevice::Mtp(device) => {
                                    mtp::push_file_to_device(&item.local_path, device, &item.device_file_path)
                                }
                                ActiveDevice::Adb(device) => {
                                    adb::push_file_to_device(&item.local_path, device, &item.device_file_path)
                                }
                            };
                            let ok = match push {
                                Ok(()) => true,
                                Err(err) => {
                                    log::warn!(
                                        "sync: falló '{}' ({}): {err}",
                                        item.title,
                                        item.device_file_path
                                    );
                                    false
                                }
                            };
                            results.push((
                                item.track_id,
                                item.file_hash.clone(),
                                item.device_file_path.clone(),
                                ok,
                            ));
                        }

                        progress.sync(SyncProgress { synced: total, total, current_file: String::new() });
                        Ok(SyncOutcome { results, transport: active.transport() })
                    });
                    let _ = reply.send(result);
                }

                Request::ReadMarker { target, target_dirs, reply } => {
                    let result = session
                        .with(&target, |_, active| {
                            Ok(target_dirs.iter().find_map(|dir| read_marker(active, dir)))
                        })
                        .map(|outcome| outcome.value);
                    let _ = reply.send(result);
                }

                Request::Release { reply } => {
                    session.release();
                    let _ = reply.send(Ok(()));
                }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod stub_impl {
    use super::{DeviceTarget, Outcome, RemoteFile, ScanProgress, SyncItem, SyncOutcome, SyncProgress};
    use crate::error::SyncError;

    /// Windows/macOS todavía no tienen transporte real (ver nota de
    /// portabilidad de `CLAUDE.md`: MTP iría por WPD, no por `libmtp`).
    #[derive(Clone)]
    pub struct DeviceSession;

    impl DeviceSession {
        pub fn spawn(_progress: impl super::ProgressSink) -> Self {
            Self
        }

        pub async fn list_folders(
            &self,
            _target: DeviceTarget,
            _path: Vec<String>,
        ) -> Result<Outcome<Vec<String>>, SyncError> {
            Err(SyncError::NotImplemented("sync::session::list_folders"))
        }

        pub async fn create_folder(
            &self,
            _target: DeviceTarget,
            _path: Vec<String>,
            _name: String,
        ) -> Result<Outcome<Vec<String>>, SyncError> {
            Err(SyncError::NotImplemented("sync::session::create_folder"))
        }

        pub async fn scan_files(
            &self,
            _target: DeviceTarget,
            _path: Vec<String>,
        ) -> Result<Outcome<Vec<RemoteFile>>, SyncError> {
            Err(SyncError::NotImplemented("sync::session::scan_files"))
        }

        pub async fn adopt(
            &self,
            _target: DeviceTarget,
            _target_dir: String,
            _marker_id: String,
        ) -> Result<String, SyncError> {
            Err(SyncError::NotImplemented("sync::session::adopt"))
        }

        pub async fn sync_batch(
            &self,
            _target: DeviceTarget,
            _items: Vec<SyncItem>,
        ) -> Result<Outcome<SyncOutcome>, SyncError> {
            Err(SyncError::NotImplemented("sync::session::sync_batch"))
        }

        pub async fn read_marker(
            &self,
            _target: DeviceTarget,
            _target_dirs: Vec<String>,
        ) -> Result<Option<String>, SyncError> {
            Err(SyncError::NotImplemented("sync::session::read_marker"))
        }

        pub async fn release(&self) -> Result<(), SyncError> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_target_is_built_from_the_device_row() {
        let device = crate::db::models::Device {
            id: 7,
            hw_id: "SERIAL123".into(),
            alias: "Teléfono".into(),
            sync_mode: "adb".into(),
            target_dir: "Music".into(),
            transcode_enabled: false,
            target_format: None,
            target_bitrate: None,
            marker_id: Some("abc".into()),
            adb_vendor_id: None,
            adb_product_id: None,
        };
        assert_eq!(
            DeviceTarget::registered(&device),
            DeviceTarget::Registered {
                id: 7,
                hw_id: "SERIAL123".into(),
                target_dir: "Music".into(),
                marker_id: Some("abc".into()),
            }
        );
    }

    /// Regresión de hardware del bug que dejó la sincronización
    /// inservible: enumerar dispositivos MTP abría una sesión por
    /// dispositivo, y en un teléfono real la segunda sesión falla con
    /// `PTP_ERROR_IO` y `libmtp` responde reseteando el USB, tumbando el
    /// bus entero. Acá se repite justo esa secuencia —enumerar varias
    /// veces y después operar varias veces— que antes no sobrevivía ni al
    /// segundo paso.
    ///
    /// Requiere un teléfono conectado por USB en modo de transferencia de
    /// archivos (MTP). No corre en CI.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn a_real_mtp_device_survives_repeated_listing_and_many_operations() {
        for round in 1..=3 {
            let devices = crate::sync::mtp::list_devices()
                .unwrap_or_else(|e| panic!("enumeración MTP {round} falló: {e}"));
            assert!(!devices.is_empty(), "ningún dispositivo MTP detectado en la enumeración {round}");
        }

        let runtime = tokio::runtime::Runtime::new().expect("no se pudo crear el runtime");
        let session = DeviceSession::spawn(SilentProgress);
        runtime.block_on(async {
            for round in 1..=5 {
                let outcome = session
                    .list_folders(DeviceTarget::Mtp { index: 0 }, Vec::new())
                    .await
                    .unwrap_or_else(|e| panic!("operación MTP {round} falló: {e}"));
                assert!(!outcome.value.is_empty(), "la raíz del dispositivo no debería estar vacía");
            }
        });
    }

    /// Análogo para ADB: varias operaciones sobre una misma sesión. Antes
    /// cada comando abría su propia conexión, y `adb_client` reclama la
    /// interfaz USB en exclusiva, así que dos conexiones que se solaparan
    /// daban "Device is busy".
    ///
    /// Requiere un teléfono con depuración USB autorizada y **sin** un
    /// servidor `adb` del sistema corriendo. No corre en CI.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn a_real_adb_device_survives_many_operations_on_one_session() {
        let devices = crate::sync::adb::list_devices().expect("enumeración ADB falló");
        let first = devices.first().expect("ningún dispositivo ADB detectado");
        let target = DeviceTarget::Adb { vendor_id: first.vendor_id, product_id: first.product_id };

        let runtime = tokio::runtime::Runtime::new().expect("no se pudo crear el runtime");
        let session = DeviceSession::spawn(SilentProgress);
        runtime.block_on(async {
            for round in 1..=5 {
                let outcome = session
                    .list_folders(target.clone(), Vec::new())
                    .await
                    .unwrap_or_else(|e| panic!("operación ADB {round} falló: {e}"));
                assert!(!outcome.value.is_empty(), "la raíz del almacenamiento no debería estar vacía");
            }
        });
    }

    /// Camino completo tal como lo recorre el usuario: dar de alta el
    /// teléfono (que escribe el marcador de identidad), volver a
    /// encontrarlo como dispositivo **ya registrado** —lo que obliga a
    /// soltar la conexión y rearmarla por arbitraje, leyendo el marcador—
    /// y sincronizarle un archivo.
    ///
    /// Requiere un teléfono con depuración USB autorizada y sin un
    /// servidor `adb` del sistema corriendo, y hay que correrlo solo
    /// (`--test-threads=1`): los tests de hardware se disputan el mismo
    /// dispositivo físico.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn registers_a_real_device_and_then_syncs_a_file_to_it_by_marker() {
        use std::io::Write;

        const CARPETA: &str = "VitrolaTest/e2e";
        const CONTENIDO: &[u8] = b"vitrola sync end to end";

        let devices = crate::sync::adb::list_devices().expect("enumeración ADB falló");
        let first = devices.first().expect("ningún dispositivo ADB detectado");
        let recien_detectado = DeviceTarget::Adb { vendor_id: first.vendor_id, product_id: first.product_id };

        let marker_id = crate::sync::marker::generate_marker_id();
        let runtime = tokio::runtime::Runtime::new().expect("no se pudo crear el runtime");
        let session = DeviceSession::spawn(SilentProgress);

        runtime.block_on(async {
            let hw_id = session
                .adopt(recien_detectado, CARPETA.to_string(), marker_id.clone())
                .await
                .expect("el alta del dispositivo falló");
            assert!(!hw_id.trim().is_empty(), "el alta debería devolver el serial del transporte");

            // Mismo teléfono, pero ahora nombrado como dispositivo ya
            // registrado: la sesión tiene que reconocerlo por el marcador
            // que acaba de escribir, sin que se le diga el transporte.
            let registrado = DeviceTarget::Registered {
                id: 1,
                hw_id,
                target_dir: CARPETA.to_string(),
                marker_id: Some(marker_id),
            };

            let mut tmp = tempfile::NamedTempFile::with_suffix(".flac").unwrap();
            tmp.write_all(CONTENIDO).unwrap();

            let outcome = session
                .sync_batch(
                    registrado.clone(),
                    vec![SyncItem {
                        track_id: 1,
                        file_hash: "hash-de-prueba".into(),
                        title: "Prueba".into(),
                        local_path: tmp.path().to_path_buf(),
                        device_file_path: format!("{CARPETA}/prueba.flac"),
                    }],
                )
                .await
                .expect("la sincronización falló");

            let (_, _, _, ok) = outcome.value.results[0];
            assert!(ok, "el archivo debería haberse subido");

            let listado = session
                .list_folders(registrado, vec!["VitrolaTest".to_string()])
                .await
                .expect("no se pudo listar la carpeta de prueba");
            assert!(listado.value.iter().any(|n| n == "e2e"), "la carpeta destino debería existir en el teléfono");
        });
    }

    /// Regresión del alta por MTP: escribir el marcador de identidad
    /// fallaba con `PTP General Error` (2002) porque su nombre empezaba
    /// con punto, y Android no deja crear archivos ocultos por MTP (ver la
    /// nota de `sync::marker::MARKER_FILE_NAME`). Se veía como "detecta la
    /// carpeta pero al registrar da error de comunicación".
    ///
    /// Requiere un teléfono en modo de transferencia de archivos (MTP), y
    /// hay que correrlo solo (`--test-threads=1`).
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn registers_a_real_device_over_mtp_by_writing_the_marker() {
        const CARPETA: &str = "VitrolaTest/mtp";

        let devices = crate::sync::mtp::list_devices().expect("enumeración MTP falló");
        assert!(!devices.is_empty(), "ningún dispositivo MTP detectado");

        let marker_id = crate::sync::marker::generate_marker_id();
        let runtime = tokio::runtime::Runtime::new().expect("no se pudo crear el runtime");
        let session = DeviceSession::spawn(SilentProgress);

        runtime.block_on(async {
            let hw_id = session
                .adopt(DeviceTarget::Mtp { index: 0 }, CARPETA.to_string(), marker_id.clone())
                .await
                .expect("el alta por MTP falló");
            assert!(!hw_id.trim().is_empty(), "el alta debería devolver el serial MTP");

            // El marcador recién escrito tiene que alcanzar para reconocer
            // el mismo teléfono como dispositivo ya registrado.
            let registrado = DeviceTarget::Registered {
                id: 1,
                hw_id,
                target_dir: CARPETA.to_string(),
                marker_id: Some(marker_id),
            };
            let listado = session
                .list_folders(registrado, Vec::new())
                .await
                .expect("no se reconoció el dispositivo por su marcador");
            assert!(!listado.value.is_empty());
        });
    }

    /// La sesión reutiliza la conexión solo si el destino es exactamente el
    /// mismo: dos dispositivos distintos no pueden compartirla.
    #[test]
    fn targets_of_different_devices_are_not_equal() {
        assert_ne!(DeviceTarget::Mtp { index: 0 }, DeviceTarget::Mtp { index: 1 });
        assert_ne!(
            DeviceTarget::Adb { vendor_id: 0x0e8d, product_id: 0x201d },
            DeviceTarget::Adb { vendor_id: 0x0e8d, product_id: 0x201c }
        );
        assert_ne!(DeviceTarget::Mtp { index: 0 }, DeviceTarget::Adb { vendor_id: 0, product_id: 0 });
    }
}
