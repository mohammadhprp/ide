use super::state::{Panel, State};
use crate::workspace::FileKind;
use rune::{TextEdit, Tx};

impl State {
    pub(super) fn quick_open(&mut self, tx: &mut Tx) {
        self.sidebar = true;
        self.git = None;
        tx.focus("search", true);
    }

    pub(super) fn show_find(&mut self, tx: &mut Tx) {
        if self
            .active_tab()
            .is_some_and(|tab| tab.kind == FileKind::Image)
        {
            return;
        }
        if self.editor_mut().is_some() {
            self.finding = true;
            tx.focus("find", true);
        }
    }

    pub(super) fn open_match(&mut self, tx: &mut Tx) {
        if self.tree_query != self.search.text {
            self.rebuild_tree();
        }
        if self.search.text.trim().is_empty() {
            return;
        }
        if let Some(entry) = self.selected_match.and_then(|i| self.tree.get(i)) {
            self.open_file(entry.path.clone());
            if self.notice.is_empty() {
                self.search = TextEdit::new("");
                self.rebuild_tree();
                tx.focus("editor", false);
            }
        }
    }

    pub(super) fn search_key(&mut self, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if self.tree_query != self.search.text {
            self.rebuild_tree();
        }
        if self.search.text.trim().is_empty() {
            return false;
        }
        let Some(current) = self.selected_match else {
            return false;
        };
        let next = match event.key {
            rune::Key::Down => (current + 1..self.tree.len()).find(|&i| !self.tree[i].dir),
            rune::Key::Up => (0..current).rev().find(|&i| !self.tree[i].dir),
            _ => return false,
        };
        if let Some(i) = next {
            self.selected_match = Some(i);
            self.limit = self.limit.max(i + 1);
            tx.scroll_into_view(format!("tree-file-{}", self.tree[i].path.display()));
        }
        true
    }

    pub(super) fn editor_mut(&mut self) -> Option<&mut TextEdit> {
        match &mut self.panel {
            Panel::Report(report) => return Some(&mut report.edit),
            Panel::Skim { tab, .. } => return Some(&mut tab.code),
            Panel::Overview => return None,
            Panel::Files => {}
        }
        self.tabs
            .get_mut(self.active)
            .filter(|tab| tab.kind != FileKind::Image)
            .map(|tab| &mut tab.code)
    }

    pub(super) fn next(&mut self, tx: &mut Tx) {
        let needle = self.find.text.clone();
        if needle.is_empty() {
            return;
        }
        let Some(edit) = self.editor_mut() else {
            return;
        };
        let from = edit.range().1;
        if let Some(i) = edit.text[from..]
            .find(&needle)
            .map(|i| i + from)
            .or_else(|| edit.text.find(&needle))
        {
            edit.set_selection(i, i + needle.len());
            match &mut self.panel {
                Panel::Files => self.tabs[self.active].preview = false,
                Panel::Skim { tab, .. } => tab.preview = false,
                _ => {}
            }
            self.notice.clear();
            tx.focus("editor", false);
        } else {
            self.notice = "No match".into();
        }
    }
}
