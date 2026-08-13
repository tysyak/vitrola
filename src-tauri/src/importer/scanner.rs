use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lofty::prelude::*;
use rusqlite::Connection;
use serde::Serialize;
use walkdir::WalkDir;

use crate::db::models::NewTrack;
use crate::db::queries;
use crate::error::{DbError, ImporterError};

use super::cover::{cache_embedded_cover, embedded_picture, find_cover};
use super::hasher::hash_file;

const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "wav", "aiff", "aif", "alac", "m4a", "mp3", "ogg", "opus", "aac", "dsf", "dff",
];

/// Resultado de escanear un único archivo de audio, ya con la estrategia
/// de fallback (metadatos internos -> nombre de carpeta) resuelta.
#[derive(Debug, Clone)]
pub struct ScannedTrack {
    pub file_path: PathBuf,
    pub file_hash: String,
    pub format: String,
    pub title: String,
    pub artist_names: Vec<String>,
    pub album_title: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<u32>,
    pub duration_seconds: Option<u32>,
    pub cover_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ImportSummary {
    pub tracks_scanned: usize,
}

/// Progreso de un escaneo en curso, para poder pintar una barra de
/// progreso real (no indeterminada) incluso en bibliotecas extensas.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub current_file: String,
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|s| s.starts_with('.'))
}

/// Infiere Artista/Álbum desde la jerarquía `Artista/Álbum/Pista` cuando
/// los metadatos internos del archivo vienen vacíos.
fn infer_from_path(path: &Path) -> (Option<String>, Option<String>) {
    let album_dir = path.parent();
    let artist_dir = album_dir.and_then(Path::parent);
    let album = album_dir
        .and_then(|d| d.file_name())
        .and_then(|n| n.to_str())
        .map(String::from);
    let artist = artist_dir
        .and_then(|d| d.file_name())
        .and_then(|n| n.to_str())
        .map(String::from);
    (artist, album)
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty())
}

fn scan_file(
    path: &Path,
    cover_cache: &mut HashMap<PathBuf, PathBuf>,
) -> Result<ScannedTrack, ImporterError> {
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let file_hash = hash_file(path)?;

    // Metadatos internos vía lofty; si el archivo no se puede parsear (o el
    // formato no trae tags), se sigue con la ruta de fallback en vez de
    // fallar toda la importación por un único archivo problemático.
    let tagged_file = lofty::read_from_path(path).ok();
    let tag = tagged_file
        .as_ref()
        .and_then(|f| f.primary_tag().or_else(|| f.first_tag()));

    let (folder_artist, folder_album) = infer_from_path(path);
    let filename_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Desconocido")
        .to_string();

    let title = non_empty(tag.and_then(|t| t.title().map(|c| c.into_owned())))
        .unwrap_or(filename_title);
    let artist = non_empty(tag.and_then(|t| t.artist().map(|c| c.into_owned()))).or(folder_artist);
    let album = non_empty(tag.and_then(|t| t.album().map(|c| c.into_owned()))).or(folder_album);
    let genre = non_empty(tag.and_then(|t| t.genre().map(|c| c.into_owned())));
    let track_number = tag.and_then(|t| t.track());
    let duration_seconds = tagged_file
        .as_ref()
        .map(|f| f.properties().duration().as_secs() as u32);

    // Resolución de portada: primero un `cover.{jpg,png}` junto a los
    // archivos de audio; si no hay, la primera portada embebida que
    // aparezca entre las pistas de este álbum. A diferencia del sibling
    // file, un fallo (esta pista concreta sin portada embebida) no se
    // cachea como definitivo: la próxima pista del mismo directorio vuelve
    // a intentarlo, hasta encontrar una o agotar el álbum — así "buscar en
    // todas las canciones del álbum" no depende de qué pista se escanea
    // primero.
    let cover_path = match path.parent() {
        Some(dir) => match cover_cache.get(dir) {
            Some(cached) => Some(cached.clone()),
            None => {
                let resolved = find_cover(dir).or_else(|| {
                    tag.and_then(embedded_picture)
                        .and_then(|(data, mime)| cache_embedded_cover(&data, &mime).ok())
                });
                if let Some(path) = &resolved {
                    cover_cache.insert(dir.to_path_buf(), path.clone());
                }
                resolved
            }
        },
        None => None,
    };

    Ok(ScannedTrack {
        file_path: path.to_path_buf(),
        file_hash,
        format,
        title,
        artist_names: artist.map(|a| vec![a]).unwrap_or_default(),
        album_title: album,
        genre,
        track_number,
        duration_seconds,
        cover_path,
    })
}

