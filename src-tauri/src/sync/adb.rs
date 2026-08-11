use std::path::Path;

use crate::error::SyncError;

/// Vía ADB (rápida, module 2): push/pull directo y lectura de shell.
/// Todavía no implementado en esta primera pasada del scaffold — requiere
/// un dispositivo Android real conectado para desarrollarse/probarse.
pub fn push_file(_local: &Path, _remote_path: &str) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::adb::push_file"))
}

pub fn pull_file(_remote_path: &str, _local: &Path) -> Result<(), SyncError> {
    Err(SyncError::NotImplemented("sync::adb::pull_file"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn push_and_pull_are_not_implemented_yet() {
        assert_eq!(
            push_file(Path::new("/tmp/a.flac"), "/sdcard/a.flac")
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
        assert_eq!(
            pull_file("/sdcard/a.flac", Path::new("/tmp/a.flac"))
                .unwrap_err()
                .code(),
            "ERR_SYNC_NOT_IMPLEMENTED"
        );
    }
}
