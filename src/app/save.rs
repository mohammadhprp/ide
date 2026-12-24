use super::state::{Panel, State};
use super::tab::Tab;
use crate::workspace::FileKind;
use crate::{tools, workspace};
use rune::{FileDialogOptions, TextEdit, Tx};
use std::path::Path;
use std::sync::Arc;

impl State {
    pub(super) fn save(&mut self) {
        if matches!(self.panel, Panel::Files) && self.tabs.get(self.active).is_some_and(Tab::dirty)
        {
            self.save_tab(self.active);
        }
    }

    pub(super) fn save_tab(&mut self, index: usize) -> bool {
        if self.switching.is_some() {
            return false;
        }
        let tab = &mut self.tabs[index];
        if let Err(e) = workspace::save(&tab.path, &tab.original, &tab.code.text) {
            tab.conflict = true;
            tab.comparison = None;
            let name = tab.name();
            self.select_tab(index);
            self.notice = format!("{name}: {e}");
            return false;
        }
        tab.original = Arc::new(tab.code.text.clone());
        tab.conflict = false;
        tab.comparison = None;
        self.notice = format!("Saved {}", tab.name());
        self.refresh_changes();
        true
    }

    pub(super) fn save_as(&mut self, tx: &mut Tx) {
        if self.switching.is_some() {
            return;
        }
        let Some(tab) = self
            .tabs
            .get(self.active)
            .filter(|tab| matches!(self.panel, Panel::Files) && tab.kind != FileKind::Image)
        else {
            return;
        };
        let source = tab.path.clone();
        let options = FileDialogOptions {
            title: "Save As New File".into(),
            directory: source.parent().map(Path::to_owned),
            file_name: Some(tab.name()),
            ..Default::default()
        };
        tx.save_file(options, move |s: &mut State, answer, tx| match answer {
            Ok(Some(dest)) => match s.save_copy(&source, &dest) {
                Ok(()) => {
                    s.refresh_changes();
                    if let Some(root) = s.root.clone() {
                        s.start_scan(root);
                    }
                    tx.wake_at(tx.clock() + 0.1);
                }
                Err(e) => s.notice = format!("Save As: {e}"),
            },
            Err(e) => s.notice = e.to_string(),
            Ok(None) => (),
        });
    }

    pub(super) fn save_copy(&mut self, source: &Path, dest: &Path) -> std::io::Result<()> {
        if self.switching.is_some() {
            return Err(std::io::Error::other(
                "Wait for the branch switch to finish",
            ));
        }
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.path == source)
            .ok_or_else(|| std::io::Error::other("Source tab closed"))?;
        if self.tabs.iter().any(|t| t.path == dest) || FileKind::for_path(dest) == FileKind::Image {
            return Err(std::io::Error::other("Choose a new text filename"));
        }
        let tab = &mut self.tabs[index];
        workspace::save_new(dest, &tab.code.text)?;
        tab.path = dest.canonicalize().unwrap_or_else(|_| dest.to_owned());
        tab.kind = FileKind::for_path(dest);
        tab.original = Arc::new(tab.code.text.clone());
        tab.conflict = false;
        tab.comparison = None;
        tab.preview = false;
        tab.inline_images.borrow_mut().clear();
        if let Some(cache) = &self.images {
            tab.load_image(cache);
        }
        self.select_tab(index);
        self.notice = format!("Saved {}", dest.display());
        Ok(())
    }

    pub(super) fn compare(&mut self) {
        let tab = &mut self.tabs[self.active];
        if tab.comparison.take().is_some() {
            return;
        }
        match workspace::read(&tab.path) {
            Ok(text) => {
                let mut disk = TextEdit::new(text);
                disk.set_selection(0, 0);
                tab.comparison = Some(disk);
                tab.preview = false;
            }
            Err(error) => self.notice = format!("Cannot compare: {error}"),
        }
    }

    pub(super) fn reload(&mut self) {
        let Some(tab) = self
            .tabs
            .get_mut(self.active)
            .filter(|_| matches!(self.panel, Panel::Files))
        else {
            return;
        };
        if tab.dirty()
            && !tools::confirm(&format!(
                "Discard edits to {} and reload from disk?",
                tab.path.display()
            ))
        {
            return;
        }
        if tab.kind == FileKind::Image
            && let (Some(cache), Some(image)) = (&self.images, &tab.image)
        {
            cache.evict(image.id());
        }
        match Tab::open(&tab.path, self.images.as_deref()) {
            Ok(mut fresh) => {
                fresh.preview = tab.preview;
                *tab = fresh;
                self.notice.clear();
            }
            Err(e) => self.notice = format!("Cannot reload: {e}"),
        }
    }

    pub(super) fn discard_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.code = TextEdit::new(tab.original.as_str());
        tab.preview = false;
    }

    pub(super) fn discard_active(&mut self) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if !tab.dirty() {
            return;
        }
        if tab.conflict {
            self.reload();
            return;
        }
        let name = tab.name();
        if tools::confirm(&format!("Discard unsaved changes to {name}?")) {
            self.discard_tab(self.active);
            self.notice.clear();
        }
    }
}
