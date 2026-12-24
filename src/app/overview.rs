use super::state::{Panel, State};
use super::tab::Tab;
use crate::workspace::FileKind;
use std::path::Path;

impl State {
    pub(super) fn overview(&mut self) {
        if self.root.is_some() {
            self.git = None;
            self.finding = false;
            self.panel = Panel::Overview;
            self.notice.clear();
        }
    }

    pub(super) fn skim(&mut self, group: usize, position: usize) {
        self.seek_skim(group, position, 1);
    }

    fn skim_tab(&self, path: &Path) -> std::io::Result<Tab> {
        let mut tab =
            if let Some(open) = self.tabs.iter().find(|tab| tab.path == path && tab.dirty()) {
                let mut copy = Tab::new(path.to_owned(), open.code.text.clone());
                copy.image = open.image.clone();
                if copy.kind == FileKind::Svg
                    && let Some(cache) = &self.images
                {
                    copy.load_image(cache);
                }
                copy
            } else {
                Tab::open(path, self.images.as_deref())?
            };
        tab.preview = tab.kind != FileKind::Text;
        Ok(tab)
    }

    fn seek_skim(&mut self, group: usize, mut position: usize, delta: isize) {
        let Some(group_files) = self.groups.get(group) else {
            return;
        };
        let count = group_files.indices.len();
        if position >= count {
            return;
        }
        let mut warning = None;
        for skipped in 0..count {
            let path = &self.files[group_files.indices[position]];
            match self.skim_tab(path) {
                Ok(tab) => {
                    self.panel = Panel::Skim {
                        group,
                        position,
                        tab: Box::new(tab),
                    };
                    break;
                }
                Err(error) => {
                    warning = Some(format!(
                        "Skipped {}: {}: {error}",
                        skipped + 1,
                        path.display()
                    ))
                }
            }
            position = (position as isize + delta).rem_euclid(count as isize) as usize;
        }
        if let Some(message) = warning {
            self.append_notice(&message);
        }
    }

    pub(super) fn step_skim(&mut self, delta: isize) {
        if let Panel::Skim {
            group, position, ..
        } = self.panel
        {
            let count = self.groups[group].indices.len();
            self.seek_skim(
                group,
                (position as isize + delta).rem_euclid(count as isize) as usize,
                delta,
            );
        }
    }

    pub(super) fn keep_skim(&mut self) {
        if let Panel::Skim { tab, .. } = &self.panel {
            let path = tab.path.clone();
            self.open_file(path);
        }
    }
}
