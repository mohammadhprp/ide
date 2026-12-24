use super::background::spawn;
use super::session;
use super::state::{Panel, State};
use super::tab::Tab;
use crate::tools::Repo;
use crate::{tools, workspace};
use rune::{TextEdit, Tx};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub(super) struct Scan {
    documents: Vec<(PathBuf, Arc<String>, std::io::Result<String>)>,
    root: PathBuf,
    files: Vec<PathBuf>,
    groups: Vec<workspace::FileGroup>,
    repo: Repo,
}

impl State {
    pub(super) fn start_scan(&mut self, root: PathBuf) {
        let scan = root;
        // The shared original also identifies this revision. A save, reload, or
        // reopened tab invalidates any older read still in flight.
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| (tab.path.clone(), Arc::clone(&tab.original)))
            .collect();
        self.pending = Some(spawn(move || {
            let documents = tabs
                .into_iter()
                .map(|(path, original)| {
                    let text = Tab::read(&path);
                    (path, original, text)
                })
                .collect();
            let files = workspace::index(&scan);
            let repo = tools::detect_repo(&scan);
            let groups = workspace::groups(&files);
            Scan {
                documents,
                root: scan,
                files,
                groups,
                repo,
            }
        }));
    }

    /// Adopts a chosen folder. Only call after confirming that unsaved tabs may be discarded.
    pub(super) fn accept_folder(&mut self, root: PathBuf) {
        self.file_prompt = None;
        let root = root.canonicalize().unwrap_or(root);
        session::remember(&mut self.session.folders, &root);
        if self.root.as_ref() != Some(&root) {
            self.tabs.clear();
            self.active = 0;
            self.panel = Panel::Files;
            self.groups.clear();
            self.expanded.clear();
            self.search = TextEdit::new("");
            self.files = Rc::default();
            self.git = None;
            self.tree.clear();
            self.repo = Repo::default();
            self.limit = 150;
            self.root = Some(root.clone());
        }
        self.notice.clear();
        self.start_scan(root);
    }

    pub(super) fn rebuild_tree(&mut self) {
        let selected = (self.tree_query == self.search.text)
            .then(|| {
                self.selected_match
                    .and_then(|i| self.tree.get(i))
                    .map(|e| e.path.clone())
            })
            .flatten();
        self.tree_query.clone_from(&self.search.text);
        self.tree = match &self.root {
            Some(root) => workspace::tree(&self.files, root, &self.search.text, &self.expanded),
            None => Vec::new(),
        };
        self.selected_match = selected
            .and_then(|path| self.tree.iter().position(|e| e.path == path && !e.dir))
            .or_else(|| self.tree.iter().position(|entry| !entry.dir));
    }

    pub(super) fn toggle_dir(&mut self, path: PathBuf) {
        if !self.search.text.trim().is_empty() {
            return;
        }
        if !self.expanded.remove(&path) {
            self.expanded.insert(path);
        }
        self.rebuild_tree();
    }

    pub(super) fn refresh(&mut self, tx: &mut Tx) {
        let Some(root) = self.root.clone() else {
            self.choose(tx);
            return;
        };
        self.start_scan(root);
        tx.wake_at(tx.clock() + 0.1);
    }

    pub(super) fn apply_scan(&mut self, scan: Scan) {
        for (path, original, disk) in scan.documents {
            if let Some(tab) = self
                .tabs
                .iter_mut()
                .find(|t| t.path == path && Arc::ptr_eq(&original, &t.original))
                && let Err(error) = tab.check_disk(disk, self.images.as_deref())
            {
                self.append_notice(&error);
            }
        }
        self.groups = scan.groups;
        self.root = Some(scan.root);
        self.files = Rc::new(scan.files);
        if scan.repo != self.repo {
            self.git = None;
        }
        self.repo = scan.repo;
        self.rebuild_tree();
        if let Panel::Skim { tab, .. } = &self.panel {
            let location = self.files.binary_search(&tab.path).ok().and_then(|index| {
                self.groups.iter().enumerate().find_map(|(group, g)| {
                    g.indices.binary_search(&index).ok().map(|pos| (group, pos))
                })
            });
            self.panel = Panel::Overview;
            if let Some((group, position)) = location {
                self.skim(group, position);
            }
        }
    }
}
