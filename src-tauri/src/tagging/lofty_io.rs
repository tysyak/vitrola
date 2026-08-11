use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::tag::Tag;

use crate::error::TaggingError;

/// Instantánea de los tags relevantes de un archivo, capturada para poder
/// reinyectarlos en otro archivo (p. ej. el destino transcodificado a MP3
/// del FLAC original) sin mantener el `TaggedFile` original abierto.
#[derive(Debug, Clone, Default)]
pub struct TagSnapshot {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub picture: Option<(Vec<u8>, MimeType)>,
}

pub fn read_tags(path: &Path) -> Result<TagSnapshot, TaggingError> {
    let tagged_file =
        lofty::read_from_path(path).map_err(|e| TaggingError::Lofty(e.to_string()))?;
    let Some(tag) = tagged_file.primary_tag().or_else(|| tagged_file.first_tag()) else {
        return Ok(TagSnapshot::default());
    };

    let picture = tag
        .pictures()
        .first()
        .map(|p| (p.data().to_vec(), p.mime_type().cloned().unwrap_or(MimeType::Jpeg)));

    Ok(TagSnapshot {
        title: tag.title().map(|c| c.into_owned()),
        artist: tag.artist().map(|c| c.into_owned()),
        album: tag.album().map(|c| c.into_owned()),
        genre: tag.genre().map(|c| c.into_owned()),
        track: tag.track(),
        year: tag.year(),
        picture,
    })
}

/// Escribe `snapshot` en `path` usando el tipo de tag primario que ese
/// formato de contenedor soporta (ID3v2 para MP3, Vorbis Comment para
/// FLAC/OGG, etc.) — se pregunta al propio archivo destino cuál es, en vez
/// de asumir uno fijo.
pub fn write_tags(path: &Path, snapshot: &TagSnapshot) -> Result<(), TaggingError> {
    let tagged_file =
        lofty::read_from_path(path).map_err(|e| TaggingError::Lofty(e.to_string()))?;
    let mut tag = Tag::new(tagged_file.primary_tag_type());

    if let Some(v) = &snapshot.title {
        tag.set_title(v.clone());
    }
    if let Some(v) = &snapshot.artist {
        tag.set_artist(v.clone());
    }
    if let Some(v) = &snapshot.album {
        tag.set_album(v.clone());
    }
    if let Some(v) = &snapshot.genre {
        tag.set_genre(v.clone());
    }
    if let Some(v) = snapshot.track {
        tag.set_track(v);
    }
    if let Some(v) = snapshot.year {
        tag.set_year(v);
    }
    if let Some((data, mime)) = &snapshot.picture {
        tag.push_picture(Picture::new_unchecked(
            PictureType::CoverFront,
            Some(mime.clone()),
            None,
            data.clone(),
        ));
    }

    tag.save_to_path(path, WriteOptions::default())
        .map_err(|e| TaggingError::Lofty(e.to_string()))
}

/// Integridad de Tags (módulo 3): copia los tags + portada del archivo
/// original al archivo comprimido de destino tras la transcodificación.
pub fn copy_tags(src: &Path, dest: &Path) -> Result<(), TaggingError> {
    let snapshot = read_tags(src)?;
    write_tags(dest, &snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::write_test_wav;

    #[test]
    fn write_then_read_round_trips_basic_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("track.wav");
        write_test_wav(&path, 44_100, 4_410);

        let snapshot = TagSnapshot {
            title: Some("Otro ladrillo en la pared".to_string()),
            artist: Some("Pink Floyd".to_string()),
            album: Some("The Wall".to_string()),
            genre: Some("Rock progresivo".to_string()),
            track: Some(3),
            year: Some(1979),
            picture: Some((vec![0xFF, 0xD8, 0xFF, 0xE0], MimeType::Jpeg)),
        };
        write_tags(&path, &snapshot).unwrap();

        let read_back = read_tags(&path).unwrap();
        assert_eq!(read_back.title, snapshot.title);
        assert_eq!(read_back.artist, snapshot.artist);
        assert_eq!(read_back.album, snapshot.album);
        assert_eq!(read_back.track, snapshot.track);
        assert_eq!(read_back.year, snapshot.year);
        assert!(read_back.picture.is_some());
    }

    #[test]
    fn reading_tags_from_a_file_without_any_tag_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sin_tags.wav");
        write_test_wav(&path, 44_100, 1_000);

        let snapshot = read_tags(&path).unwrap();
        assert_eq!(snapshot.title, None);
        assert_eq!(snapshot.artist, None);
    }

    #[test]
    fn copy_tags_transfers_metadata_between_two_files() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("origen.wav");
        let dest = dir.path().join("destino.wav");
        write_test_wav(&src, 44_100, 4_410);
        write_test_wav(&dest, 44_100, 4_410);

        write_tags(
            &src,
            &TagSnapshot {
                title: Some("Título original".to_string()),
                artist: Some("Artista original".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        copy_tags(&src, &dest).unwrap();

        let dest_tags = read_tags(&dest).unwrap();
        assert_eq!(dest_tags.title, Some("Título original".to_string()));
        assert_eq!(dest_tags.artist, Some("Artista original".to_string()));
    }

    #[test]
    fn reading_tags_from_a_missing_file_is_a_tagging_error_not_a_panic() {
        let missing = Path::new("/no/existe/archivo.mp3");
        assert!(read_tags(missing).is_err());
    }
}
