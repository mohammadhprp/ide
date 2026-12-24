use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::{fs, io};

/// Recheck the file the user saw when the confirmation opened.
pub struct FileTarget {
    pub path: PathBuf,
    metadata: fs::Metadata,
}

impl FileTarget {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let metadata = path.symlink_metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other(
                "Only regular files can be renamed or trashed",
            ));
        }
        Ok(Self { path, metadata })
    }

    pub fn check(&self) -> io::Result<()> {
        let now = self.path.symlink_metadata()?;
        if now.dev() != self.metadata.dev()
            || now.ino() != self.metadata.ino()
            || now.modified()? != self.metadata.modified()?
            || now.len() != self.metadata.len()
        {
            return Err(io::Error::other(
                "File changed on disk. Check it and try again.",
            ));
        }
        Ok(())
    }

    pub fn destination(&self, name: &str) -> io::Result<PathBuf> {
        if name.trim().is_empty() || matches!(name, "." | "..") || name.contains(['/', '\0']) {
            return Err(io::Error::other("Enter a filename without a folder path"));
        }
        Ok(self.path.with_file_name(name))
    }

    pub fn rename(&self, name: &str) -> io::Result<PathBuf> {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        let dest = self.destination(name)?;
        self.check()?;
        if self.path != dest {
            renameat_with(CWD, &self.path, CWD, &dest, RenameFlags::NOREPLACE)?;
        }
        Ok(dest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rename_stays_in_place_and_never_replaces_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("first.txt");
        let other = dir.path().join("other.txt");
        fs::write(&source, "first").unwrap();
        fs::write(&other, "other").unwrap();
        let target = FileTarget::new(source.clone()).unwrap();
        for invalid in [
            "",
            " ",
            ".",
            "..",
            "../escape",
            "/absolute",
            "sub/file",
            "other.txt",
        ] {
            assert!(target.rename(invalid).is_err());
        }
        assert_eq!(fs::read_to_string(other).unwrap(), "other");
        let renamed = target.rename("renamed file.txt").unwrap();
        assert_eq!(fs::read_to_string(renamed).unwrap(), "first");
        assert!(!source.exists());
    }

    #[test]
    fn file_actions_reject_folders_and_changed_targets() {
        let dir = tempfile::tempdir().unwrap();
        assert!(FileTarget::new(dir.path().to_owned()).is_err());
        let path = dir.path().join("original");
        fs::write(&path, "first").unwrap();
        let target = FileTarget::new(path.clone()).unwrap();
        fs::write(&path, "changed externally").unwrap();
        assert!(target.check().is_err());
        assert!(target.rename("new").is_err());
        assert!(path.exists());
    }
}
