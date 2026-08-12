//! Integración MPRIS (D-Bus): expone lo que está sonando — con carátula,
//! progreso y controles — al widget de medios del escritorio, `playerctl`,
//! teclas multimedia, KDE Connect, etc.
//!
//! `mpris_server::Player` usa `Rc` internamente (no es `Send`/`Sync`), así
//! que corre en su propio hilo con un runtime tokio de un solo hilo
//! (`LocalSet`), separado del pool de tareas de Tauri. La cola de
//! reproducción vive en el frontend (Svelte), no aquí: Play/Pausa/
//! Detener/Seek van directo a [`AudioPlayer`], pero Siguiente/Anterior se
//! reenvían al frontend como evento — ahí es donde `playNext`/
//! `playPrevious` saben qué sigue.

use std::time::Duration;

use mpris_server::{Metadata, Player, PlaybackStatus, Time, TrackId};
use tauri::{AppHandle, Emitter};

use super::player::{AudioPlayer, PlaybackState, TrackMetadata};

const BUS_NAME_SUFFIX: &str = "vitrola";
const MPRIS_COMMAND_EVENT: &str = "vitrola://mpris-command";
const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Arranca el servicio MPRIS en un hilo dedicado. No devuelve nada
/// utilizable: si falla (p. ej. otra instancia de la app ya registró el
/// mismo nombre de bus), solo se registra un warning — la app sigue
/// funcionando sin integración MPRIS, igual que cualquier otro fallo de
/// un servicio opcional del sistema.
pub fn spawn(audio: AudioPlayer, app: AppHandle) {
    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(err) => {
                log::warn!("no se pudo crear el runtime de MPRIS: {err}");
                return;
            }
        };

        let local = tokio::task::LocalSet::new();
        local.block_on(&runtime, async move {
            if let Err(err) = run(audio, app).await {
                log::warn!("no se pudo iniciar el servicio MPRIS: {err}");
            }
        });
    });
}

fn playback_status_of(state: PlaybackState) -> PlaybackStatus {
    match state {
        // `Loading` no existe en MPRIS; es tan breve (streaming, ver
        // decoder.rs) que reportar "Playing" un instante antes de que
        // realmente suene es imperceptible, y es más útil que "Stopped".
        PlaybackState::Playing | PlaybackState::Loading => PlaybackStatus::Playing,
        PlaybackState::Paused => PlaybackStatus::Paused,
        PlaybackState::Stopped => PlaybackStatus::Stopped,
    }
}

fn metadata_of(meta: &Option<TrackMetadata>) -> Metadata {
    let Some(meta) = meta else {
        return Metadata::new();
    };

    let track_id = TrackId::try_from(format!("/org/mpris/MediaPlayer2/vitrola/Track/{}", meta.track_id))
        .unwrap_or(TrackId::NO_TRACK);

    let mut builder = Metadata::builder().trackid(track_id).title(meta.title.clone());

    if let Some(artist) = &meta.artist {
        builder = builder.artist([artist.clone()]);
    }
    if let Some(album) = &meta.album {
        builder = builder.album(album.clone());
    }
    if let Some(seconds) = meta.duration_seconds {
        builder = builder.length(Time::from_secs(i64::from(seconds)));
    }
    if let Some(art_path) = &meta.art_path {
        match url::Url::from_file_path(art_path) {
            Ok(url) => builder = builder.art_url(url.to_string()),
            Err(()) => log::warn!("no se pudo construir file:// URI para {}", art_path.display()),
        }
    }

    builder.build()
}

async fn run(audio: AudioPlayer, app: AppHandle) -> mpris_server::zbus::Result<()> {
    let player = Player::builder(BUS_NAME_SUFFIX)
        .identity("Vitrola")
        .desktop_entry("vitrola")
        .can_quit(false)
        .can_raise(false)
        .can_play(true)
        .can_pause(true)
        .can_seek(true)
        .can_go_next(true)
        .can_go_previous(true)
        .can_control(true)
        .playback_status(playback_status_of(audio.state()))
        .metadata(metadata_of(&audio.metadata()))
        .build()
        .await?;

    // Play/Pausa/Detener/Seek no necesitan al frontend para nada: van
    // directo al motor de audio, que ya es la fuente de verdad tanto para
    // MPRIS como para el sondeo que hace la UI.
    {
        let audio = audio.clone();
        player.connect_play_pause(move |_player| match audio.state() {
            PlaybackState::Playing => audio.pause(),
            PlaybackState::Paused => audio.resume(),
            PlaybackState::Loading | PlaybackState::Stopped => {}
        });
    }
    {
        let audio = audio.clone();
        player.connect_play(move |_player| {
            if audio.state() == PlaybackState::Paused {
                audio.resume();
            }
        });
    }
    {
        let audio = audio.clone();
        player.connect_pause(move |_player| audio.pause());
    }
    {
        let audio = audio.clone();
        player.connect_stop(move |_player| audio.stop());
    }
    {
        // `Seek` de MPRIS es un OFFSET relativo a la posición actual
        // (puede ser negativo), no una posición absoluta.
        let audio = audio.clone();
        player.connect_seek(move |_player, offset| {
            let offset_secs = offset.as_micros() as f64 / 1_000_000.0;
            audio.seek((audio.position() + offset_secs).max(0.0));
        });
    }
    {
        let audio = audio.clone();
        player.connect_set_position(move |_player, _track_id, position| {
            let position_secs = position.as_micros() as f64 / 1_000_000.0;
            audio.seek(position_secs.max(0.0));
        });
    }
    // Siguiente/Anterior sí necesitan al frontend: la cola de reproducción
    // vive ahí (stores/queue.ts), no en el motor de audio.
    {
        let app = app.clone();
        player.connect_next(move |_player| {
            let _ = app.emit(MPRIS_COMMAND_EVENT, "next");
        });
    }
    {
        let app = app.clone();
        player.connect_previous(move |_player| {
            let _ = app.emit(MPRIS_COMMAND_EVENT, "previous");
        });
    }

    tokio::task::spawn_local(player.run());

    // MPRIS no emite `PropertiesChanged` para `Position` (los clientes la
    // sondean); pero `PlaybackStatus`/`Metadata` sí esperan el señal
    // cuando cambian de verdad, así que se comparan contra el último
    // valor conocido para no espamear señales idénticas cada 500ms.
    let mut last_status = playback_status_of(audio.state());
    let mut last_metadata = audio.metadata();

    loop {
        tokio::time::sleep(POLL_INTERVAL).await;

        let position_micros = (audio.position() * 1_000_000.0) as i64;
        player.set_position(Time::from_micros(position_micros));

        let status = playback_status_of(audio.state());
        if status != last_status {
            if let Err(err) = player.set_playback_status(status).await {
                log::warn!("no se pudo actualizar el estado MPRIS: {err}");
            }
            last_status = status;
        }

        let metadata = audio.metadata();
        if metadata != last_metadata {
            if let Err(err) = player.set_metadata(metadata_of(&metadata)).await {
                log::warn!("no se pudieron actualizar los metadatos MPRIS: {err}");
            }
            last_metadata = metadata;
        }
    }
}