/// Cuenta cuántos archivos de audio hay bajo `root` sin leer su contenido
/// (solo extensión + `is_file`): un recorrido barato, usado para poder dar
/// un total real a la barra de progreso antes de arrancar el escaneo
/// pesado (hashing + lectura de tags).
pub fn count_audio_files(root: &Path) -> Result<usize, ImporterError> {
    if !root.is_dir() {
        return Err(ImporterError::InvalidRoot);
    }

    let count = WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_hidden(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_audio_file(e.path()))
        .count();

    Ok(count)
}

/// Recorre `root` recursivamente y escanea cada archivo de audio
/// encontrado, invocando `on_progress` después de cada uno (éxito o
/// fallo) con el conteo acumulado y el nombre del archivo recién
/// procesado, para poder mostrar tanto una barra de progreso real como
/// qué se está añadiendo en cada momento. No falla la importación
/// completa por un solo archivo malo: los errores de E/S al abrir un
/// archivo puntual se registran y se continúa con el resto (solo `root`
/// inválido es fatal).
pub fn scan_library_with_progress<F>(
    root: &Path,
    mut on_progress: F,
) -> Result<Vec<ScannedTrack>, ImporterError>
where
    F: FnMut(ScanProgress),
{
    let total = count_audio_files(root)?;

    let mut cover_cache = HashMap::new();
    let mut tracks = Vec::new();
    let mut scanned = 0usize;

    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_hidden(e))
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if entry.file_type().is_file() && is_audio_file(path) {
            match scan_file(path, &mut cover_cache) {
                Ok(track) => tracks.push(track),
                Err(err) => log::warn!("no se pudo escanear {}: {err}", path.display()),
            }

            scanned += 1;
            on_progress(ScanProgress {
                scanned,
                total,
                current_file: path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string(),
            });
        }
    }

    Ok(tracks)
}

/// Conveniencia sin reporte de progreso (tests, scripts).
pub fn scan_library(root: &Path) -> Result<Vec<ScannedTrack>, ImporterError> {
    scan_library_with_progress(root, |_| {})
}

/// Inserta pistas ya escaneadas (ver [`scan_library`]) en una única
/// transacción SQLite (batch insert) para que importar una biblioteca
/// grande sea rápido. Separado de `scan_library` a propósito: el escaneo
/// (I/O + hashing de potencialmente miles de archivos) es lo que debe
/// correr en un hilo aparte del de IPC de Tauri; esta parte, ya con todo
/// en memoria, es rápida y puede quedarse en el comando.
pub fn insert_scanned_tracks(
    conn: &mut Connection,
    scanned: &[ScannedTrack],
) -> Result<ImportSummary, ImporterError> {
    let tx = conn.transaction().map_err(DbError::from)?;
    for track in scanned {
        let artist_ids: Vec<i64> = track
            .artist_names
            .iter()
            .map(|name| queries::get_or_create_artist(&tx, name))
            .collect::<Result<_, _>>()?;

        let genre_id = match &track.genre {
            Some(g) => Some(queries::get_or_create_genre(&tx, g)?),
            None => None,
        };

        let album_id = match &track.album_title {
            Some(title) => Some(queries::get_or_create_album(
                &tx,
                title,
                artist_ids.first().copied(),
            )?),
            None => None,
        };

        if let (Some(album_id), Some(cover)) = (album_id, &track.cover_path) {
            queries::set_album_cover_if_missing(&tx, album_id, &cover.to_string_lossy())?;
        }

        let new_track = NewTrack {
            file_path: track.file_path.to_string_lossy().to_string(),
            file_hash: track.file_hash.clone(),
            format: track.format.clone(),
            title: track.title.clone(),
            album_id,
            genre_id,
            track_number: track.track_number.map(|n| n as i32),
            duration_seconds: track.duration_seconds.map(|n| n as i32),
        };
        let track_id = queries::upsert_track(&tx, &new_track)?;

        for (i, artist_id) in artist_ids.iter().enumerate() {
            queries::link_track_artist(&tx, track_id, *artist_id, i == 0)?;
        }
    }
    tx.commit().map_err(DbError::from)?;

    Ok(ImportSummary {
        tracks_scanned: scanned.len(),
    })
}

