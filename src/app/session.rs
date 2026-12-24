use super::state::{Panel, State};
use super::tab::Tab;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Session {
    pub(super) folders: Vec<PathBuf>,
    pub(super) files: Vec<PathBuf>,
    root: Option<PathBuf>,
    tabs: Vec<SavedTab>,
    active: Option<PathBuf>,
    expanded: HashSet<PathBuf>,
    hidden: bool,
    overview: bool,
}

#[derive(Serialize, Deserialize)]
struct SavedTab {
    path: PathBuf,
    preview: bool,
    selection: (usize, usize),
}

pub(super) fn remember(list: &mut Vec<PathBuf>, path: &Path) {
    list.retain(|p| p != path);
    list.insert(0, path.to_owned());
    list.truncate(10);
}

impl Session {
    fn read(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| std::io::Error::other("Missing session directory"))?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut file, self)?;
        file.persist(path)?;
        Ok(())
    }
}

impl State {
    pub(super) fn restore(&mut self, path: Option<&Path>, explicit: Option<PathBuf>) {
        self.session = path.map(Session::read).unwrap_or_default();
        let file = explicit.filter(|p| p.is_file() || p.is_dir());
        let root = match &file {
            Some(p) if p.is_file() => p.parent().map(Path::to_owned),
            Some(p) => Some(p.clone()),
            None => self.session.root.clone().filter(|p| p.is_dir()),
        };
        let resume = file.is_none() || file == self.session.root;
        if let Some(root) = root {
            let folders = file
                .is_none()
                .then(|| std::mem::take(&mut self.session.folders));
            self.accept_folder(root);
            if let Some(folders) = folders {
                self.session.folders = folders;
            }
        }
        if !resume && let Some(p) = file {
            if p.is_file() {
                self.open_file(p);
            }
            return;
        }
        self.expanded = std::mem::take(&mut self.session.expanded);
        self.sidebar = !self.session.hidden;
        for saved in std::mem::take(&mut self.session.tabs) {
            if !saved.path.is_absolute() || !saved.path.is_file() {
                continue;
            }
            let Ok(mut tab) = Tab::open(&saved.path, None) else {
                continue;
            };
            if tab.kind.can_toggle_preview() {
                tab.preview = saved.preview;
            }
            let clamp = |n: usize| {
                tab.code
                    .text
                    .floor_char_boundary(n.min(tab.code.text.len()))
            };
            tab.code
                .set_selection(clamp(saved.selection.0), clamp(saved.selection.1));
            if Some(&tab.path) == self.session.active.as_ref() {
                self.active = self.tabs.len();
            }
            self.tabs.push(tab);
        }
        if self.session.overview && self.root.is_some() {
            self.panel = Panel::Overview;
        }
        if self.root.is_none() && self.tabs.is_empty() {
            self.sidebar = true;
        }
    }

    pub(super) fn save_session(&mut self, path: &Path) -> std::io::Result<()> {
        self.session.root = self.root.clone();
        self.session.expanded.clone_from(&self.expanded);
        self.session.hidden = !self.sidebar;
        self.session.overview = matches!(self.panel, Panel::Overview);
        self.session.active = self.tabs.get(self.active).map(|t| t.path.clone());
        self.session.tabs = self
            .tabs
            .iter()
            .map(|tab| SavedTab {
                path: tab.path.clone(),
                preview: tab.preview,
                selection: tab.code.range(),
            })
            .collect();
        self.session.write(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn restores_existing_tabs_in_order_and_keeps_current_disk_contents() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("session.json");
        let folder = root.join("docs");
        fs::create_dir(&folder).unwrap();
        let [a, b, c] = ["a.txt", "b.md", "c.txt"].map(|name| folder.join(name));
        let mut s = State::empty();
        s.accept_folder(root.clone());
        s.toggle_dir(folder.clone());
        for file in [&a, &b, &c] {
            fs::write(file, "original").unwrap();
            s.open_file(file.clone());
        }
        s.select_tab(1);
        s.toggle_preview();
        s.tabs[1].code.set_selection(1, 8);
        s.sidebar = false;
        s.save_session(&path).unwrap();
        fs::remove_file(a).unwrap();
        fs::write(&b, "é").unwrap();
        let mut next = State::empty();
        next.restore(Some(&path), None);
        assert_eq!(next.root, Some(root));
        assert_eq!(next.tabs.len(), 2);
        assert_eq!(next.active, 0);
        assert_eq!(next.tabs[0].path, b);
        assert_eq!(next.tabs[1].path, c);
        assert_eq!(next.tabs[0].code.text, "é");
        assert_eq!(next.tabs[0].code.range(), (0, 2));
        assert!(next.tabs[0].preview && !next.sidebar && next.expanded.contains(&folder));
        let mut explicit = State::empty();
        explicit.restore(Some(&path), Some(c.clone()));
        assert_eq!(explicit.tabs.len(), 1);
        assert_eq!(explicit.tabs[0].path, c);
    }

    #[test]
    fn recent_paths_are_unique_and_bounded() {
        let mut list = Vec::new();
        for n in 0..15 {
            remember(&mut list, Path::new(&n.to_string()));
        }
        remember(&mut list, Path::new("10"));
        assert_eq!(list.len(), 10);
        assert_eq!(list[0], Path::new("10"));
        assert_eq!(list[1], Path::new("14"));
        assert_eq!(list.iter().collect::<HashSet<_>>().len(), 10);
    }
}
