//! Conexión persistente con un servidor MPD externo. Vive en su propio
//! hilo, igual que `audio::player` — la diferencia es que en vez de
//! `cpal` hay un `TcpStream` de por medio, y cada comando de control es
//! un viaje de red que sí puede fallar, así que cada uno lleva su propio
//! canal de respuesta (`oneshot`) en vez de dispararse a ciegas como hace
//! `AudioPlayer`.
//!
//! El bucle de espera usa el comando `idle` de MPD (bloquea del lado del
//! servidor hasta que algo cambia) en vez de sondear — así el frontend se
//! entera de cambios hechos desde *otro* cliente (p. ej. `mpc` en una
//! terminal) casi al instante, sin pedir nada activamente.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use super::protocol::{self, MpdAlbumSummary, MpdArtistSummary, MpdSong, MpdStatus};
use crate::error::MpdError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const RECONNECT_BACKOFF: Duration = Duration::from_secs(3);
const IDLE_READ_TIMEOUT: Duration = Duration::from_millis(250);
pub(crate) const COMMAND_READ_TIMEOUT: Duration = Duration::from_secs(5);

const EVENT_CONNECTION_STATE: &str = "vitrola://mpd-connection-state";
const EVENT_STATUS: &str = "vitrola://mpd-status";
const EVENT_QUEUE: &str = "vitrola://mpd-queue";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MpdConnectionState {
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Debug, Clone)]
pub struct MpdConnectionConfig {
    pub host: String,
    pub port: u16,
    pub password: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MpdStatusEvent {
    pub status: MpdStatus,
    pub current_song: Option<MpdSong>,
}

type Reply<T> = tokio::sync::oneshot::Sender<Result<T, MpdError>>;

/// Nunca cruza IPC — es el mensaje interno entre `MpdClient` (llamado
/// desde los comandos Tauri) y el hilo de conexión.
enum MpdCommand {
    /// No lleva respuesta: solo despierta al hilo (esté esperando config,
    /// en backoff de reconexión, o bloqueado en `idle`) para que relea
    /// `connection_config` de inmediato en vez de esperar el próximo
    /// timeout.
    ConfigChanged,
    GetStatus(Reply<MpdStatus>),
    GetCurrentSong(Reply<Option<MpdSong>>),
    GetQueue(Reply<Vec<MpdSong>>),
    Play(Reply<()>),
    PlayId(u32, Reply<()>),
    Pause(Reply<()>),
    Resume(Reply<()>),
    Stop(Reply<()>),
    Next(Reply<()>),
    Previous(Reply<()>),
    SeekCur(f64, Reply<()>),
    SetVolume(u8, Reply<()>),
    SetRandom(bool, Reply<()>),
    SetRepeat(bool, Reply<()>),
    Search(String, Reply<Vec<MpdSong>>),
    AddToQueue(String, Reply<u32>),
    RemoveFromQueue(u32, Reply<()>),
    ClearQueue(Reply<()>),
    AddAll(Reply<()>),
    Shuffle(Reply<()>),
    ListAlbums(Reply<Vec<MpdAlbumSummary>>),
    ListArtists(Reply<Vec<MpdArtistSummary>>),
    SongsByAlbum(String, Reply<Vec<MpdSong>>),
    SongsByArtist(String, Reply<Vec<MpdSong>>),
}

/// Handle clonable hacia el hilo de conexión — mismo rol que `AudioPlayer`
/// para el hilo de audio.
#[derive(Clone)]
pub struct MpdClient {
    tx: mpsc::Sender<MpdCommand>,
    connection_state: Arc<Mutex<MpdConnectionState>>,
    connection_config: Arc<Mutex<Option<MpdConnectionConfig>>>,
}

impl MpdClient {
    pub fn spawn(app_handle: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        let connection_state = Arc::new(Mutex::new(MpdConnectionState::Disconnected));
        let connection_config = Arc::new(Mutex::new(None));
        let state_for_thread = Arc::clone(&connection_state);
        let config_for_thread = Arc::clone(&connection_config);

        std::thread::spawn(move || run(rx, state_for_thread, config_for_thread, app_handle));

        Self {
            tx,
            connection_state,
            connection_config,
        }
    }

