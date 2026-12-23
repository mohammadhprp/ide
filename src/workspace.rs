use ignore::WalkBuilder;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub fn index(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(|e| !matches!(e.file_name().to_str(), Some(".git" | "node_modules" | "target")))
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .map(|e| e.into_path())
        .collect();
    files.sort();
    files
}

pub fn read(path: &Path) -> io::Result<String> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Only regular files are supported"));
    }
    let mut text = String::new();
    fs::File::open(path)?.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES || text.contains('\0') {
        return Err(io::Error::other("Choose a UTF-8 text file up to 4 MiB"));
    }
    Ok(text)
}

pub fn save(path: &Path, original: &str, content: &str) -> io::Result<()> {
    if content.len() as u64 > MAX_BYTES || content.contains('\0') {
        return Err(io::Error::other("Cannot save binary or oversized text"));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(content.as_bytes())?;
    tmp.as_file().set_permissions(path.metadata()?.permissions())?;
    tmp.as_file().sync_all()?;
    if read(path)? != original {
        return Err(io::Error::other("File changed on disk. Copy your edits before reloading."));
    }
    tmp.persist(path)?;
    Ok(())
}

pub fn table(source: &str) -> Result<Vec<Vec<String>>, csv::Error> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(source.as_bytes())
        .records()
        .take(501)
        .map(|r| r.map(|row| row.iter().take(41).map(String::from).collect()))
        .collect()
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

    #[test]
    fn skips_binary_and_git_metadata() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git/config"), "private").unwrap();
        let binary = dir.path().join("bin");
        fs::write(&binary, b"x\0y").unwrap();
        assert!(read(&binary).is_err());
        assert_eq!(index(dir.path()), vec![binary]);
    }

    #[test]
    fn csv_preserves_quoted_fields() {
        let rows = table("a,b\r\n\"x,y\",\"two\nlines\"\r\n").unwrap();
        assert_eq!(rows[1], ["x,y", "two\nlines"]);
    }
}
