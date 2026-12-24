use super::session;
use super::state::{Panel, State};
use super::tab::Tab;
use crate::workspace::FileKind;
use crate::{tools, workspace};
use rune::Tx;
use std::path::{Path, PathBuf};

impl State {
    pub(super) fn open_file(&mut self, path: PathBuf) {
        self.open_many(vec![path]);
    }

    fn try_open(&mut self, path: PathBuf) -> Result<(), String> {
        let path = path.canonicalize().unwrap_or(path);
        if let Some(index) = self.tabs.iter().position(|tab| tab.path == path) {
            self.select_tab(index);
            return self.tabs[index].check_disk(Tab::read(&path), self.images.as_deref());
        }
        let tab = Tab::open(&path, self.images.as_deref())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        self.tabs.push(tab);
        self.select_tab(self.tabs.len() - 1);
        Ok(())
    }

    pub(super) fn follow_link(&mut self, target: &str, tx: &mut Tx) {
        if target.split_once("://").is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        }) {
            if let Err(error) = tx.open_url(target) {
                self.notice = error.to_string();
            }
        } else if let Some(path) = self
            .active_tab()
            .and_then(|tab| workspace::linked_file(&tab.path, target))
        {
            self.open_file(path);
        } else {
            self.notice = "Unsupported link".into();
        }
    }

    pub(super) fn open_many(&mut self, paths: Vec<PathBuf>) {
        let errors: Vec<_> = paths
            .into_iter()
            .filter_map(|path| self.try_open(path).err())
            .collect();
        self.notice = errors.join(" · ");
    }

    pub(super) fn select_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            if let Some(git) = &mut self.git {
                git.detail = None;
            }
            self.finding = false;
            self.active = index;
            session::remember(&mut self.session.files, &self.tabs[index].path);
            self.panel = Panel::Files;
            self.notice.clear();
        }
    }

    pub(super) fn remove_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = index.min(self.tabs.len() - 1);
        }
    }

    pub(super) fn tab_label(&self, index: usize) -> String {
        let tab = &self.tabs[index];
        let mut suffix = PathBuf::from(tab.path.file_name().unwrap_or_default());
        let mut parent = tab.path.parent();
        while self
            .tabs
            .iter()
            .any(|other| other.path != tab.path && other.path.ends_with(&suffix))
        {
            let Some(dir) = parent else { break };
            suffix = dir
                .file_name()
                .map_or_else(|| tab.path.clone(), |name| Path::new(name).join(&suffix));
            parent = dir.parent();
        }
        suffix.to_string_lossy().into_owned()
    }

    pub(super) fn close_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        if tab.dirty() {
            match tools::confirm_close(&tab.path) {
                tools::CloseChoice::Save => {
                    if !self.save_tab(index) {
                        return;
                    }
                }
                tools::CloseChoice::Discard => (),
                tools::CloseChoice::Cancel => return,
            }
        }
        self.remove_tab(index);
        self.notice.clear();
    }

    pub(super) fn close_active(&mut self) {
        match self.panel {
            Panel::Skim { .. } => self.overview(),
            Panel::Report(..) | Panel::Overview => self.panel = Panel::Files,
            Panel::Files => self.close_tab(self.active),
        }
    }

    pub(super) fn next_tab(&mut self, _: &mut Tx) {
        if !self.tabs.is_empty() {
            self.select_tab((self.active + 1) % self.tabs.len());
        }
    }

    pub(super) fn prev_tab(&mut self, _: &mut Tx) {
        if !self.tabs.is_empty() {
            self.select_tab((self.active + self.tabs.len() - 1) % self.tabs.len());
        }
    }

    pub(super) fn toggle_preview(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.kind.can_toggle_preview()
        {
            tab.preview = !tab.preview;
            tab.inline_images.borrow_mut().clear();
            if tab.preview
                && tab.kind == FileKind::Svg
                && let Some(cache) = &self.images
            {
                tab.load_image(cache);
            }
        }
    }
}
