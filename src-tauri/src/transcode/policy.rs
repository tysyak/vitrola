//! Regla de decisión "calidad solo descendente" (module 3): un perfil de
//! dispositivo nunca sube la calidad de una pista, solo la baja cuando hace
//! falta. Como hoy la única señal de calidad disponible es la extensión del
//! archivo (no se guarda bitrate real de origen en ningún lado), la regla es
//! deliberadamente simple: solo se convierte cuando el origen es sin
//! pérdida. Un origen que ya tiene pérdida (mp3/aac/ogg/opus/...) nunca se
//! re-codifica, aunque no coincida con el formato del perfil — evitar una
//! segunda pasada con pérdida es más importante que uniformar el contenedor.

use crate::db::models::Device;

const LOSSLESS_EXTENSIONS: &[&str] = &["flac", "wav", "alac", "ape", "aiff", "aif"];

pub fn is_lossless(format: &str) -> bool {
    LOSSLESS_EXTENSIONS.contains(&format.to_lowercase().as_str())
}

/// `None` = enviar el archivo tal cual (perfil desactivado, "sin formato",
/// o el origen ya es lossy). `Some((formato, bitrate))` = convertir antes
/// de subir.
pub fn resolve_target(device: &Device, source_format: &str) -> Option<(String, Option<u32>)> {
    if !device.transcode_enabled {
        return None;
    }
    let target_format = device.target_format.as_ref()?;
    if !is_lossless(source_format) {
        return None;
    }
    Some((target_format.clone(), device.target_bitrate.map(|b| b as u32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(transcode_enabled: bool, target_format: Option<&str>, target_bitrate: Option<i32>) -> Device {
        Device {
            id: 1,
            hw_id: "hw".to_string(),
            alias: "alias".to_string(),
            sync_mode: "mtp".to_string(),
            target_dir: "Music".to_string(),
            transcode_enabled,
            target_format: target_format.map(str::to_string),
            target_bitrate,
            marker_id: None,
            adb_vendor_id: None,
            adb_product_id: None,
        }
    }

    #[test]
    fn disabled_profile_never_converts() {
        let d = device(false, Some("mp3"), Some(192));
        assert_eq!(resolve_target(&d, "flac"), None);
    }

    #[test]
    fn no_format_means_passthrough() {
        let d = device(true, None, None);
        assert_eq!(resolve_target(&d, "flac"), None);
    }

    #[test]
    fn already_lossy_source_is_never_reencoded() {
        let d = device(true, Some("mp3"), Some(192));
        assert_eq!(resolve_target(&d, "ogg"), None);
        assert_eq!(resolve_target(&d, "mp3"), None);
    }

    #[test]
    fn lossless_source_converts_to_profile() {
        let d = device(true, Some("mp3"), Some(192));
        assert_eq!(resolve_target(&d, "flac"), Some(("mp3".to_string(), Some(192))));
        assert_eq!(resolve_target(&d, "FLAC"), Some(("mp3".to_string(), Some(192))));
    }

    #[test]
    fn lossless_source_without_bitrate_still_converts() {
        let d = device(true, Some("opus"), None);
        assert_eq!(resolve_target(&d, "wav"), Some(("opus".to_string(), None)));
    }
}
