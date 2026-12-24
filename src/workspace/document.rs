use std::io::{Read, Write};
use std::path::Path;
use std::{fs, io};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub fn read(path: &Path) -> io::Result<String> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Only regular files are supported"));
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES || text.contains('\0') {
        return Err(io::Error::other("Choose a UTF-8 text file up to 4 MiB"));
    }
    Ok(text)
}

fn prepare(path: &Path, content: &str) -> io::Result<tempfile::NamedTempFile> {
    if content.len() as u64 > MAX_BYTES || content.contains('\0') {
        return Err(io::Error::other("Cannot save binary or oversized text"));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(content.as_bytes())?;
    Ok(tmp)
}

pub fn save_new(path: &Path, content: &str) -> io::Result<()> {
    let tmp = prepare(path, content)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}

pub fn save(path: &Path, original: &str, content: &str) -> io::Result<()> {
    let tmp = prepare(path, content)?;
    tmp.as_file()
        .set_permissions(path.metadata()?.permissions())?;
    tmp.as_file().sync_all()?;
    if read(path)? != original {
        return Err(io::Error::other(
            "File changed on disk. Compare, reload, or save as a new file.",
        ));
    }
    tmp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test");
        fs::write(&file, "old").unwrap();
        save(&file, "old", "new").unwrap();
        assert!(save(&file, "old", "lost").is_err());
        assert_eq!(read(&file).unwrap(), "new");
    }
}