/// Conveniencia que encadena [`scan_library`] + [`insert_scanned_tracks`]
/// para usos síncronos (tests, scripts). El comando Tauri de importación
/// llama a cada mitad por separado para poder correr el escaneo en un
/// hilo aparte sin retener el lock de la conexión mientras tanto.
pub fn import_library(conn: &mut Connection, root: &Path) -> Result<ImportSummary, ImporterError> {
    let scanned = scan_library(root)?;
    insert_scanned_tracks(conn, &scanned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_in_memory;

    /// Construye un árbol `Artista/Álbum/01 - Pista.flac` + `cover.jpg`.
    /// El contenido no es un FLAC real (lofty no podrá leer tags), lo que
    /// ejercita justo la ruta de fallback a nombres de carpeta.
    fn build_fixture_tree(root: &Path) {
        let album_dir = root.join("Pink Floyd").join("The Wall");
        std::fs::create_dir_all(&album_dir).unwrap();
        std::fs::write(album_dir.join("01 - En el ladrillo.flac"), b"not-a-real-flac").unwrap();
        std::fs::write(album_dir.join("cover.jpg"), b"fake-cover").unwrap();
        // Un archivo no-audio en medio no debe interferir con el escaneo.
        std::fs::write(album_dir.join("notas.txt"), b"esto no es audio").unwrap();
    }

    /// Árbol con varias pistas, para poder observar el progreso incremental
    /// (una sola pista no distingue "a mitad de camino" de "terminado").
    fn build_multi_track_fixture(root: &Path) -> usize {
        let album_dir = root.join("Varios").join("Compilado");
        std::fs::create_dir_all(&album_dir).unwrap();
        let track_count = 5;
        for i in 1..=track_count {
            std::fs::write(album_dir.join(format!("{i:02} - Pista.flac")), b"not-a-real-flac")
                .unwrap();
        }
        std::fs::write(album_dir.join("notas.txt"), b"esto no es audio").unwrap();
        track_count
    }

    #[test]
    fn count_audio_files_ignores_non_audio_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let expected = build_multi_track_fixture(dir.path());
        assert_eq!(count_audio_files(dir.path()).unwrap(), expected);
    }

    #[test]
    fn count_audio_files_rejects_non_directory_root() {
        let err = count_audio_files(Path::new("/no/existe")).unwrap_err();
        assert!(matches!(err, ImporterError::InvalidRoot));
    }

    #[test]
    fn scan_library_with_progress_reports_one_call_per_file_with_a_stable_total() {
        let dir = tempfile::tempdir().unwrap();
        let expected = build_multi_track_fixture(dir.path());

        let mut updates: Vec<ScanProgress> = Vec::new();
        let tracks =
            scan_library_with_progress(dir.path(), |progress| updates.push(progress)).unwrap();

        assert_eq!(tracks.len(), expected);
        assert_eq!(updates.len(), expected, "una llamada de progreso por archivo");

        // El total no cambia entre llamadas y el conteo avanza de 1 en 1
        // hasta llegar exactamente al total.
        for (i, update) in updates.iter().enumerate() {
            assert_eq!(update.total, expected);
            assert_eq!(update.scanned, i + 1);
            assert!(!update.current_file.is_empty());
        }
        assert_eq!(updates.last().unwrap().scanned, updates.last().unwrap().total);
    }

    /// Sin `cover.jpg` junto a los archivos, pero con una portada embebida
    /// en los metadatos de la única pista del álbum: debe extraerla y
    /// cachearla en disco en vez de dejar el álbum sin portada.
    #[test]
    fn scan_library_falls_back_to_embedded_picture_when_no_cover_file_exists() {
        use crate::tagging::lofty_io::{write_tags, TagSnapshot};
        use lofty::picture::MimeType;

        let dir = tempfile::tempdir().unwrap();
        let album_dir = dir.path().join("Daft Punk").join("Discovery");
        std::fs::create_dir_all(&album_dir).unwrap();
        let track_path = album_dir.join("01 - One More Time.wav");
        crate::test_support::write_test_wav(&track_path, 44_100, 4_410);

        let picture_bytes = b"fake-embedded-cover-bytes".to_vec();
        write_tags(
            &track_path,
            &TagSnapshot {
                picture: Some((picture_bytes.clone(), MimeType::Png)),
                ..Default::default()
            },
        )
        .unwrap();

        let tracks = scan_library(dir.path()).unwrap();
        assert_eq!(tracks.len(), 1);

        let cover_path = tracks[0]
            .cover_path
            .clone()
            .expect("se esperaba una portada extraída de los metadatos");
        assert_eq!(std::fs::read(&cover_path).unwrap(), picture_bytes);
    }

    /// Dos pistas del mismo álbum: una sin portada embebida, otra sí.
    /// `WalkDir` no garantiza el orden de escaneo dentro de un directorio,
    /// así que la aserción no depende de cuál se procese primero — solo de
    /// que el álbum termine con la portada resuelta de todos modos. La
    /// lógica anterior cacheaba `None` apenas la primera pista escaneada no
    /// traía portada, dejando el álbum entero sin portada aunque la otra
    /// pista sí tuviera una real.
    #[test]
    fn scan_library_checks_every_track_of_the_album_before_giving_up() {
        use crate::tagging::lofty_io::{write_tags, TagSnapshot};
        use lofty::picture::MimeType;

        let dir = tempfile::tempdir().unwrap();
        let album_dir = dir.path().join("Varios").join("Sin Portada Suelta");
        std::fs::create_dir_all(&album_dir).unwrap();

        let without_picture = album_dir.join("01 - Sin portada.wav");
        crate::test_support::write_test_wav(&without_picture, 44_100, 4_410);

        let with_picture = album_dir.join("02 - Con portada.wav");
        crate::test_support::write_test_wav(&with_picture, 44_100, 4_410);
        let picture_bytes = b"segunda-pista-si-tiene".to_vec();
        write_tags(
            &with_picture,
            &TagSnapshot {
                picture: Some((picture_bytes.clone(), MimeType::Jpeg)),
                ..Default::default()
            },
        )
        .unwrap();

        let tracks = scan_library(dir.path()).unwrap();
        assert_eq!(tracks.len(), 2);

        let covers: Vec<_> = tracks.iter().filter_map(|t| t.cover_path.clone()).collect();
        assert!(!covers.is_empty(), "el álbum debería tener una portada resuelta");
        for cover in &covers {
            assert_eq!(std::fs::read(cover).unwrap(), picture_bytes);
        }
    }

    #[test]
    fn scan_library_rejects_non_directory_root() {
        let err = scan_library(Path::new("/no/existe")).unwrap_err();
        assert!(matches!(err, ImporterError::InvalidRoot));
    }

    #[test]
    fn scan_library_infers_artist_and_album_from_folders_when_tags_are_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        build_fixture_tree(dir.path());

        let tracks = scan_library(dir.path()).unwrap();
        assert_eq!(tracks.len(), 1);

        let track = &tracks[0];
        assert_eq!(track.artist_names, vec!["Pink Floyd".to_string()]);
        assert_eq!(track.album_title, Some("The Wall".to_string()));
        assert_eq!(track.title, "01 - En el ladrillo");
        assert!(track.cover_path.is_some());
        assert!(!track.file_hash.is_empty());
    }

    #[test]
    fn import_library_batch_inserts_into_the_database() {
        let dir = tempfile::tempdir().unwrap();
        build_fixture_tree(dir.path());

        let mut conn = open_in_memory().unwrap();
        let summary = import_library(&mut conn, dir.path()).unwrap();
        assert_eq!(summary.tracks_scanned, 1);

        let artists = queries::list_artists(&conn).unwrap();
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].name, "Pink Floyd");

        let albums = queries::list_albums(&conn).unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "The Wall");
        assert!(albums[0].cover_art_path.is_some());

        let tracks = queries::list_tracks(&conn).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].album_id, Some(albums[0].id));
    }

    #[test]
    fn reimporting_the_same_tree_does_not_duplicate_rows() {
        let dir = tempfile::tempdir().unwrap();
        build_fixture_tree(dir.path());

        let mut conn = open_in_memory().unwrap();
        import_library(&mut conn, dir.path()).unwrap();
        import_library(&mut conn, dir.path()).unwrap();

        assert_eq!(queries::list_artists(&conn).unwrap().len(), 1);
        assert_eq!(queries::list_albums(&conn).unwrap().len(), 1);
        assert_eq!(queries::list_tracks(&conn).unwrap().len(), 1);
    }
}
