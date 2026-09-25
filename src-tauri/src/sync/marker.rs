//! Marcador de identidad de dispositivo, independiente del transporte
//! (module 2): un id opaco escrito como archivo en la raíz de
//! `target_dir`. Ni MTP ni ADB necesitan saber nada del otro — cada uno
//! escribe/lee ese archivo con sus propias `push_file`/`pull_file`; lo que
//! importa es que el contenido es el mismo sin importar qué transporte lo
//! escribió o lo leyó, así que sirve para reconocer "es este dispositivo
//! registrado" sin depender de comparar seriales de MTP contra los de ADB
//! (que no tienen por qué coincidir en formato).

/// El nombre **no empieza con punto**, aunque un archivo oculto sería lo
/// natural para algo que el usuario no tiene por qué ver. El motivo es
/// que Android rechaza por MTP la creación de cualquier archivo cuyo
/// nombre empiece con punto: medido contra un Ulefone Armor 28 Ultra, los
/// tres intentos de escribir `.vitrola-device` fallan con `PTP General
/// Error` (2002) sin importar el tipo de archivo declarado, y los mismos
/// datos con un nombre visible entran sin problema. Como ADB sí puede
/// escribirlo (va directo al sistema de archivos), un nombre oculto
/// dejaba el alta por MTP rota mientras la de ADB funcionaba — y el punto
/// de este marcador es justamente que los dos transportes lean lo mismo.
///
/// La extensión `.txt` no es decorativa: hace que el escaneo de "adoptar
/// música existente" lo descarte por sí solo, tanto por
/// `mtp::is_audio_filetype` como por `adb::is_audio_extension`, en vez de
/// ofrecerlo como una canción huérfana.
pub const MARKER_FILE_NAME: &str = "vitrola-device.txt";

pub fn marker_path(target_dir: &str) -> String {
    format!("{}/{MARKER_FILE_NAME}", target_dir.trim_end_matches('/'))
}

/// Id opaco, sin relación con ningún serial de transporte. El contador
/// evita colisiones si se genera más de un marcador en la misma ejecución
/// dentro de la resolución del reloj del sistema.
pub fn generate_marker_id() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let seed = format!("{:?}-{}-{seq}", std::time::SystemTime::now(), std::process::id());
    blake3::hash(seed.as_bytes()).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_path_joins_target_dir_regardless_of_trailing_slash() {
        assert_eq!(marker_path("Music"), "Music/vitrola-device.txt");
        assert_eq!(marker_path("Music/"), "Music/vitrola-device.txt");
    }

    /// Android rechaza por MTP los nombres que empiezan con punto (ver la
    /// nota de `MARKER_FILE_NAME`), así que esto no es cosmético: un
    /// marcador oculto deja el alta por MTP inservible.
    #[test]
    fn marker_file_name_is_not_hidden_so_mtp_can_create_it() {
        assert!(!MARKER_FILE_NAME.starts_with('.'));
    }

    #[test]
    fn generated_marker_ids_are_not_repeated() {
        assert_ne!(generate_marker_id(), generate_marker_id());
    }
}
