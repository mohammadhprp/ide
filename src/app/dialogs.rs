use super::state::State;
use crate::tools;
use rune::{FileDialogOptions, Tx};
use std::path::{Path, PathBuf};

fn file_dialog(title: &str, directory: Option<PathBuf>) -> FileDialogOptions {
    FileDialogOptions {
        title: title.into(),
        directory,
        confirm_label: Some("Open".into()),
        ..FileDialogOptions::default()
    }
}

impl State {
    pub(super) fn choose(&mut self, tx: &mut Tx) {
        if self.any_dirty()
            && !tools::confirm("Discard unsaved changes when opening another folder?")
        {
            return;
        }
        tx.open_folder(
            file_dialog("Open Folder", self.root.clone()),
            |s: &mut State, result, tx| match result {
                Ok(Some(root)) => {
                    s.accept_folder(root);
                    tx.wake_at(tx.clock() + 0.1);
                }
                Ok(None) => {}
                Err(e) => s.notice = e.to_string(),
            },
        );
        tx.wake_at(tx.clock() + 0.1);
    }

    pub(super) fn choose_files(&mut self, tx: &mut Tx) {
        let directory = self
            .active_tab()
            .and_then(|tab| tab.path.parent().map(Path::to_path_buf))
            .or_else(|| self.root.clone());
        tx.open_files(
            file_dialog("Open Files", directory),
            |s: &mut State, result, tx| match result {
                Ok(Some(paths)) => {
                    if s.root.is_none()
                        && let Some(parent) = paths
                            .first()
                            .and_then(|path| path.parent())
                            .map(Path::to_path_buf)
                    {
                        s.accept_folder(parent);
                    }
                    s.open_many(paths);
                    tx.wake_at(tx.clock() + 0.1);
                }
                Ok(None) => {}
                Err(e) => s.notice = e.to_string(),
            },
        );
        tx.wake_at(tx.clock() + 0.1);
    }
}
