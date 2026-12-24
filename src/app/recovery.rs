use super::state::State;
use super::tab::Tab;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn find(dir: PathBuf) -> io::Result<Option<PathBuf>> {
    match fs::read_dir(&dir) {
        Ok(mut entries) => Ok(entries.next().transpose()?.map(|_| dir)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn write(dir: &Path, tabs: &[Tab]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let batch = dir.join(format!(
        "Edits-{}-{:09}",
        stamp.as_secs(),
        stamp.subsec_nanos()
    ));
    let staging = tempfile::tempdir_in(dir)?;
    fs::set_permissions(staging.path(), fs::Permissions::from_mode(0o700))?;
    let mut paths = std::collections::BTreeMap::new();
    for (index, tab) in tabs.iter().filter(|tab| tab.dirty()).enumerate() {
        let name = format!(
            "{}-{}.txt",
            index + 1,
            tab.name().chars().take(55).collect::<String>()
        );
        let mut file = fs::File::create_new(staging.path().join(&name))?;
        file.write_all(tab.code.text.as_bytes())?;
        file.sync_all()?;
        paths.insert(name, &tab.path);
    }
    let mut manifest = fs::File::create_new(staging.path().join("Original paths.json"))?;
    serde_json::to_writer_pretty(&mut manifest, &paths)?;
    manifest.sync_all()?;
    fs::rename(staging.path(), batch)
}

impl State {
    pub(super) fn recovery_dir(&self) -> Option<PathBuf> {
        self.session_path
            .as_ref()
            .map(|path| path.with_file_name("Recovery"))
    }

    pub(super) fn leave(&mut self, _: &mut rune::Tx) -> rune::QuitResponse {
        if self.any_dirty() {
            let result = self
                .recovery_dir()
                .ok_or_else(|| io::Error::other("No application support directory"))
                .and_then(|dir| write(&dir, &self.tabs));
            if let Err(error) = result {
                self.notice = format!(
                    "Quit cancelled: recovery failed ({error}). Save or close modified tabs."
                );
                return rune::QuitResponse::Defer;
            }
        }
        if let Some(path) = self.session_path.clone()
            && let Err(error) = self.save_session(&path)
        {
            eprintln!("Could not save session: {error}");
        }
        rune::QuitResponse::Quit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_keeps_namesakes_and_original_paths_and_reports_failures() {
        let dir = tempfile::tempdir().unwrap();
        let tabs = ["/one/a.txt", "/two/a.txt"].map(|path| {
            let mut tab = Tab::new(path.into(), String::new());
            tab.code.insert(path);
            tab
        });
        write(dir.path(), &tabs).unwrap();
        let batch = fs::read_dir(dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let manifest = batch.join("Original paths.json");
        assert_eq!(batch.metadata().unwrap().permissions().mode() & 0o077, 0);
        let paths: std::collections::BTreeMap<String, String> =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(paths.len(), 2);
        for (name, path) in paths {
            assert_eq!(fs::read_to_string(batch.join(name)).unwrap(), path);
        }
        assert!(write(&manifest, &tabs).is_err());
        assert!(find(dir.path().into()).unwrap().is_some());
    }
}