    /// Reemplaza la configuración de conexión y despierta al hilo para que
    /// la aplique de inmediato (conectando, reconectando con el host/
    /// puerto/contraseña nuevos, o saliendo del backoff en curso).
    pub fn set_connection(&self, host: String, port: u16, password: Option<String>) {
        *self.connection_config.lock().unwrap_or_else(|p| p.into_inner()) =
            Some(MpdConnectionConfig { host, port, password });
        let _ = self.tx.send(MpdCommand::ConfigChanged);
    }

    /// "Olvida" la conexión configurada: el hilo cierra lo que tenga
    /// abierto y vuelve a esperar sin intentar reconectar.
    pub fn clear_connection(&self) {
        *self.connection_config.lock().unwrap_or_else(|p| p.into_inner()) = None;
        let _ = self.tx.send(MpdCommand::ConfigChanged);
    }

    pub fn connection_state(&self) -> MpdConnectionState {
        *self.connection_state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn connection_config(&self) -> Option<MpdConnectionConfig> {
        self.connection_config.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// Arma un `oneshot`, encola el comando y espera la respuesta. Un
    /// `send` fallido (el hilo murió, lo cual no debería pasar mientras la
    /// app viva) o un `oneshot` dropeado sin respuesta se reportan igual
    /// como `NotConnected` en vez de entrar en pánico.
    async fn call<T>(&self, build: impl FnOnce(Reply<T>) -> MpdCommand) -> Result<T, MpdError> {
        let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
        if self.tx.send(build(reply_tx)).is_err() {
            return Err(MpdError::NotConnected);
        }
        reply_rx.await.unwrap_or(Err(MpdError::NotConnected))
    }

    pub async fn status(&self) -> Result<MpdStatus, MpdError> {
        self.call(MpdCommand::GetStatus).await
    }

    pub async fn current_song(&self) -> Result<Option<MpdSong>, MpdError> {
        self.call(MpdCommand::GetCurrentSong).await
    }

    pub async fn queue(&self) -> Result<Vec<MpdSong>, MpdError> {
        self.call(MpdCommand::GetQueue).await
    }

    pub async fn play(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Play).await
    }

    pub async fn play_id(&self, song_id: u32) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::PlayId(song_id, reply)).await
    }

    pub async fn pause(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Pause).await
    }

    pub async fn resume(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Resume).await
    }

    pub async fn stop(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Stop).await
    }

    pub async fn next(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Next).await
    }

    pub async fn previous(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Previous).await
    }

    pub async fn seek(&self, seconds: f64) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::SeekCur(seconds, reply)).await
    }

    pub async fn set_volume(&self, volume: u8) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::SetVolume(volume, reply)).await
    }

    pub async fn set_random(&self, enabled: bool) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::SetRandom(enabled, reply)).await
    }

    pub async fn set_repeat(&self, enabled: bool) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::SetRepeat(enabled, reply)).await
    }

    pub async fn search(&self, query: String) -> Result<Vec<MpdSong>, MpdError> {
        self.call(|reply| MpdCommand::Search(query, reply)).await
    }

    /// Devuelve el id de cola (`songid`) recién asignado por MPD.
    pub async fn add_to_queue(&self, uri: String) -> Result<u32, MpdError> {
        self.call(|reply| MpdCommand::AddToQueue(uri, reply)).await
    }

    pub async fn remove_from_queue(&self, song_id: u32) -> Result<(), MpdError> {
        self.call(|reply| MpdCommand::RemoveFromQueue(song_id, reply)).await
    }

    pub async fn clear_queue(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::ClearQueue).await
    }

    /// Agrega toda la biblioteca de MPD a la cola en un solo comando
    /// (`add ""` — URI vacía es la raíz, recursivo), equivalente a `mpc
    /// listall | mpc add` pero sin ida y vuelta por canción.
    pub async fn add_all(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::AddAll).await
    }

    pub async fn shuffle(&self) -> Result<(), MpdError> {
        self.call(MpdCommand::Shuffle).await
    }

    pub async fn list_albums(&self) -> Result<Vec<MpdAlbumSummary>, MpdError> {
        self.call(MpdCommand::ListAlbums).await
    }

    pub async fn list_artists(&self) -> Result<Vec<MpdArtistSummary>, MpdError> {
        self.call(MpdCommand::ListArtists).await
    }

    pub async fn songs_by_album(&self, album: String) -> Result<Vec<MpdSong>, MpdError> {
        self.call(|reply| MpdCommand::SongsByAlbum(album, reply)).await
    }

    pub async fn songs_by_artist(&self, artist: String) -> Result<Vec<MpdSong>, MpdError> {
        self.call(|reply| MpdCommand::SongsByArtist(artist, reply)).await
    }
}

