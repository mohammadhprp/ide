use super::session;
use super::state::State;
use crate::workspace;
use crate::workspace::FileKind;
use rune::{TextEdit, Tx};
use std::path::{Path, PathBuf};

pub(super) enum FileAction {
    Rename,
    Trash,
}
pub(super) struct FilePrompt {
    pub(super) target: workspace::FileTarget,
    pub(super) new_name: Option<TextEdit>,
}

impl State {
    pub(super) fn prompt_file(&mut self, path: PathBuf, action: FileAction, tx: &mut Tx) {
        if self.switching.is_some() {
            return;
        }
        if self.trashing.is_some() {
            self.notice = "Wait for the move to Trash to finish".into();
            return;
        }
        let target = match workspace::FileTarget::new(path) {
            Ok(target) => target,
            Err(error) => {
                self.notice = error.to_string();
                return;
            }
        };
        let (new_name, focus) = match action {
            FileAction::Trash => (None, "cancel-file"),
            FileAction::Rename => {
                let mut edit = TextEdit::new(
                    target
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
                let stem = target
                    .path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                edit.set_selection(0, stem.len());
                (Some(edit), "rename-input")
            }
        };
        self.notice.clear();
        self.file_prompt = Some(FilePrompt { target, new_name });
        tx.focus(focus, false);
    }

    pub(super) fn rename_file(
        &mut self,
        target: &workspace::FileTarget,
        name: &str,
    ) -> std::io::Result<()> {
        let dest = target.destination(name)?;
        let kind = FileKind::for_path(&dest);
        if dest != target.path && self.tabs.iter().any(|tab| tab.path == dest) {
            return Err(std::io::Error::other("Another tab already uses this name"));
        }
        let open = self.tabs.iter_mut().find(|tab| tab.path == target.path);
        if let Some(tab) = &open
            && tab.dirty()
            && kind == FileKind::Image
        {
            return Err(std::io::Error::other(
                "Save edits before changing to an image extension",
            ));
        }
        let dest = target.rename(name)?;
        if self.session.files.contains(&target.path) {
            self.session.files.retain(|p| p != &target.path);
            session::remember(&mut self.session.files, &dest);
        }
        if let Some(tab) = open {
            if (tab.kind == FileKind::Image) != (kind == FileKind::Image) {
                self.close_clean_file(&target.path);
            } else {
                tab.path = dest;
                tab.kind = kind;
                tab.preview = kind.is_image() || (tab.preview && kind.can_toggle_preview());
                if let Some(cache) = &self.images {
                    tab.load_image(cache);
                }
            }
        }
        Ok(())
    }

    pub(super) fn close_clean_file(&mut self, path: &Path) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.path == path && !tab.dirty())
        {
            self.remove_tab(index);
        }
    }

    pub(super) fn refresh_files(&mut self, tx: &mut Tx) {
        if let Some(section) = self.git.as_ref().map(|git| git.section) {
            self.load_section(section, tx);
        }
        if self.root.is_some() {
            self.refresh(tx);
        }
    }

    pub(super) fn confirm_file(&mut self, tx: &mut Tx) {
        let Some(prompt) = self.file_prompt.take() else {
            return;
        };
        if let Some(name) = &prompt.new_name {
            match self.rename_file(&prompt.target, &name.text) {
                Ok(()) => self.refresh_files(tx),
                Err(error) => {
                    self.notice = error.to_string();
                    self.file_prompt = Some(prompt);
                    tx.focus("rename-input", false);
                }
            }
            return;
        }
        if self
            .tabs
            .iter()
            .any(|tab| tab.path == prompt.target.path && tab.dirty())
        {
            self.notice = "Save or discard this file’s edits before moving it to Trash".into();
            return;
        }
        if let Err(error) = prompt.target.check() {
            self.notice = error.to_string();
            return;
        }
        let path = prompt.target.path;
        self.trashing = Some(path.clone());
        if let Err(error) = tx.trash_paths([path.clone()], move |s: &mut State, result, tx| {
            s.trashing = None;
            match result {
                Ok(()) => {
                    s.close_clean_file(&path);
                    s.session.files.retain(|p| p != &path);
                    s.refresh_files(tx);
                }
                Err(error) => s.notice = error.to_string(),
            }
        }) {
            self.trashing = None;
            self.notice = error.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rename_prompts_select_the_file_stem() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("café.notes.md");
        std::fs::write(&path, "original").unwrap();
        let mut state = State::empty();
        let mut tx = Tx::default();
        state.prompt_file(path.clone(), FileAction::Rename, &mut tx);
        let edit = state.file_prompt.take().unwrap().new_name.unwrap();
        assert_eq!(edit.text, "café.notes.md");
        assert_eq!(edit.range(), (0, "café.notes".len()));

        state.prompt_file(path.clone(), FileAction::Trash, &mut tx);
        assert!(state.file_prompt.unwrap().new_name.is_none());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "original");
    }
}
