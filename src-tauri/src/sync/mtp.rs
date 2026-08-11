use std::path::Path;

use crate::error::SyncError;

/// Vía MTP (universal, module 2): debe correr en un hilo aislado para no
/// bloquear el bus. Todavía no implementado en esta primera pasada del
/// scaffold — requiere un dispositivo Android real conectado para
/// desarrollarse/probarse, y `libmtp` debe recuperarse siempre según la
/// normativa del proyecto en vez de propagar panics.
pub fn push_file(_local: &Path, _remote_path: &str) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::mtp::push_file"))
}

pub fn pull_file(_remote_path: &str, _local: &Path) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::mtp::pull_file"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn push_and_pull_are_not_implemented_yet() {
        assert_eq!(
            push_file(Path::new("/tmp/a.flac"), "/Music/a.flac")
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
        assert_eq!(
            pull_file("/Music/a.flac", Path::new("/tmp/a.flac"))
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
    }
}
