use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::ImporterError;

/// Hash blake3 (hex) del contenido completo del archivo, para rastreo
/// delta: si cambia, la pista se considera modificada y su estado de
/// sincronización se invalida.
pub fn hash_file(path: &Path) -> Result<String, ImporterError> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashing_the_same_content_twice_is_deterministic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, b"contenido de prueba").unwrap();

        let h1 = hash_file(&path).unwrap();
        let h2 = hash_file(&path).unwrap();
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64); // blake3 hex = 32 bytes = 64 caracteres
    }

    #[test]
    fn different_content_produces_different_hash() {
        let dir = tempfile::tempdir().unwrap();
        let path_a = dir.path().join("a.txt");
        let path_b = dir.path().join("b.txt");
        std::fs::write(&path_a, b"contenido A").unwrap();
        std::fs::write(&path_b, b"contenido B").unwrap();

        assert_ne!(hash_file(&path_a).unwrap(), hash_file(&path_b).unwrap());
    }

    #[test]
    fn missing_file_is_an_importer_error_not_a_panic() {
        let missing = Path::new("/no/existe/archivo.flac");
        assert!(hash_file(missing).is_err());
    }
}
