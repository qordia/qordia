//! The id of this installation of the runtime, which its heartbeat gives.

use std::fs;
use std::io::{self, ErrorKind::InvalidData, ErrorKind::NotFound};
use std::path::Path;

use qordia_audit::is_installation;
use qordia_core::{IdGen, hex};

/// The id that `file` keeps: random, made by `ids` the first time, and the same from then on. It
/// says nothing of the user or the computer.
///
/// # Errors
///
/// When the file cannot be read or kept, as then the next start would have another id.
pub fn installation(file: &Path, ids: &dyn IdGen) -> io::Result<String> {
    match fs::read_to_string(file) {
        Ok(id) if is_installation(&id) => return Ok(id),
        Err(error) if !matches!(error.kind(), NotFound | InvalidData) => return Err(error),
        _ => {}
    }
    let id = hex(&ids.next_u128().to_be_bytes());
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, &id)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use qordia_core::fakes::SequentialIdGen;

    use super::*;

    #[test]
    fn an_installation_keeps_its_id() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("qordia").join("installation");
        let ids = SequentialIdGen::new();
        let id = installation(&file, &ids).unwrap();
        assert!(is_installation(&id), "{id}");
        assert_eq!(installation(&file, &ids).unwrap(), id);
    }

    #[test]
    fn a_file_that_holds_no_id_gets_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("installation");
        fs::write(&file, "<script>").unwrap();
        let id = installation(&file, &SequentialIdGen::new()).unwrap();
        assert!(is_installation(&id), "{id}");
        assert_eq!(fs::read_to_string(&file).unwrap(), id);
    }

    #[test]
    fn an_id_that_cannot_be_kept_is_none() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("qordia"), "").unwrap();
        let file = folder.path().join("qordia").join("installation");
        assert!(installation(&file, &SequentialIdGen::new()).is_err());
    }
}
