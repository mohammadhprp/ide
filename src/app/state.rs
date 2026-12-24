use super::background::spawn;
use super::file_actions::FilePrompt;
use super::folder::Scan;
use super::review::{Git, Report};
use super::tab::Tab;
use super::{recovery, session};
use crate::tools::Repo;
use crate::{update, workspace};
use rune::TextEdit;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;

pub(super) enum Panel {
    Files,
    Overview,
    Skim {
        group: usize,
        position: usize,
        tab: Box<Tab>,
    },
    Report(Box<Report>),
}

pub(super) struct State {
    pub(super) switching: Option<Receiver<Result<(), String>>>,
    pub(super) wake: Option<rune::Waker>,
    pub(super) watcher: Option<notify::RecommendedWatcher>,
    pub(super) changes: Option<Receiver<()>>,
    pub(super) refresh_at: Option<f64>,
    pub(super) recovery: Option<PathBuf>,
    pub(super) recovery_check: Option<Receiver<std::io::Result<Option<PathBuf>>>>,
    pub(super) selected_match: Option<usize>,
    pub(super) tree_query: String,
    pub(super) session: session::Session,
    pub(super) session_path: Option<PathBuf>,
    pub(super) file_prompt: Option<FilePrompt>,
    pub(super) trashing: Option<PathBuf>,
    pub(super) root: Option<PathBuf>,
    pub(super) files: Rc<Vec<PathBuf>>,
    pub(super) images: Option<Rc<rune::ImageCache>>,
    pub(super) image_changed: Arc<AtomicBool>,
    pub(super) git: Option<Git>,
    pub(super) sidebar: bool,
    pub(super) finding: bool,
    pub(super) tree: Vec<workspace::TreeEntry>,
    pub(super) expanded: HashSet<PathBuf>,
    pub(super) repo: Repo,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: usize,
    pub(super) search: TextEdit,
    pub(super) find: TextEdit,
    pub(super) number: TextEdit,
    pub(super) groups: Vec<workspace::FileGroup>,
    pub(super) panel: Panel,
    pub(super) pending: Option<Receiver<Scan>>,
    pub(super) updates: Option<Receiver<Result<Option<update::Ready>, String>>>,
    pub(super) ready_update: Option<update::Ready>,
    pub(super) notice: String,
    pub(super) manual_check: bool,
    pub(super) limit: usize,
}

impl State {
    pub(super) fn empty() -> Self {
        Self {
            switching: None,
            wake: None,
            watcher: None,
            changes: None,
            refresh_at: None,
            recovery: None,
            recovery_check: None,
            selected_match: None,
            tree_query: String::new(),
            session: session::Session::default(),
            session_path: None,
            file_prompt: None,
            trashing: None,
            root: None,
            files: Rc::default(),
            images: None,
            image_changed: Arc::default(),
            git: None,
            sidebar: true,
            finding: false,
            tree: vec![],
            expanded: HashSet::new(),
            repo: Repo::default(),
            tabs: vec![],
            active: 0,
            search: TextEdit::new(""),
            find: TextEdit::new(""),
            number: TextEdit::new(""),
            groups: Vec::new(),
            panel: Panel::Files,
            pending: None,
            updates: None,
            ready_update: None,
            notice: String::new(),
            manual_check: false,
            limit: 150,
        }
    }

    pub(super) fn new() -> Self {
        let mut state = Self::empty();
        if std::env::var_os("IDE_NO_UPDATE").is_none() {
            state.check_updates();
        }
        let explicit = std::env::args_os()
            .nth(1)
            .filter(|p| !p.to_string_lossy().starts_with('-'))
            .and_then(|p| PathBuf::from(p).canonicalize().ok());
        let path = std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join("Library/Application Support/ide/session.json"))
            .filter(|_| !std::env::args_os().any(|a| a == "--snap" || a == "--script"));
        state.restore(path.as_deref(), explicit);
        state.session_path = path;
        if let Some(dir) = state.recovery_dir() {
            state.recovery_check = Some(spawn(move || recovery::find(dir)));
        }
        state
    }

    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar = !self.sidebar;
    }

    pub(super) fn any_dirty(&self) -> bool {
        self.tabs.iter().any(Tab::dirty)
    }

    pub(super) fn active_tab(&self) -> Option<&Tab> {
        match &self.panel {
            Panel::Skim { tab, .. } => Some(tab),
            Panel::Files => self.tabs.get(self.active),
            _ => None,
        }
    }

    pub(super) fn append_notice(&mut self, message: &str) {
        if self.notice.contains(message) {
            return;
        }
        if !self.notice.is_empty() {
            self.notice.push_str(" · ");
        }
        self.notice.push_str(message);
    }
}
