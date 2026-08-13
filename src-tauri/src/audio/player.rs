use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, StreamTrait};
use serde::{Deserialize, Serialize};

use super::decoder::open_track;
use super::output::{matching_output_config, resolve_output_device};
use super::spectrum::SpectrumAnalyzer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackState {
    Stopped,
    /// Abriendo el contenedor y decodificando el primer paquete (module
    /// 5). Con streaming esto suele ser casi instantáneo, pero se deja
    /// como red de seguridad para contenedores con índices grandes o
    /// discos lentos — sin este estado intermedio la UI no distingue
    /// "está cargando" de "no hizo nada".
    Loading,
    Playing,
    Paused,
}

enum PlaybackCommand {
    Play(PathBuf),
    Pause,
    Resume,
    Stop,
    Seek(f64),
    /// El dispositivo preferido (ver `AudioPlayer::output_device`) ya
    /// cambió cuando llega este mensaje; si hay algo sonando, reconstruye
    /// el stream en la posición actual para que el cambio se sienta de
    /// inmediato en vez de recién en la próxima pista.
    ChangeOutputDevice,
}

/// Metadatos de la pista actual, informativos únicamente: el motor de
/// audio los guarda tal cual y los expone vía [`AudioPlayer::metadata`],
/// pero no los usa para decodificar/reproducir nada. Pensados sobre todo
/// para alimentar el servicio MPRIS (título/artista/álbum/carátula en el
/// widget de medios del escritorio).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackMetadata {
    pub track_id: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_path: Option<PathBuf>,
    pub duration_seconds: Option<u32>,
}

/// Mensaje del hilo de decodificación hacia el callback de audio. Un solo
/// tipo de mensaje basta: el fin de la pista se detecta cuando el canal se
/// desconecta (el hilo de decodificación suelta `tx` al terminar su bucle),
/// no con un mensaje explícito de "terminé".
enum DecodeMsg {
    Chunk(Vec<f32>),
}

/// Orquestador de reproducción (module 5): decodificación + salida cpal
/// corren enteramente en un hilo dedicado, nunca en el hilo de IPC de
/// Tauri (normativa "Bloqueos UI"). El control llega por un `mpsc` desde
/// cualquier hilo que llame a `play`/`pause`/`resume`/`stop`/`seek`.
///
/// La decodificación es en streaming: solo se decodifica el primer
/// paquete antes de arrancar a sonar, y un hilo aparte sigue decodificando
/// el resto mientras ya está sonando — decodificar el archivo completo
/// antes de reproducir (el diseño anterior) tardaba varios segundos en
/// pistas largas sin dar ninguna señal a la UI.
#[derive(Clone)]
pub struct AudioPlayer {
    tx: mpsc::Sender<PlaybackCommand>,
    state: Arc<Mutex<PlaybackState>>,
    spectrum: Arc<Mutex<Vec<f32>>>,
    position: Arc<Mutex<f64>>,
    metadata: Arc<Mutex<Option<TrackMetadata>>>,
    /// Ganancia lineal [0.0, 1.0] aplicada en el callback de audio (ver
    /// `start_stream`). A 1.0 (el valor por defecto) la salida sigue
    /// siendo bit-perfect — la normativa de "eludir mezcladores genéricos"
    /// del módulo 5 es sobre la tasa de muestreo, no sobre dar al usuario
    /// un control de volumen.
    volume: Arc<Mutex<f32>>,
    /// Id de `cpal` (ver `output::OutputDeviceInfo`) del dispositivo de
    /// salida elegido, o `None` para el default del sistema. Se lee en
    /// cada `start_stream`, igual que `volume` se lee en cada callback.
    output_device: Arc<Mutex<Option<String>>>,
}