fn set_state(connection_state: &Mutex<MpdConnectionState>, app_handle: &AppHandle, value: MpdConnectionState) {
    *connection_state.lock().unwrap_or_else(|p| p.into_inner()) = value;
    let _ = app_handle.emit(EVENT_CONNECTION_STATE, value);
}

/// Responde `NotConnected` a un comando de control que llegó mientras no
/// hay conexión (sin configurar, conectando, o en backoff de reconexión).
fn reply_not_connected(cmd: MpdCommand) {
    match cmd {
        MpdCommand::ConfigChanged => {}
        MpdCommand::GetStatus(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::GetCurrentSong(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::GetQueue(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Play(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::PlayId(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Pause(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Resume(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Stop(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Next(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Previous(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SeekCur(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SetVolume(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SetRandom(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SetRepeat(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Search(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::AddToQueue(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::RemoveFromQueue(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::ClearQueue(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::AddAll(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::Shuffle(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::ListAlbums(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::ListArtists(reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SongsByAlbum(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
        MpdCommand::SongsByArtist(_, reply) => {
            let _ = reply.send(Err(MpdError::NotConnected));
        }
    }
}

/// Espera hasta `total_wait` respondiendo `NotConnected` a cualquier
/// comando de control que llegue mientras tanto, cortando antes si llega
/// un `ConfigChanged` (para no hacer esperar todo el backoff a un usuario
/// que acaba de guardar una config nueva). Se usa tanto sin configuración
/// todavía como durante el backoff de reconexión.
///
/// Devuelve `true` si hay que reintentar conectar, `false` si el canal se
/// desconectó del todo (todos los `MpdClient` se dropearon — la app está
/// cerrando) y el hilo debe terminar.
fn wait_while_disconnected(rx: &mpsc::Receiver<MpdCommand>, total_wait: Duration) -> bool {
    let deadline = Instant::now() + total_wait;
    loop {
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        let remaining = (deadline - now).min(Duration::from_millis(300));
        match rx.recv_timeout(remaining) {
            Ok(MpdCommand::ConfigChanged) => return true,
            Ok(cmd) => reply_not_connected(cmd),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

fn resolve_addr(config: &MpdConnectionConfig) -> Result<std::net::SocketAddr, MpdError> {
    (config.host.as_str(), config.port)
        .to_socket_addrs()
        .map_err(MpdError::Io)?
        .next()
        .ok_or(MpdError::ConnectionRefused)
}

fn classify_connect_error(err: std::io::Error) -> MpdError {
    match err.kind() {
        std::io::ErrorKind::TimedOut => MpdError::Timeout,
        std::io::ErrorKind::ConnectionRefused => MpdError::ConnectionRefused,
        _ => MpdError::Io(err),
    }
}

fn is_timeout(err: &MpdError) -> bool {
    matches!(
        err,
        MpdError::Io(io_err)
            if matches!(io_err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
    )
}

fn is_fatal(err: &MpdError) -> bool {
    matches!(err, MpdError::Io(_))
}

pub(crate) fn read_line(reader: &mut BufReader<TcpStream>, timeout: Duration) -> Result<String, MpdError> {
    reader.get_ref().set_read_timeout(Some(timeout))?;
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        return Err(MpdError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "MPD cerró la conexión",
        )));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

pub(crate) fn send_command(reader: &mut BufReader<TcpStream>, command: &str) -> Result<(), MpdError> {
    let stream = reader.get_mut();
    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\n")?;
    Ok(())
}

/// Lee líneas hasta el terminador (`OK`/`ACK ...`) y devuelve el cuerpo
/// (todo lo anterior). Un `ACK` se traduce a `Err` vía
/// `parse_response_terminator` — el cuerpo nunca llega a usarse en ese caso.
fn read_response(reader: &mut BufReader<TcpStream>, timeout: Duration) -> Result<String, MpdError> {
    let mut body = String::new();
    loop {
        let line = read_line(reader, timeout)?;
        if line == "OK" || line.starts_with("ACK ") {
            protocol::parse_response_terminator(&line)?;
            return Ok(body);
        }
        body.push_str(&line);
        body.push('\n');
    }
}

pub(crate) fn send_and_read(reader: &mut BufReader<TcpStream>, command: &str) -> Result<String, MpdError> {
    send_command(reader, command)?;
    read_response(reader, COMMAND_READ_TIMEOUT)
}

pub(crate) fn connect_and_handshake(config: &MpdConnectionConfig) -> Result<BufReader<TcpStream>, MpdError> {
    let addr = resolve_addr(config)?;
    let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(classify_connect_error)?;
    stream.set_nodelay(true).ok();
    let mut reader = BufReader::new(stream);

    let greeting = read_line(&mut reader, COMMAND_READ_TIMEOUT)?;
    protocol::parse_greeting(&greeting)?;

    if let Some(password) = config.password.as_ref().filter(|p| !p.is_empty()) {
        let command = format!("password {}", protocol::quote_arg(password));
        send_and_read(&mut reader, &command)?;
    }

    Ok(reader)
}

fn fetch_status_and_song(reader: &mut BufReader<TcpStream>) -> Result<(MpdStatus, Option<MpdSong>), MpdError> {
    let status = protocol::parse_status(&send_and_read(reader, "status")?)?;
    let current_song = protocol::parse_current_song(&send_and_read(reader, "currentsong")?);
    Ok((status, current_song))
}

/// `list album group artist` da el par álbum→artista; `count group album`
/// da álbum→cantidad de canciones. Dos viajes de red, mezclados acá por
/// título de álbum (mismo espíritu que `list_albums_with_details` del
/// lado de la biblioteca local: el nombre es la clave, no un id — MPD no
/// tiene ids de álbum).
///
/// `list album group artist` imprime **un par por cada combinación**
/// artista×álbum: si un álbum tiene pistas acreditadas a distintos
/// artistas (compilación, colaboraciones), MPD devuelve varias tuplas
/// con el mismo título — hay que fusionarlas en una sola entrada con
/// todos los artistas, igual que hace `list_albums_with_details` en SQL
/// del lado de la biblioteca local (`GROUP BY title` + lista de
/// artistas), o quedan tarjetas repetidas para el mismo álbum.
fn fetch_albums(reader: &mut BufReader<TcpStream>) -> Result<Vec<MpdAlbumSummary>, MpdError> {
    let grouped = protocol::parse_grouped_list(&send_and_read(reader, "list album group artist")?, "Artist", "Album");
    let counts = protocol::parse_counts(&send_and_read(reader, "count group album")?, "Album");

    let mut albums: Vec<(String, Vec<String>)> = Vec::new();
    for (artist, title) in grouped {
        match albums.iter_mut().find(|(existing_title, _)| *existing_title == title) {
            Some((_, artists)) => {
                if let Some(artist) = artist {
                    if !artists.contains(&artist) {
                        artists.push(artist);
                    }
                }
            }
            None => albums.push((title, artist.into_iter().collect())),
        }
    }

    Ok(albums
        .into_iter()
        .map(|(title, mut artist_names)| {
            artist_names.sort();
            let song_count = counts.iter().find(|(t, _)| *t == title).map_or(0, |(_, n)| *n);
            MpdAlbumSummary { title, artist_names, song_count }
        })
        .collect())
}

/// `count group artist` ya da nombre + cantidad de canciones en un solo
/// viaje — a diferencia de álbumes, acá no hace falta combinar con `list`.
fn fetch_artists(reader: &mut BufReader<TcpStream>) -> Result<Vec<MpdArtistSummary>, MpdError> {
    let counts = protocol::parse_counts(&send_and_read(reader, "count group artist")?, "Artist");
    Ok(counts.into_iter().map(|(name, song_count)| MpdArtistSummary { name, song_count }).collect())
}

/// Snapshot inicial justo después de conectar: sin esto, el frontend no
/// tendría nada que mostrar hasta que ocurriera el primer cambio real del
/// lado de MPD.
///
/// `EVENT_QUEUE` viaja **sin** la cola en sí — es solo un aviso de "cambió,
/// volvé a pedirla" (ver `get_mpd_queue`). Una cola real puede tener miles
/// de canciones; mandar ese array entero como payload de un evento (que
/// WRY termina inyectando como script en el WebView) es mucho más pesado
/// que devolverlo como respuesta de un comando normal, y en este sistema
/// específicamente le alcanzaba para trabar el WebView por completo.
fn publish_full_snapshot(reader: &mut BufReader<TcpStream>, app_handle: &AppHandle) -> Result<(), MpdError> {
    let (status, current_song) = fetch_status_and_song(reader)?;
    let _ = app_handle.emit(EVENT_STATUS, MpdStatusEvent { status, current_song });
    let _ = app_handle.emit(EVENT_QUEUE, ());
    Ok(())
}

enum IdleLoopOutcome {
    /// La config cambió (guardada/borrada por el usuario): hay que
    /// reconectar ya mismo con la nueva, sin esperar el backoff.
    ConfigChanged,
    /// Error de E/S real (no un ACK de protocolo): la conexión se
    /// considera perdida, toca reconectar con backoff.
    IoError,
    /// Se dropearon todos los `MpdClient`: apagar el hilo.
    Shutdown,
}

fn refresh_for_subsystem(
    subsystem: &str,
    reader: &mut BufReader<TcpStream>,
    app_handle: &AppHandle,
) -> Result<(), IdleLoopOutcome> {
    let result = match subsystem {
        "player" | "mixer" | "options" => fetch_status_and_song(reader).map(|(status, current_song)| {
            let _ = app_handle.emit(EVENT_STATUS, MpdStatusEvent { status, current_song });
        }),
        // Sin payload a propósito (ver doc-comment de `publish_full_snapshot`)
        // — es solo el aviso de "cambió"; el frontend la vuelve a pedir con
        // `get_mpd_queue` si le importa en ese momento.
        "playlist" => {
            let _ = app_handle.emit(EVENT_QUEUE, ());
            Ok(())
        }
        _ => Ok(()),
    };
    result.map_err(|err| {
        log::warn!("mpd: error refrescando tras idle ({subsystem}): {err}");
        IdleLoopOutcome::IoError
    })
}

/// Ejecuta el comando de control encolado y contesta su `oneshot`.
/// Devuelve si el error (si lo hubo) fue de transporte (`Io`, conexión
/// perdida) — a diferencia de un `ACK` de protocolo, que es una respuesta
/// legítima que ya se le mandó al llamador y no amerita reconectar.
fn execute_command(cmd: MpdCommand, reader: &mut BufReader<TcpStream>) -> bool {
    macro_rules! run {
        ($result:expr, $reply:expr) => {{
            let result = $result;
            let fatal = result.as_ref().is_err_and(is_fatal);
            let _ = $reply.send(result);
            fatal
        }};
    }

    match cmd {
        MpdCommand::ConfigChanged => false,
        MpdCommand::GetStatus(reply) => run!(send_and_read(reader, "status").and_then(|b| protocol::parse_status(&b)), reply),
        MpdCommand::GetCurrentSong(reply) => {
            run!(send_and_read(reader, "currentsong").map(|b| protocol::parse_current_song(&b)), reply)
        }
        MpdCommand::GetQueue(reply) => {
            run!(send_and_read(reader, "playlistinfo").map(|b| protocol::parse_song_list(&b)), reply)
        }
        MpdCommand::Play(reply) => run!(send_and_read(reader, "play").map(|_| ()), reply),
        MpdCommand::PlayId(id, reply) => run!(send_and_read(reader, &format!("playid {id}")).map(|_| ()), reply),
        MpdCommand::Pause(reply) => run!(send_and_read(reader, "pause 1").map(|_| ()), reply),
        MpdCommand::Resume(reply) => run!(send_and_read(reader, "pause 0").map(|_| ()), reply),
        MpdCommand::Stop(reply) => run!(send_and_read(reader, "stop").map(|_| ()), reply),
        MpdCommand::Next(reply) => run!(send_and_read(reader, "next").map(|_| ()), reply),
        MpdCommand::Previous(reply) => run!(send_and_read(reader, "previous").map(|_| ()), reply),
        MpdCommand::SeekCur(seconds, reply) => {
            run!(send_and_read(reader, &format!("seekcur {seconds}")).map(|_| ()), reply)
        }
        MpdCommand::SetVolume(volume, reply) => {
            run!(send_and_read(reader, &format!("setvol {volume}")).map(|_| ()), reply)
        }
        MpdCommand::SetRandom(enabled, reply) => {
            run!(send_and_read(reader, &format!("random {}", enabled as u8)).map(|_| ()), reply)
        }
        MpdCommand::SetRepeat(enabled, reply) => {
            run!(send_and_read(reader, &format!("repeat {}", enabled as u8)).map(|_| ()), reply)
        }
        MpdCommand::Search(query, reply) => {
            let command = format!("search any {}", protocol::quote_arg(&query));
            run!(send_and_read(reader, &command).map(|b| protocol::parse_song_list(&b)), reply)
        }
        MpdCommand::AddToQueue(uri, reply) => {
            let command = format!("addid {}", protocol::quote_arg(&uri));
            run!(send_and_read(reader, &command).and_then(|b| protocol::parse_addid_response(&b)), reply)
        }
        MpdCommand::RemoveFromQueue(id, reply) => {
            run!(send_and_read(reader, &format!("deleteid {id}")).map(|_| ()), reply)
        }
        MpdCommand::ClearQueue(reply) => run!(send_and_read(reader, "clear").map(|_| ()), reply),
        MpdCommand::AddAll(reply) => {
            run!(send_and_read(reader, &format!("add {}", protocol::quote_arg(""))).map(|_| ()), reply)
        }
        MpdCommand::Shuffle(reply) => run!(send_and_read(reader, "shuffle").map(|_| ()), reply),
        MpdCommand::ListAlbums(reply) => run!(fetch_albums(reader), reply),
        MpdCommand::ListArtists(reply) => run!(fetch_artists(reader), reply),
        MpdCommand::SongsByAlbum(album, reply) => {
            let command = format!("find album {}", protocol::quote_arg(&album));
            run!(send_and_read(reader, &command).map(|b| protocol::parse_song_list(&b)), reply)
        }
        MpdCommand::SongsByArtist(artist, reply) => {
            let command = format!("find artist {}", protocol::quote_arg(&artist));
            run!(send_and_read(reader, &command).map(|b| protocol::parse_song_list(&b)), reply)
        }
    }
}

/// Interrumpe el `idle` en curso (`noidle`), ejecuta el comando real y
/// contesta su `oneshot`. Deliberadamente no refresca el estado acá: el
/// cambio que el propio comando haya causado queda pendiente del lado de
/// MPD y el siguiente `idle` (que arranca de nuevo apenas se vuelve al
/// bucle externo) lo va a reportar solo, con el mismo camino que cualquier
/// cambio hecho desde otro cliente.
fn handle_command_while_idle(cmd: MpdCommand, reader: &mut BufReader<TcpStream>) -> Result<(), IdleLoopOutcome> {
    if let Err(err) = send_and_read(reader, "noidle") {
        log::warn!("mpd: error interrumpiendo idle con noidle: {err}");
        reply_not_connected(cmd);
        return Err(IdleLoopOutcome::IoError);
    }
    if execute_command(cmd, reader) {
        return Err(IdleLoopOutcome::IoError);
    }
    Ok(())
}

fn idle_loop(reader: &mut BufReader<TcpStream>, rx: &mpsc::Receiver<MpdCommand>, app_handle: &AppHandle) -> IdleLoopOutcome {
    'idle: loop {
        if let Err(err) = send_command(reader, "idle") {
            log::warn!("mpd: error enviando idle: {err}");
            return IdleLoopOutcome::IoError;
        }

        loop {
            match read_response(reader, IDLE_READ_TIMEOUT) {
                Ok(body) => {
                    for subsystem in protocol::parse_idle_changed(&body) {
                        if let Err(outcome) = refresh_for_subsystem(&subsystem, reader, app_handle) {
                            return outcome;
                        }
                    }
                    continue 'idle;
                }
                Err(err) if is_timeout(&err) => match rx.try_recv() {
                    Ok(MpdCommand::ConfigChanged) => {
                        let _ = send_and_read(reader, "noidle");
                        return IdleLoopOutcome::ConfigChanged;
                    }
                    Ok(cmd) => {
                        if let Err(outcome) = handle_command_while_idle(cmd, reader) {
                            return outcome;
                        }
                        continue 'idle;
                    }
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = send_and_read(reader, "noidle");
                        return IdleLoopOutcome::Shutdown;
                    }
                },
                Err(err) => {
                    log::warn!("mpd: error de E/S en idle: {err}");
                    return IdleLoopOutcome::IoError;
                }
            }
        }
    }
}

fn run(
    rx: mpsc::Receiver<MpdCommand>,
    connection_state: Arc<Mutex<MpdConnectionState>>,
    connection_config: Arc<Mutex<Option<MpdConnectionConfig>>>,
    app_handle: AppHandle,
) {
    loop {
        let config = connection_config.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let Some(config) = config else {
            if !wait_while_disconnected(&rx, Duration::from_millis(300)) {
                return;
            }
            continue;
        };

        set_state(&connection_state, &app_handle, MpdConnectionState::Connecting);

        let mut reader = match connect_and_handshake(&config) {
            Ok(reader) => reader,
            Err(err) => {
                log::warn!("mpd: no se pudo conectar a {}:{}: {err}", config.host, config.port);
                set_state(&connection_state, &app_handle, MpdConnectionState::Disconnected);
                if !wait_while_disconnected(&rx, RECONNECT_BACKOFF) {
                    return;
                }
                continue;
            }
        };

        set_state(&connection_state, &app_handle, MpdConnectionState::Connected);

        if let Err(err) = publish_full_snapshot(&mut reader, &app_handle) {
            log::warn!("mpd: error consultando estado inicial: {err}");
            set_state(&connection_state, &app_handle, MpdConnectionState::Disconnected);
            if !wait_while_disconnected(&rx, RECONNECT_BACKOFF) {
                return;
            }
            continue;
        }

        let outcome = idle_loop(&mut reader, &rx, &app_handle);
        set_state(&connection_state, &app_handle, MpdConnectionState::Disconnected);
        match outcome {
            IdleLoopOutcome::Shutdown => return,
            IdleLoopOutcome::ConfigChanged => continue,
            IdleLoopOutcome::IoError => {
                if !wait_while_disconnected(&rx, RECONNECT_BACKOFF) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::spawn_test_mpd;

    #[test]
    #[ignore]
    fn connects_and_reads_an_empty_status_from_a_real_mpd_server() {
        let (mut child, port, _dir) = spawn_test_mpd();

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        let (status, current_song) = fetch_status_and_song(&mut reader).unwrap();
        assert_eq!(status.state, protocol::MpdPlayState::Stop);
        assert!(current_song.is_none());
        assert!(protocol::parse_song_list(&send_and_read(&mut reader, "playlistinfo").unwrap()).is_empty());

        let _ = child.kill();
    }

    #[test]
    #[ignore]
    fn adding_and_playing_a_real_track_is_reflected_in_status_and_queue() {
        let (mut child, port, dir) = spawn_test_mpd();

        // Un WAV mínimo (silencio) alcanza: MPD solo necesita poder
        // demuxearlo para reportar duración/formato, no hace falta que
        // suene contenido real bajo una salida `null`.
        let track_path = dir.path().join("music").join("silence.wav");
        crate::test_support::write_test_wav(&track_path, 44_100, 44_100 * 2);

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        send_and_read(&mut reader, "update").unwrap();

        // `update` es asíncrono del lado de MPD: reintenta `search` hasta
        // que el archivo aparezca indexado, en vez de un sleep fijo frágil.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let body = send_and_read(&mut reader, "listall").unwrap();
            if !protocol::parse_song_list(&body).is_empty() {
                break;
            }
            if Instant::now() >= deadline {
                panic!("mpd no terminó de indexar la pista de prueba a tiempo");
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        send_and_read(&mut reader, "add \"silence.wav\"").unwrap();
        send_and_read(&mut reader, "play").unwrap();

        let (status, current_song) = fetch_status_and_song(&mut reader).unwrap();
        assert_eq!(status.state, protocol::MpdPlayState::Play);
        assert_eq!(status.song_id, Some(1));
        assert_eq!(current_song.unwrap().file, "silence.wav");

        let queue = protocol::parse_song_list(&send_and_read(&mut reader, "playlistinfo").unwrap());
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].file, "silence.wav");

        let _ = child.kill();
    }

    #[test]
    #[ignore]
    fn a_password_sent_to_a_server_without_auth_configured_is_reported_as_auth_failed() {
        let (mut child, port, _dir) = spawn_test_mpd();

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: Some("cualquier-cosa".to_string()),
        };
        // El servidor de prueba no tiene ninguna contraseña configurada, así
        // que cualquier valor que se mande con `password` es "incorrecto"
        // — MPD real responde `ACK [3@0] {password} incorrect password`
        // (confirmado a mano contra un servidor real), que es exactamente
        // el caso que `parse_response_terminator` mapea a `AuthFailed`.
        let err = connect_and_handshake(&config).unwrap_err();
        assert!(matches!(err, MpdError::AuthFailed));

        let _ = child.kill();
    }

    fn write_tagged_flac(path: &std::path::Path, artist: &str, album: &str) -> bool {
        std::process::Command::new("ffmpeg")
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-c:a",
                "flac",
                "-metadata",
                &format!("artist={artist}"),
                "-metadata",
                &format!("album={album}"),
                "-y",
                "-loglevel",
                "error",
            ])
            .arg(path)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    #[test]
    #[ignore]
    fn lists_albums_and_artists_grouped_from_real_tagged_tracks() {
        let (mut child, port, dir) = spawn_test_mpd();
        let music_dir = dir.path().join("music");
        assert!(write_tagged_flac(&music_dir.join("a1.flac"), "ArtistaA", "AlbumUno"));
        assert!(write_tagged_flac(&music_dir.join("a2.flac"), "ArtistaA", "AlbumDos"));
        assert!(write_tagged_flac(&music_dir.join("b1.flac"), "ArtistaB", "AlbumTres"));
        // Mismo álbum que b1.flac pero con otro artista: prueba que
        // `fetch_albums` fusiona ambos en una sola entrada en vez de
        // repetir la tarjeta de "AlbumTres" una vez por artista.
        assert!(write_tagged_flac(&music_dir.join("c1.flac"), "ArtistaC", "AlbumTres"));

        let config = MpdConnectionConfig {
            host: "127.0.0.1".to_string(),
            port,
            password: None,
        };
        let mut reader = connect_and_handshake(&config).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            send_and_read(&mut reader, "update").unwrap();
            if protocol::parse_song_list(&send_and_read(&mut reader, "listall").unwrap()).len() == 4 {
                break;
            }
            if Instant::now() >= deadline {
                panic!("mpd no terminó de indexar a tiempo");
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        let mut albums = fetch_albums(&mut reader).unwrap();
        albums.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(albums.len(), 3);
        assert_eq!(albums[0].title, "AlbumDos");
        assert_eq!(albums[0].artist_names, vec!["ArtistaA".to_string()]);
        assert_eq!(albums[0].song_count, 1);

        let album_tres = albums.iter().find(|a| a.title == "AlbumTres").unwrap();
        assert_eq!(album_tres.artist_names, vec!["ArtistaB".to_string(), "ArtistaC".to_string()]);
        assert_eq!(album_tres.song_count, 2);

        let mut artists = fetch_artists(&mut reader).unwrap();
        artists.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(artists.len(), 3);
        assert_eq!(artists[0].name, "ArtistaA");
        assert_eq!(artists[0].song_count, 2);
        assert_eq!(artists[1].name, "ArtistaB");
        assert_eq!(artists[1].song_count, 1);
        assert_eq!(artists[2].name, "ArtistaC");
        assert_eq!(artists[2].song_count, 1);

        let _ = child.kill();
    }
}
