//! Marcador de identidad de dispositivo, independiente del transporte
//! (module 2): un id opaco escrito como archivo oculto en la raíz de
//! `target_dir`. Ni MTP ni ADB necesitan saber nada del otro — cada uno
//! escribe/lee ese archivo con sus propias `push_file`/`pull_file`; lo que
//! importa es que el contenido es el mismo sin importar qué transporte lo
//! escribió o lo leyó, así que sirve para reconocer "es este dispositivo
//! registrado" sin depender de comparar seriales de MTP contra los de ADB
//! (que no tienen por qué coincidir en formato).

pub const MARKER_FILE_NAME: &str = ".vitrola-device";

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
        assert_eq!(marker_path("Music"), "Music/.vitrola-device");
        assert_eq!(marker_path("Music/"), "Music/.vitrola-device");
    }

    #[test]
    fn generated_marker_ids_are_not_repeated() {
        assert_ne!(generate_marker_id(), generate_marker_id());
    }
}