impl AudioPlayer {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(PlaybackState::Stopped));
        let spectrum = Arc::new(Mutex::new(Vec::new()));
        let position = Arc::new(Mutex::new(0.0));
        let metadata = Arc::new(Mutex::new(None));
        let volume = Arc::new(Mutex::new(1.0f32));
        let output_device = Arc::new(Mutex::new(None));
        let state_for_thread = Arc::clone(&state);
        let spectrum_for_thread = Arc::clone(&spectrum);
        let position_for_thread = Arc::clone(&position);
        let metadata_for_thread = Arc::clone(&metadata);
        let volume_for_thread = Arc::clone(&volume);
        let output_device_for_thread = Arc::clone(&output_device);

        std::thread::spawn(move || {
            run(
                rx,
                state_for_thread,
                spectrum_for_thread,
                position_for_thread,
                metadata_for_thread,
                volume_for_thread,
                output_device_for_thread,
            )
        });

        Self {
            tx,
            state,
            spectrum,
            position,
            metadata,
            volume,
            output_device,
        }
    }

    /// Encola la reproducción de `path`. Es "fire and forget": si falla la
    /// decodificación o no hay dispositivo de salida, el hilo de audio deja
    /// el estado en `Stopped` — el llamador debe consultar [`Self::state`]
    /// en vez de esperar un `Result` síncrono de esta llamada. `metadata`
    /// no afecta la decodificación: solo queda disponible vía
    /// [`Self::metadata`] (usado por el servicio MPRIS).
    pub fn play(&self, path: PathBuf, metadata: TrackMetadata) {
        *self.metadata.lock().unwrap_or_else(|p| p.into_inner()) = Some(metadata);
        let _ = self.tx.send(PlaybackCommand::Play(path));
    }

    pub fn pause(&self) {
        let _ = self.tx.send(PlaybackCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(PlaybackCommand::Resume);
    }

    pub fn stop(&self) {
        *self.metadata.lock().unwrap_or_else(|p| p.into_inner()) = None;
        let _ = self.tx.send(PlaybackCommand::Stop);
    }

    /// Salta a `seconds` dentro de la pista actual. No hace nada si no
    /// hay ninguna pista cargada.
    pub fn seek(&self, seconds: f64) {
        let _ = self.tx.send(PlaybackCommand::Seek(seconds));
    }

    pub fn state(&self) -> PlaybackState {
        *self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Segundos transcurridos desde el inicio de la pista actual.
    pub fn position(&self) -> f64 {
        *self.position.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Metadatos de la pista actual (ver [`TrackMetadata`]), o `None` si no
    /// hay ninguna cargada. El hilo de control también los limpia solo
    /// cuando una pista termina por sí misma (ver `run`).
    pub fn metadata(&self) -> Option<TrackMetadata> {
        self.metadata.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// Últimas `BAR_COUNT` magnitudes calculadas por el analizador de
    /// espectro, o un vector vacío si no hay ninguna pista sonando todavía.
    /// Pensado para que el frontend lo sondee a ~30-60 fps mientras dibuja
    /// el visualizador; no hay push por eventos porque redibujar un canvas
    /// encaja mejor con `requestAnimationFrame` que con IPC.
    pub fn spectrum(&self) -> Vec<f32> {
        self.spectrum
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Fija la ganancia de salida, saturando a [0.0, 1.0]. Se aplica de
    /// inmediato al stream en curso (leída en cada callback de audio, ver
    /// `start_stream`) sin necesidad de reiniciar la reproducción.
    pub fn set_volume(&self, volume: f32) {
        *self.volume.lock().unwrap_or_else(|p| p.into_inner()) = volume.clamp(0.0, 1.0);
    }

    pub fn volume(&self) -> f32 {
        *self.volume.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Fija el dispositivo de salida preferido (su id de `cpal`, ver
    /// `output::OutputDeviceInfo`), o `None` para volver al default del
    /// sistema. Si hay una pista sonando/pausada, reconstruye el stream de
    /// inmediato en la posición actual en vez de esperar a la próxima vez
    /// que se llame a `play`.
    pub fn set_output_device(&self, device_id: Option<String>) {
        *self.output_device.lock().unwrap_or_else(|p| p.into_inner()) = device_id;
        let _ = self.tx.send(PlaybackCommand::ChangeOutputDevice);
    }

    pub fn output_device(&self) -> Option<String> {
        self.output_device.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

fn set_state(state: &Mutex<PlaybackState>, value: PlaybackState) {
    *state.lock().unwrap_or_else(|p| p.into_inner()) = value;
}

fn clear_spectrum(spectrum: &Mutex<Vec<f32>>) {
    spectrum.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn clear_metadata(metadata: &Mutex<Option<TrackMetadata>>) {
    *metadata.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// Buffer intermedio entre el hilo de decodificación y el callback de
/// audio (que no puede bloquearse esperando datos). `fill` nunca espera:
/// si el hilo de decodificación no ha producido suficiente todavía, el
/// resto del buffer de salida se rellena con silencio en el llamador.
struct StreamBuffer {
    rx: mpsc::Receiver<DecodeMsg>,
    leftover: Vec<f32>,
    leftover_pos: usize,
    decoder_done: bool,
}

impl StreamBuffer {
    fn fill(&mut self, out: &mut [f32]) -> usize {
        let mut written = 0;
        while written < out.len() {
            if self.leftover_pos < self.leftover.len() {
                let available = self.leftover.len() - self.leftover_pos;
                let need = out.len() - written;
                let n = available.min(need);
                out[written..written + n]
                    .copy_from_slice(&self.leftover[self.leftover_pos..self.leftover_pos + n]);
                self.leftover_pos += n;
                written += n;
                continue;
            }
            match self.rx.try_recv() {
                Ok(DecodeMsg::Chunk(chunk)) => {
                    self.leftover = chunk;
                    self.leftover_pos = 0;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.decoder_done = true;
                    break;
                }
            }
        }
        written
    }

    /// El hilo de decodificación terminó (fin de pista o error) Y ya se
    /// consumió hasta el último byte que llegó a mandar.
    fn is_finished(&self) -> bool {
        self.decoder_done && self.leftover_pos >= self.leftover.len()
    }
}

/// Abre `path`, busca `start_seconds` si no es 0, decodifica el primer
/// paquete (rápido: eso ya alcanza para arrancar a sonar) y deja un hilo
/// aparte decodificando el resto mientras el stream de `cpal` ya está
/// activo — a diferencia de decodificar el archivo entero por adelantado,
/// que en una pista larga tardaba varios segundos sin dar ninguna señal.
/// Agrupa el estado compartido entre el hilo de control (`run`) y cada
/// stream de `cpal` que arranca (uno por `Play`/`Seek`): pasarlos sueltos
/// como parámetros de `start_stream` hacía crecer la firma más allá de lo
/// que acepta el lint de clippy sobre número de argumentos.
struct StreamHandles {
    paused: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    spectrum: Arc<Mutex<Vec<f32>>>,
    position: Arc<Mutex<f64>>,
    metadata: Arc<Mutex<Option<TrackMetadata>>>,
    volume: Arc<Mutex<f32>>,
    output_device: Arc<Mutex<Option<String>>>,
}

fn start_stream(
    path: &Path,
    start_seconds: f64,
    handles: &StreamHandles,
) -> Result<cpal::Stream, crate::error::AudioError> {
    let metadata = &handles.metadata;
    let mut track = open_track(path)?;

    // La duración importada por `lofty` (module 8) puede faltar o ser 0 en
    // algunos archivos VBR sin cabecera Xing/VBRI válida; la que da el
    // propio contenedor que se está a punto de decodificar es más
    // confiable, así que la reemplaza cuando está disponible — esto es lo
    // que ve la barra de progreso y MPRIS.
    if let Some(seconds) = track.total_duration_seconds() {
        let mut guard = metadata.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(meta) = guard.as_mut() {
            meta.duration_seconds = Some(seconds.round() as u32);
        }
    } else {
        // Algunos MP3 sin cabecera Xing/VBRI válida no exponen `n_frames`
        // en el contenedor: ni symphonia ni lofty (al importar) pueden
        // saber la duración de antemano. La única forma de conocerla es
        // demuxear el archivo entero — sin decodificar audio, ver
        // `scan_total_duration_seconds` — así que se hace en un hilo aparte
        // para no retrasar el arranque de la reproducción, y el resultado
        // solo se aplica si para cuando termine seguimos con la misma
        // pista cargada (comparando `track_id`, no la metadata completa,
        // que puede haber cambiado de todos modos si el usuario saltó
        // rápido a otra pista y volvió a la misma).
        let expected_track_id = metadata
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .map(|m| m.track_id);
        let scan_path = path.to_path_buf();
        let metadata_for_scan = Arc::clone(metadata);
        std::thread::spawn(move || {
            let Ok(scan_track) = open_track(&scan_path) else {
                return;
            };
            let Some(seconds) = scan_track.scan_total_duration_seconds() else {
                return;
            };
            let mut guard = metadata_for_scan.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(meta) = guard.as_mut() {
                if Some(meta.track_id) == expected_track_id {
                    meta.duration_seconds = Some(seconds.round() as u32);
                }
            }
        });
    }

    if start_seconds > 0.0 {
        track.seek(start_seconds)?;
    }

    let (first_chunk, spec) = track.next_chunk()?.ok_or_else(|| {
        crate::error::AudioError::Decode("la pista no tiene audio decodificable".to_string())
    })?;

    let preferred_device =
        handles.output_device.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let device = resolve_output_device(preferred_device.as_deref())?;
    let config = matching_output_config(&device, spec)?;
    let channels = config.channels.max(1) as usize;
    let sample_rate = spec.sample_rate;

    *handles.position.lock().unwrap_or_else(|p| p.into_inner()) = start_seconds;

    // Colchón de unos pocos segundos: absorbe el jitter normal del hilo de
    // decodificación sin usar memoria sin límite en pistas muy largas
    // (a diferencia de decodificar todo el archivo por adelantado).
    const CHANNEL_CAPACITY: usize = 64;
    let (tx, rx) = mpsc::sync_channel::<DecodeMsg>(CHANNEL_CAPACITY);
    let _ = tx.send(DecodeMsg::Chunk(first_chunk));

    std::thread::spawn(move || {
        loop {
            match track.next_chunk() {
                Ok(Some((chunk, _))) => {
                    if tx.send(DecodeMsg::Chunk(chunk)).is_err() {
                        break; // el stream se detuvo/cambió de pista: no seguir decodificando
                    }
                }
                Ok(None) => break, // fin de la pista
                Err(err) => {
                    log::warn!("error decodificando: {err}");
                    break;
                }
            }
        }
        // Al terminar el bucle, `tx` se dropea junto con el hilo,
        // desconectando el canal: es la señal de "no vendrá más" que
        // `StreamBuffer::is_finished` necesita, sin un mensaje explícito.
    });

    let mut stream_buffer = StreamBuffer {
        rx,
        leftover: Vec::new(),
        leftover_pos: 0,
        decoder_done: false,
    };
    let mut analyzer = SpectrumAnalyzer::new(Arc::clone(&handles.spectrum));
    let paused = Arc::clone(&handles.paused);
    let finished = Arc::clone(&handles.finished);
    let position = Arc::clone(&handles.position);
    let volume = Arc::clone(&handles.volume);

    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                if paused.load(Ordering::Relaxed) {
                    data.fill(0.0);
                    return;
                }

                let written = stream_buffer.fill(data);
                if written < data.len() {
                    // No hay suficiente decodificado todavía (o se acabó la
                    // pista): silencio en vez de repetir/basura.
                    data[written..].fill(0.0);
                }

                // A ganancia 1.0 (el valor por defecto) esto es un no-op:
                // sigue siendo bit-perfect. Se aplica antes del analizador
                // de espectro para que el visualizador refleje lo que
                // realmente suena, no la señal decodificada cruda.
                let gain = *volume.lock().unwrap_or_else(|p| p.into_inner());
                if gain != 1.0 {
                    for sample in &mut data[..written] {
                        *sample *= gain;
                    }
                }
                analyzer.feed(data, channels);

                if written > 0 {
                    let frames = written / channels;
                    *position.lock().unwrap_or_else(|p| p.into_inner()) +=
                        frames as f64 / f64::from(sample_rate);
                }

                if stream_buffer.is_finished() {
                    finished.store(true, Ordering::Relaxed);
                }
            },
            |err| log::error!("error en el stream de audio: {err}"),
            None,
        )
        .map_err(|e| crate::error::AudioError::OutputDevice(e.to_string()))?;

    stream
        .play()
        .map_err(|e| crate::error::AudioError::OutputDevice(e.to_string()))?;

    Ok(stream)
}

fn run(
    rx: mpsc::Receiver<PlaybackCommand>,
    state: Arc<Mutex<PlaybackState>>,
    spectrum: Arc<Mutex<Vec<f32>>>,
    position: Arc<Mutex<f64>>,
    metadata: Arc<Mutex<Option<TrackMetadata>>>,
    volume: Arc<Mutex<f32>>,
    output_device: Arc<Mutex<Option<String>>>,
) {
    // El `cpal::Stream` activo vive en esta variable local al hilo: nunca
    // cruza a otro hilo, así que no importa que no sea `Send` en algunos
    // backends.
    let mut current_stream: Option<cpal::Stream> = None;
    let mut current_path: Option<PathBuf> = None;
    let paused = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let handles = StreamHandles {
        paused: Arc::clone(&paused),
        finished: Arc::clone(&finished),
        spectrum: Arc::clone(&spectrum),
        position: Arc::clone(&position),
        metadata: Arc::clone(&metadata),
        volume: Arc::clone(&volume),
        output_device: Arc::clone(&output_device),
    };

    loop {
        // `recv_timeout` en vez de `recv()`: además de comandos explícitos
        // hay que reaccionar a que la pista actual termine sola (bandera
        // `finished`, puesta por el callback de audio), y ese evento no
        // llega por el canal.
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(PlaybackCommand::Play(path)) => {
                current_stream = None; // suelta/detiene el stream anterior
                paused.store(false, Ordering::Relaxed);
                finished.store(false, Ordering::Relaxed);
                clear_spectrum(&spectrum);
                set_state(&state, PlaybackState::Loading);
                match start_stream(&path, 0.0, &handles) {
                    Ok(stream) => {
                        current_stream = Some(stream);
                        current_path = Some(path);
                        set_state(&state, PlaybackState::Playing);
                    }
                    Err(err) => {
                        log::warn!("no se pudo iniciar la reproducción de {}: {err}", path.display());
                        current_path = None;
                        clear_metadata(&metadata);
                        set_state(&state, PlaybackState::Stopped);
                    }
                }
            }
            Ok(PlaybackCommand::Pause) => {
                if current_stream.is_some() {
                    paused.store(true, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Paused);
                }
            }
            Ok(PlaybackCommand::Resume) => {
                if current_stream.is_some() {
                    paused.store(false, Ordering::Relaxed);
                    set_state(&state, PlaybackState::Playing);
                }
            }
            Ok(PlaybackCommand::Stop) => {
                current_stream = None;
                current_path = None;
                clear_spectrum(&spectrum);
                clear_metadata(&metadata);
                set_state(&state, PlaybackState::Stopped);
            }
            Ok(PlaybackCommand::Seek(seconds)) => {
                if let Some(path) = current_path.clone() {
                    current_stream = None; // suelta el stream viejo (y con él, su hilo de decode)
                    finished.store(false, Ordering::Relaxed);
                    clear_spectrum(&spectrum);
                    // `paused` no se toca: un seek no debe des-pausar ni
                    // reanudar por sí solo.
                    match start_stream(&path, seconds, &handles) {
                        Ok(stream) => current_stream = Some(stream),
                        Err(err) => {
                            log::warn!("no se pudo buscar en {}: {err}", path.display());
                            current_path = None;
                            clear_metadata(&metadata);
                            set_state(&state, PlaybackState::Stopped);
                        }
                    }
                }
            }
            Ok(PlaybackCommand::ChangeOutputDevice) => {
                if let Some(path) = current_path.clone() {
                    let restart_position =
                        *position.lock().unwrap_or_else(|p| p.into_inner());
                    current_stream = None; // suelta el stream viejo (y con él, su hilo de decode)
                    finished.store(false, Ordering::Relaxed);
                    clear_spectrum(&spectrum);
                    // `paused` no se toca, igual que en `Seek`: cambiar de
                    // dispositivo no debe des-pausar ni reanudar por sí solo.
                    match start_stream(&path, restart_position, &handles) {
                        Ok(stream) => current_stream = Some(stream),
                        Err(err) => {
                            log::warn!("no se pudo cambiar el dispositivo de salida: {err}");
                            current_path = None;
                            clear_metadata(&metadata);
                            set_state(&state, PlaybackState::Stopped);
                        }
                    }
                }
                // Sin pista cargada no hay stream que reconstruir: la
                // preferencia ya quedó guardada y se aplica en el próximo `Play`.
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if current_stream.is_some() && finished.load(Ordering::Relaxed) {
                    current_stream = None;
                    current_path = None;
                    clear_spectrum(&spectrum);
                    clear_metadata(&metadata);
                    set_state(&state, PlaybackState::Stopped);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_until(player: &AudioPlayer, expected: PlaybackState, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if player.state() == expected {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn spawn_starts_in_stopped_state() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.state(), PlaybackState::Stopped);
    }

    #[test]
    fn spawn_starts_with_an_empty_spectrum() {
        let player = AudioPlayer::spawn();
        assert!(player.spectrum().is_empty());
    }

    #[test]
    fn spawn_starts_at_position_zero() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.position(), 0.0);
    }

    #[test]
    fn spawn_starts_at_full_volume() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.volume(), 1.0);
    }

    #[test]
    fn spawn_starts_with_the_default_output_device() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.output_device(), None);
    }

    #[test]
    fn set_output_device_round_trips() {
        let player = AudioPlayer::spawn();
        player.set_output_device(Some("alsa:hw:0,0".to_string()));
        assert_eq!(player.output_device(), Some("alsa:hw:0,0".to_string()));

        player.set_output_device(None);
        assert_eq!(player.output_device(), None);
    }

    #[test]
    fn set_output_device_without_active_playback_never_panics() {
        let player = AudioPlayer::spawn();
        player.set_output_device(Some("no-existe".to_string()));
        // No hay nada sonando: solo debe guardar la preferencia sin
        // intentar reconstruir ningún stream.
        assert_eq!(player.state(), PlaybackState::Stopped);
    }

    #[test]
    fn set_volume_clamps_out_of_range_values() {
        let player = AudioPlayer::spawn();
        player.set_volume(1.5);
        assert_eq!(player.volume(), 1.0);
        player.set_volume(-0.5);
        assert_eq!(player.volume(), 0.0);
        player.set_volume(0.4);
        assert_eq!(player.volume(), 0.4);
    }

    #[test]
    fn pause_resume_stop_without_active_playback_never_panic() {
        let player = AudioPlayer::spawn();
        player.pause();
        player.resume();
        player.seek(5.0);
        player.stop();
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_millis(200)));
    }

    #[test]
    fn playing_a_missing_file_leaves_state_stopped() {
        let player = AudioPlayer::spawn();
        player.play(PathBuf::from("/no/existe/track.flac"), TrackMetadata::default());
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_millis(500)));
    }

    #[test]
    fn spawn_starts_with_no_metadata() {
        let player = AudioPlayer::spawn();
        assert_eq!(player.metadata(), None);
    }

    #[test]
    fn play_stores_metadata_immediately_even_before_decoding_starts() {
        let player = AudioPlayer::spawn();
        let metadata = TrackMetadata {
            track_id: 42,
            title: "Otro ladrillo en la pared".to_string(),
            artist: Some("Pink Floyd".to_string()),
            album: Some("The Wall".to_string()),
            art_path: None,
            duration_seconds: Some(200),
        };
        // `play()` deja el metadata disponible de inmediato (síncrono),
        // sin esperar a que el hilo de audio llegue a abrir el archivo.
        player.play(PathBuf::from("/no/existe/track.flac"), metadata.clone());
        assert_eq!(player.metadata(), Some(metadata));
    }

    #[test]
    fn a_failed_play_clears_metadata_once_stopped() {
        let player = AudioPlayer::spawn();
        player.play(
            PathBuf::from("/no/existe/track.flac"),
            TrackMetadata {
                title: "No debería quedar".to_string(),
                ..Default::default()
            },
        );
        // `play()` deja el metadata en `Some` de inmediato (síncrono, ver
        // el test de arriba); por eso no hay ambigüedad esperando a que
        // vuelva a `None` — a diferencia de esperar el estado `Stopped`,
        // que también es el valor inicial antes de jugar ninguna pista.
        let start = Instant::now();
        let mut cleared = false;
        while start.elapsed() < Duration::from_millis(500) {
            if player.metadata().is_none() {
                cleared = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(cleared, "el metadata debería limpiarse tras un play() fallido");
    }

    #[test]
    fn stop_clears_metadata() {
        let player = AudioPlayer::spawn();
        player.play(
            PathBuf::from("/no/existe/track.flac"),
            TrackMetadata {
                title: "T".to_string(),
                ..Default::default()
            },
        );
        player.stop();
        assert_eq!(player.metadata(), None);
    }

    // Requiere un dispositivo de salida de audio real y funcional; se
    // excluye del `cargo test` normal y se corre a propósito con
    // `cargo test -- --ignored` en una máquina con audio.
    #[test]
    #[ignore]
    fn playing_a_real_wav_transitions_through_playing_and_paused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 2);

        let player = AudioPlayer::spawn();
        player.play(path, TrackMetadata::default());
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        // El analizador de espectro necesita acumular una ventana completa
        // (1024 frames) antes de publicar la primera barra; con 2s de tono
        // real sonando hay tiempo de sobra.
        let got_spectrum = {
            let start = Instant::now();
            let mut found = false;
            while start.elapsed() < Duration::from_secs(1) {
                if !player.spectrum().is_empty() {
                    found = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            found
        };
        assert!(got_spectrum, "se esperaba que el espectro publicara barras mientras suena audio real");

        player.pause();
        assert!(wait_until(&player, PlaybackState::Paused, Duration::from_secs(1)));

        player.stop();
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_secs(1)));
        assert!(player.spectrum().is_empty(), "el espectro debe limpiarse al detener");
    }

    #[test]
    #[ignore]
    fn a_track_stops_by_itself_when_it_reaches_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("short.wav");
        // 0.3s: corto a propósito para no alargar la suite ignorada.
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 3 / 10);

        let player = AudioPlayer::spawn();
        player.play(path, TrackMetadata::default());
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        // Nadie llama a stop(): debe transicionar solo al terminar la pista.
        assert!(wait_until(&player, PlaybackState::Stopped, Duration::from_secs(3)));
        assert!(player.spectrum().is_empty());
    }

    #[test]
    #[ignore]
    fn position_advances_roughly_in_real_time_while_playing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 3);

        let player = AudioPlayer::spawn();
        player.play(path, TrackMetadata::default());
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        std::thread::sleep(Duration::from_millis(800));
        let position = player.position();
        assert!(
            (0.5..=1.2).contains(&position),
            "se esperaba ~0.8s de posición tras 800ms sonando, fue {position}"
        );

        player.stop();
    }

    #[test]
    #[ignore]
    fn seek_jumps_the_reported_position_forward() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        crate::test_support::write_test_wav(&path, 44_100, 44_100 * 5);

        let player = AudioPlayer::spawn();
        player.play(path, TrackMetadata::default());
        assert!(wait_until(&player, PlaybackState::Playing, Duration::from_secs(2)));

        player.seek(3.0);
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            player.position() >= 3.0,
            "se esperaba posición >= 3.0 tras seek(3.0), fue {}",
            player.position()
        );

        player.stop();
    }
}
