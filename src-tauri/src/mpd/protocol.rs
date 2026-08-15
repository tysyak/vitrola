//! Parsing puro del protocolo de texto de MPD — sin I/O, sin `TcpStream`.
//! Todo lo que toca la red vive en `mpd::client`; este archivo solo sabe
//! convertir las líneas que ya llegaron (o que hay que mandar) desde/hacia
//! los tipos que usa el resto de la app. Eso lo hace testeable con
//! fixtures de texto, sin levantar un servidor MPD real.

use crate::error::MpdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MpdPlayState {
    Play,
    Pause,
    Stop,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MpdStatus {
    pub state: MpdPlayState,
    /// `None` si MPD reporta `volume: -1` (sin mezclador de software).
    pub volume: Option<u8>,
    pub repeat: bool,
    pub random: bool,
    pub single: bool,
    pub consume: bool,
    pub playlist_length: u32,
    pub song_id: Option<u32>,
    pub elapsed: Option<f64>,
    pub duration: Option<f64>,
    pub bitrate: Option<u32>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MpdSong {
    /// Presente en entradas de la cola (`playlistinfo`), ausente en
    /// resultados crudos de `search`.
    pub id: Option<u32>,
    pub pos: Option<u32>,
    /// URI relativo al `music_directory` de MPD — lo que hace falta para
    /// `add`/`addid`, siempre presente.
    pub file: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<f64>,
    /// Se deja como texto: MPD admite valores tipo "3/12".
    pub track: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MpdAlbumSummary {
    pub title: String,
    /// Ordenados alfabéticamente; más de uno cuando el álbum tiene pistas
    /// acreditadas a distintos artistas (compilación, colaboraciones) —
    /// mismo criterio que `list_albums_with_details` del lado local.
    pub artist_names: Vec<String>,
    pub song_count: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MpdArtistSummary {
    pub name: String,
    pub song_count: u32,
}

fn get<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Valida el saludo inicial (`OK MPD <versión>`) y devuelve la versión.
pub(crate) fn parse_greeting(line: &str) -> Result<String, MpdError> {
    line.strip_prefix("OK MPD ")
        .map(|version| version.trim().to_string())
        .ok_or_else(|| MpdError::Protocol(line.to_string()))
}

/// Interpreta la línea final de una respuesta: `OK` (éxito, sin datos
/// adicionales), o `ACK [...] {comando} mensaje` (error). Un `ACK` cuyo
/// comando entre llaves es `password` se distingue como `AuthFailed`; el
/// resto de los `ACK` se agrupan como `Protocol` genérico — MPD no define
/// un catálogo estable de mensajes de error para parsear más fino que eso.
pub(crate) fn parse_response_terminator(line: &str) -> Result<(), MpdError> {
    if line == "OK" {
        return Ok(());
    }
    if line.starts_with("ACK ") {
        if line.contains("{password}") {
            return Err(MpdError::AuthFailed);
        }
        return Err(MpdError::Protocol(line.to_string()));
    }
    Err(MpdError::Protocol(line.to_string()))
}

/// Divide un bloque de respuesta (ya sin su línea terminadora `OK`/`ACK`)
/// en pares `clave: valor`, una línea por par.
pub(crate) fn parse_key_value_block(body: &str) -> Vec<(String, String)> {
    body.lines()
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.split_once(": ").map(|(k, v)| (k.to_string(), v.to_string())))
        .collect()
}

pub(crate) fn parse_status(body: &str) -> Result<MpdStatus, MpdError> {
    let pairs = parse_key_value_block(body);
    let state = match get(&pairs, "state") {
        Some("play") => MpdPlayState::Play,
        Some("pause") => MpdPlayState::Pause,
        Some("stop") | None => MpdPlayState::Stop,
        Some(other) => return Err(MpdError::Protocol(format!("estado desconocido: {other}"))),
    };
    let volume = get(&pairs, "volume")
        .and_then(|v| v.parse::<i32>().ok())
        .and_then(|v| u8::try_from(v).ok());

    Ok(MpdStatus {
        state,
        volume,
        repeat: get(&pairs, "repeat") == Some("1"),
        random: get(&pairs, "random") == Some("1"),
        single: get(&pairs, "single") == Some("1"),
        consume: get(&pairs, "consume") == Some("1"),
        playlist_length: get(&pairs, "playlistlength").and_then(|v| v.parse().ok()).unwrap_or(0),
        song_id: get(&pairs, "songid").and_then(|v| v.parse().ok()),
        elapsed: get(&pairs, "elapsed").and_then(|v| v.parse().ok()),
        duration: get(&pairs, "duration").and_then(|v| v.parse().ok()),
        bitrate: get(&pairs, "bitrate").and_then(|v| v.parse().ok()),
    })
}

pub(crate) fn parse_song_block(pairs: &[(String, String)]) -> MpdSong {
    MpdSong {
        id: get(pairs, "Id").and_then(|v| v.parse().ok()),
        pos: get(pairs, "Pos").and_then(|v| v.parse().ok()),
        file: get(pairs, "file").unwrap_or_default().to_string(),
        title: get(pairs, "Title").map(str::to_string),
        artist: get(pairs, "Artist").map(str::to_string),
        album: get(pairs, "Album").map(str::to_string),
        duration: get(pairs, "duration").and_then(|v| v.parse().ok()),
        track: get(pairs, "Track").map(str::to_string),
    }
}

/// Respuesta de `currentsong` — vacía si no hay nada cargado.
pub(crate) fn parse_current_song(body: &str) -> Option<MpdSong> {
    if body.trim().is_empty() {
        return None;
    }
    Some(parse_song_block(&parse_key_value_block(body)))
}

/// Respuesta de `playlistinfo`/`search` — varios bloques concatenados, cada
/// uno arrancando en una línea `file:`.
pub(crate) fn parse_song_list(body: &str) -> Vec<MpdSong> {
    let pairs = parse_key_value_block(body);
    let mut songs = Vec::new();
    let mut current: Vec<(String, String)> = Vec::new();
    for pair in pairs {
        if pair.0 == "file" && !current.is_empty() {
            songs.push(parse_song_block(&current));
            current.clear();
        }
        current.push(pair);
    }
    if !current.is_empty() {
        songs.push(parse_song_block(&current));
    }
    songs
}

/// Respuesta de `addid` (`Id: <n>`), usada para conocer el id de cola de lo
/// recién agregado.
pub(crate) fn parse_addid_response(body: &str) -> Result<u32, MpdError> {
    parse_key_value_block(body)
        .into_iter()
        .find(|(k, _)| k == "Id")
        .and_then(|(_, v)| v.parse().ok())
        .ok_or_else(|| MpdError::Protocol(format!("respuesta de addid sin Id válido: {body}")))
}

/// Respuesta de un `idle` que efectivamente detectó cambios — una línea
/// `changed: <subsistema>` por cada uno. Vacía si el `idle` fue
/// interrumpido con `noidle` sin que hubiera nada pendiente.
pub(crate) fn parse_idle_changed(body: &str) -> Vec<String> {
    parse_key_value_block(body)
        .into_iter()
        .filter(|(k, _)| k == "changed")
        .map(|(_, v)| v)
        .collect()
}

/// Respuesta de `list <value_field> group <group_field>` (p. ej. `list
/// album group artist`): MPD imprime la línea de `group_field` **una sola
/// vez por grupo**, seguida de todas las líneas de `value_field` que le
/// pertenecen — no repite el grupo en cada línea. Por eso hay que
/// arrastrar "el último grupo visto" en vez de esperar pares 1 a 1.
pub(crate) fn parse_grouped_list(body: &str, group_field: &str, value_field: &str) -> Vec<(Option<String>, String)> {
    let mut result = Vec::new();
    let mut current_group: Option<String> = None;
    for (key, value) in parse_key_value_block(body) {
        if key == group_field {
            current_group = Some(value);
        } else if key == value_field {
            result.push((current_group.clone(), value));
        }
    }
    result
}

/// Respuesta de `count group <field>`: bloques repetidos `<field>:
/// <valor>\nsongs: <n>\nplaytime: <t>\n`. Devuelve pares `(valor, n)`,
/// ignorando `playtime` (no se usa).
pub(crate) fn parse_counts(body: &str, field: &str) -> Vec<(String, u32)> {
    let mut result = Vec::new();
    let mut current: Option<String> = None;
    for (key, value) in parse_key_value_block(body) {
        if key == field {
            current = Some(value);
        } else if key == "songs" {
            if let (Some(name), Ok(n)) = (&current, value.parse()) {
                result.push((name.clone(), n));
            }
        }
    }
    result
}

/// Los argumentos de comando de MPD con espacios/comillas van entre
/// comillas dobles, con `\` y `"` escapados. Comillar siempre (aunque no
/// haga falta) es más simple que decidir caso por caso y sigue siendo
/// válido para MPD.
pub(crate) fn quote_arg(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_greeting_extracts_version() {
        assert_eq!(parse_greeting("OK MPD 0.23.5").unwrap(), "0.23.5");
    }

    #[test]
    fn parse_greeting_rejects_garbage() {
        assert!(matches!(parse_greeting("not a greeting"), Err(MpdError::Protocol(_))));
    }

    #[test]
    fn parse_response_terminator_accepts_ok() {
        assert!(parse_response_terminator("OK").is_ok());
    }

    #[test]
    fn parse_response_terminator_maps_password_ack_to_auth_failed() {
        let line = "ACK [3@0] {password} incorrect password";
        assert!(matches!(parse_response_terminator(line), Err(MpdError::AuthFailed)));
    }

    #[test]
    fn parse_response_terminator_maps_other_ack_to_protocol() {
        let line = "ACK [2@0] {play} song doesn't exist";
        assert!(matches!(parse_response_terminator(line), Err(MpdError::Protocol(_))));
    }

    #[test]
    fn parse_status_reads_a_playing_status_block() {
        let body = "volume: 80\n\
                     repeat: 1\n\
                     random: 0\n\
                     single: 0\n\
                     consume: 0\n\
                     playlist: 3\n\
                     playlistlength: 5\n\
                     state: play\n\
                     songid: 12\n\
                     elapsed: 30.123\n\
                     duration: 180.500\n\
                     bitrate: 320\n";
        let status = parse_status(body).unwrap();
        assert_eq!(status.state, MpdPlayState::Play);
        assert_eq!(status.volume, Some(80));
        assert!(status.repeat);
        assert!(!status.random);
        assert_eq!(status.playlist_length, 5);
        assert_eq!(status.song_id, Some(12));
        assert_eq!(status.elapsed, Some(30.123));
        assert_eq!(status.duration, Some(180.5));
        assert_eq!(status.bitrate, Some(320));
    }

    #[test]
    fn parse_status_reads_a_stopped_status_block_with_missing_optionals() {
        let body = "volume: -1\nrepeat: 0\nrandom: 0\nsingle: 0\nconsume: 0\nplaylistlength: 0\nstate: stop\n";
        let status = parse_status(body).unwrap();
        assert_eq!(status.state, MpdPlayState::Stop);
        assert_eq!(status.volume, None);
        assert_eq!(status.song_id, None);
        assert_eq!(status.elapsed, None);
        assert_eq!(status.duration, None);
        assert_eq!(status.bitrate, None);
    }

    #[test]
    fn parse_current_song_returns_none_when_empty() {
        assert!(parse_current_song("").is_none());
    }

    #[test]
    fn parse_current_song_parses_a_single_song_block() {
        let body = "file: Music/Artist/Album/01 - Song.flac\n\
                     Title: Song Title\n\
                     Artist: Some Artist\n\
                     Album: Some Album\n\
                     Track: 1\n\
                     duration: 245.000\n\
                     Pos: 0\n\
                     Id: 1\n";
        let song = parse_current_song(body).unwrap();
        assert_eq!(song.file, "Music/Artist/Album/01 - Song.flac");
        assert_eq!(song.title.as_deref(), Some("Song Title"));
        assert_eq!(song.artist.as_deref(), Some("Some Artist"));
        assert_eq!(song.id, Some(1));
        assert_eq!(song.pos, Some(0));
    }

    #[test]
    fn parse_song_list_splits_multiple_songs_with_missing_optional_tags() {
        let body = "file: a.flac\nTitle: A\nArtist: X\nAlbum: Al\nTrack: 1\nPos: 0\nId: 1\n\
                     file: b.flac\nTitle: B\nArtist: X\nPos: 1\nId: 2\n\
                     file: c.flac\nTitle: C\nArtist: X\nAlbum: Al\nPos: 2\nId: 3\n";
        let songs = parse_song_list(body);
        assert_eq!(songs.len(), 3);
        assert_eq!(songs[0].file, "a.flac");
        assert_eq!(songs[1].album, None);
        assert_eq!(songs[1].track, None);
        assert_eq!(songs[2].file, "c.flac");
    }

    #[test]
    fn parse_addid_response_reads_the_new_queue_id() {
        assert_eq!(parse_addid_response("Id: 42\n").unwrap(), 42);
    }

    #[test]
    fn parse_addid_response_rejects_a_body_without_id() {
        assert!(matches!(parse_addid_response(""), Err(MpdError::Protocol(_))));
    }

    #[test]
    fn parse_idle_changed_collects_every_changed_subsystem() {
        let changed = parse_idle_changed("changed: player\nchanged: mixer\n");
        assert_eq!(changed, vec!["player".to_string(), "mixer".to_string()]);
    }

    #[test]
    fn parse_idle_changed_is_empty_when_nothing_changed() {
        assert!(parse_idle_changed("").is_empty());
    }

    #[test]
    fn parse_grouped_list_pairs_each_value_with_the_last_group_seen() {
        // Respuesta real de `list album group artist` con dos álbumes para
        // el mismo artista seguidos de un segundo artista.
        let body = "Artist: ArtistaA\nAlbum: AlbumDos\nAlbum: AlbumUno\nArtist: ArtistaB\nAlbum: AlbumTres\n";
        let pairs = parse_grouped_list(body, "Artist", "Album");
        assert_eq!(
            pairs,
            vec![
                (Some("ArtistaA".to_string()), "AlbumDos".to_string()),
                (Some("ArtistaA".to_string()), "AlbumUno".to_string()),
                (Some("ArtistaB".to_string()), "AlbumTres".to_string()),
            ]
        );
    }

    #[test]
    fn parse_grouped_list_is_empty_for_an_empty_body() {
        assert!(parse_grouped_list("", "Artist", "Album").is_empty());
    }

    #[test]
    fn parse_counts_reads_songs_per_group_ignoring_playtime() {
        // Respuesta real de `count group album`.
        let body = "Album: AlbumDos\nsongs: 1\nplaytime: 1\nAlbum: AlbumTres\nsongs: 1\nplaytime: 1\nAlbum: AlbumUno\nsongs: 1\nplaytime: 1\n";
        let counts = parse_counts(body, "Album");
        assert_eq!(
            counts,
            vec![
                ("AlbumDos".to_string(), 1),
                ("AlbumTres".to_string(), 1),
                ("AlbumUno".to_string(), 1),
            ]
        );
    }

    #[test]
    fn parse_counts_handles_multi_song_groups() {
        // Respuesta real de `count group artist` (ArtistaA tiene 2 pistas).
        let body = "Artist: ArtistaA\nsongs: 2\nplaytime: 2\nArtist: ArtistaB\nsongs: 1\nplaytime: 1\n";
        assert_eq!(
            parse_counts(body, "Artist"),
            vec![("ArtistaA".to_string(), 2), ("ArtistaB".to_string(), 1)]
        );
    }

    #[test]
    fn quote_arg_escapes_backslashes_and_quotes() {
        assert_eq!(quote_arg(r#"a "quoted" \ value"#), r#""a \"quoted\" \\ value""#);
    }

    #[test]
    fn quote_arg_wraps_plain_values_too() {
        assert_eq!(quote_arg("simple"), "\"simple\"");
    }
}
