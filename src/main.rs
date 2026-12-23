#![forbid(unsafe_code)]

mod tools;
mod ui;
mod update;
mod workspace;

use rune::{AppSpec, FileDialogOptions, MenuItem, Shortcut, TextEdit, Titlebar, Tx};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tools::{Item, Listing, Repo, Section, Target};
use workspace::FileKind;

static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/OpenMono-Regular.ttf"),
    include_bytes!("../assets/fonts/OpenMono-Bold.ttf"),
    include_bytes!("../assets/fonts/OpenMono-Italic.ttf"),
];

struct Scan {
    root: PathBuf,
    files: Vec<PathBuf>,
    groups: Vec<workspace::FileGroup>,
    repo: Repo,
}

struct FilePrompt {
    target: workspace::FileTarget,
    new_name: Option<TextEdit>,
}

#[derive(Default)]
struct Git {
    section: Section,
    listing: Listing,
    loading: Option<Receiver<Result<Listing, String>>>,
    detail: Option<Receiver<Result<Report, String>>>,
    error: String,
    limit: usize,
}

impl Git {
    fn busy(&self) -> bool {
        self.loading.is_some() || self.detail.is_some()
    }
}

struct Report {
    item: Item,
    edit: TextEdit,
    added: usize,
    removed: usize,
    marks: Vec<(usize, usize, char)>,
}

impl Report {
    fn new(item: Item, body: String) -> Self {
        let mut added = 0;
        let mut removed = 0;
        let mut marks = Vec::new();
        let mut offset = 0;
        let mut in_hunk = false;
        for line in body.split_inclusive('\n') {
            let end = offset + line.len();
            if line.starts_with("diff --git ") {
                in_hunk = false;
            } else if line.starts_with("@@ ") || line.starts_with("@@@ ") {
                in_hunk = true;
                marks.push((offset, end - 1, '@'));
            } else if in_hunk && line.starts_with(['+', '-']) {
                let kind = line.as_bytes()[0] as char;
                if kind == '+' {
                    added += 1;
                } else {
                    removed += 1;
                }
                marks.push((offset, end - usize::from(line.ends_with('\n')), kind));
            }
            offset = end;
        }
        let mut edit = TextEdit::new(if body.trim().is_empty() {
            "No changes to display".into()
        } else {
            body
        });
        edit.set_selection(0, 0);
        Self {
            item,
            edit,
            added,
            removed,
            marks,
        }
    }
}

struct Tab {
    path: PathBuf,
    kind: FileKind,
    code: TextEdit,
    original: String,
    preview: bool,
    image: Option<rune::Image>,
    inline_images: Rc<RefCell<HashMap<PathBuf, rune::Image>>>,
}

impl Tab {
    fn open(path: &Path, cache: Option<&rune::ImageCache>) -> std::io::Result<Self> {
        let source = if FileKind::for_path(path) == FileKind::Image {
            if !path.is_file() {
                return Err(std::io::Error::other("Image not found"));
            }
            String::new()
        } else {
            workspace::read(path)?
        };
        let mut tab = Self::new(path.to_owned(), source);
        if let Some(cache) = cache {
            tab.load_image(cache);
        }
        Ok(tab)
    }

    fn load_image(&mut self, cache: &rune::ImageCache) {
        self.image = match self.kind {
            FileKind::Svg => Some(cache.svg(self.code.text.as_bytes(), 1024., 2.)),
            FileKind::Image => Some(cache.file(&self.path, 1024., 2.)),
            _ => None,
        };
    }

    fn new(path: PathBuf, source: String) -> Self {
        let kind = FileKind::for_path(&path);
        let mut code = TextEdit::new(source.clone());
        code.set_selection(0, 0);
        Self {
            path,
            kind,
            code,
            original: source,
            preview: kind.is_image(),
            image: None,
            inline_images: Rc::default(),
        }
    }

    fn dirty(&self) -> bool {
        self.code.text != self.original
    }

    fn name(&self) -> String {
        self.path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Untitled")
            .to_owned()
    }
}

enum Panel {
    Files,
    Overview,
    Skim {
        group: usize,
        position: usize,
        tab: Box<Tab>,
    },
    Report(Box<Report>),
}

struct State {
    file_prompt: Option<FilePrompt>,
    trashing: Option<PathBuf>,
    root: Option<PathBuf>,
    files: Rc<Vec<PathBuf>>,
    images: Option<Rc<rune::ImageCache>>,
    image_changed: Arc<AtomicBool>,
    git: Option<Git>,
    sidebar: bool,
    finding: bool,
    tree: Vec<workspace::TreeEntry>,
    expanded: HashSet<PathBuf>,
    repo: Repo,
    tabs: Vec<Tab>,
    active: usize,
    search: TextEdit,
    find: TextEdit,
    number: TextEdit,
    groups: Vec<workspace::FileGroup>,
    panel: Panel,
    pending: Option<Receiver<Scan>>,
    updates: Option<Receiver<Result<Option<update::Ready>, String>>>,
    ready_update: Option<update::Ready>,
    notice: String,
    manual_check: bool,
    limit: usize,
}

fn spawn<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(task());
    });
    receive
}

fn file_dialog(title: &str, directory: Option<PathBuf>) -> FileDialogOptions {
    FileDialogOptions {
        title: title.into(),
        directory,
        confirm_label: Some("Open".into()),
        ..FileDialogOptions::default()
    }
}

impl State {
    fn empty() -> Self {
        Self {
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

    fn new() -> Self {
        let mut state = Self::empty();
        if std::env::var_os("IDE_NO_UPDATE").is_none() {
            state.check_updates();
        }
        if let Some(path) = std::env::args_os()
            .nth(1)
            .and_then(|p| PathBuf::from(p).canonicalize().ok())
        {
            if path.is_file() {
                state.open_file(path.clone());
                state.root = path.parent().map(Path::to_path_buf);
            } else {
                state.root = Some(path);
            }
            if let Some(root) = state.root.clone() {
                state.start_scan(root);
            }
        }
        state
    }

    fn any_dirty(&self) -> bool {
        self.tabs.iter().any(Tab::dirty)
    }

    fn active_tab(&self) -> Option<&Tab> {
        match &self.panel {
            Panel::Skim { tab, .. } => Some(tab),
            Panel::Files => self.tabs.get(self.active),
            _ => None,
        }
    }

    fn overview(&mut self) {
        if self.root.is_some() {
            self.git = None;
            self.finding = false;
            self.panel = Panel::Overview;
            self.notice.clear();
        }
    }

    fn skim(&mut self, group: usize, position: usize) {
        let Some(index) = self.groups.get(group).and_then(|g| g.indices.get(position)) else {
            return;
        };
        let path = &self.files[*index];
        let mut tab = if let Some(open) = self.tabs.iter().find(|tab| &tab.path == path) {
            let mut copy = Tab::new(path.clone(), open.code.text.clone());
            copy.image = open.image.clone();
            if copy.kind == FileKind::Svg
                && let Some(cache) = &self.images
            {
                copy.load_image(cache);
            }
            copy
        } else {
            match Tab::open(path, self.images.as_deref()) {
                Ok(tab) => tab,
                Err(error) => {
                    self.notice = format!("{}: {error}", path.display());
                    return;
                }
            }
        };
        tab.preview = tab.kind != FileKind::Text;
        self.panel = Panel::Skim {
            group,
            position,
            tab: Box::new(tab),
        };
        self.notice.clear();
    }

    fn step_skim(&mut self, delta: isize) {
        if let Panel::Skim {
            group, position, ..
        } = self.panel
        {
            let count = self.groups[group].indices.len();
            self.skim(
                group,
                (position as isize + delta).rem_euclid(count as isize) as usize,
            );
        }
    }

    fn keep_skim(&mut self) {
        if let Panel::Skim { tab, .. } = &self.panel {
            let path = tab.path.clone();
            self.open_file(path);
        }
    }

    fn check_updates(&mut self) {
        if self.updates.is_none() && self.ready_update.is_none() {
            self.updates = Some(spawn(update::check));
        }
    }

    fn update_action(&mut self, tx: &mut Tx) {
        if let Some(update) = &self.ready_update {
            if self.any_dirty()
                || self.trashing.is_some()
                || self.pending.is_some()
                || self.git.as_ref().is_some_and(Git::busy)
            {
                self.notice = "Finish pending work and save edits before restarting".into();
                return;
            }
            let target = self
                .active_tab()
                .map(|tab| tab.path.clone())
                .or_else(|| self.root.clone());
            if let Err(e) = update.install(target.as_deref()) {
                self.notice = e;
            }
        } else {
            self.manual_check = true;
            self.notice = "Checking for updates…".into();
            self.check_updates();
            tx.wake_at(tx.clock() + 0.1);
        }
    }

    fn start_scan(&mut self, root: PathBuf) {
        let scan = root.clone();
        self.pending = Some(spawn(move || {
            let files = workspace::index(&scan);
            let repo = tools::detect_repo(&scan);
            let groups = workspace::groups(&files);
            Scan {
                root: scan,
                files,
                groups,
                repo,
            }
        }));
    }

    /// Adopts a chosen folder. Only call after confirming that unsaved tabs may be discarded.
    fn accept_folder(&mut self, root: PathBuf) {
        self.file_prompt = None;
        let root = root.canonicalize().unwrap_or(root);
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
        }
        self.root = Some(root.clone());
        self.notice.clear();
        self.start_scan(root);
    }

    fn rebuild_tree(&mut self) {
        self.tree = match &self.root {
            Some(root) => workspace::tree(&self.files, root, "", &self.expanded),
            None => Vec::new(),
        };
    }

    fn prompt_file(&mut self, path: PathBuf, rename: bool, tx: &mut Tx) {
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
        let new_name = rename.then(|| {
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
            edit
        });
        self.notice.clear();
        self.file_prompt = Some(FilePrompt { target, new_name });
        tx.focus(
            if rename {
                "rename-input"
            } else {
                "cancel-file"
            },
            false,
        );
    }

    fn rename_file(&mut self, target: &workspace::FileTarget, name: &str) -> std::io::Result<()> {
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

    fn close_clean_file(&mut self, path: &Path) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.path == path && !tab.dirty())
        {
            self.remove_tab(index);
        }
    }

    fn refresh_files(&mut self, tx: &mut Tx) {
        if let Some(section) = self.git.as_ref().map(|git| git.section) {
            self.load_section(section, tx);
        }
        if self.root.is_some() {
            self.refresh(tx);
        }
    }

    fn confirm_file(&mut self, tx: &mut Tx) {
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
                    s.refresh_files(tx);
                }
                Err(error) => s.notice = error.to_string(),
            }
        }) {
            self.trashing = None;
            self.notice = error.to_string();
        }
    }

    fn open_file(&mut self, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        if let Some(index) = self.tabs.iter().position(|tab| tab.path == path) {
            self.select_tab(index);
            return;
        }
        match Tab::open(&path, self.images.as_deref()) {
            Ok(tab) => {
                self.tabs.push(tab);
                self.select_tab(self.tabs.len() - 1);
            }
            Err(error) => self.notice = format!("{}: {error}", path.display()),
        }
    }

    fn follow_link(&mut self, target: &str, tx: &mut Tx) {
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

    fn open_many(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            self.open_file(path);
        }
    }

    fn select_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            if let Some(git) = &mut self.git {
                git.detail = None;
            }
            self.finding = false;
            self.active = index;
            self.panel = Panel::Files;
            self.notice.clear();
        }
    }

    fn remove_tab(&mut self, index: usize) {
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

    fn close_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        if tab.dirty() {
            let name = tab.name();
            if !tools::confirm(&format!("Discard unsaved changes to {name}?")) {
                return;
            }
        }
        self.remove_tab(index);
        self.notice.clear();
    }

    fn close_active(&mut self) {
        match self.panel {
            Panel::Skim { .. } => self.overview(),
            Panel::Report(..) | Panel::Overview => self.panel = Panel::Files,
            Panel::Files => self.close_tab(self.active),
        }
    }

    fn next_tab(&mut self, _: &mut Tx) {
        if !self.tabs.is_empty() {
            self.select_tab((self.active + 1) % self.tabs.len());
        }
    }

    fn prev_tab(&mut self, _: &mut Tx) {
        if !self.tabs.is_empty() {
            self.select_tab((self.active + self.tabs.len() - 1) % self.tabs.len());
        }
    }

    fn save(&mut self) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if !tab.dirty() {
            return;
        }
        let path = tab.path.clone();
        let original = tab.original.clone();
        let text = tab.code.text.clone();
        let name = tab.name();
        match workspace::save(&path, &original, &text) {
            Ok(()) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.original = text;
                }
                self.notice = format!("Saved {name}");
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn discard_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.code = TextEdit::new(tab.original.clone());
        tab.preview = false;
    }

    fn discard_active(&mut self) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if !tab.dirty() {
            return;
        }
        let name = tab.name();
        if tools::confirm(&format!("Discard unsaved changes to {name}?")) {
            self.discard_tab(self.active);
            self.notice.clear();
        }
    }

    fn toggle_preview(&mut self) {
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

    fn quick_open(&mut self, tx: &mut Tx) {
        self.sidebar = true;
        self.git = None;
        tx.focus("search", true);
    }

    fn show_find(&mut self, tx: &mut Tx) {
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

    fn toggle_sidebar(&mut self) {
        self.sidebar = !self.sidebar;
    }

    fn open_match(&mut self, tx: &mut Tx) {
        let query = self.search.text.trim();
        let Some(root) = &self.root else { return };
        if query.is_empty() {
            return;
        }
        if let Some(entry) = workspace::tree(&self.files, root, query, &self.expanded)
            .into_iter()
            .find(|entry| !entry.dir)
        {
            self.open_file(entry.path);
            if self.notice.is_empty() {
                self.search = TextEdit::new("");
                tx.focus("editor", false);
            }
        }
    }

    fn toggle_dir(&mut self, path: PathBuf) {
        if !self.expanded.remove(&path) {
            self.expanded.insert(path);
        }
        self.rebuild_tree();
    }

    fn choose(&mut self, tx: &mut Tx) {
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

    fn choose_files(&mut self, tx: &mut Tx) {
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

    fn refresh(&mut self, tx: &mut Tx) {
        let Some(root) = self.root.clone() else {
            self.choose(tx);
            return;
        };
        self.notice.clear();
        self.start_scan(root);
        tx.wake_at(tx.clock() + 0.1);
    }

    fn toggle_git(&mut self, tx: &mut Tx) {
        self.sidebar = true;
        if self.git.take().is_none() {
            self.load_section(Section::Changes, tx);
        } else if matches!(self.panel, Panel::Report(..)) {
            self.panel = Panel::Files;
        }
    }

    fn load_section(&mut self, section: Section, tx: &mut Tx) {
        let Some(root) = self.root.clone().filter(|_| self.repo.is_git) else {
            return;
        };
        let mut git = Git {
            section,
            limit: 150,
            ..Git::default()
        };
        if let Some(old) = self.git.take() {
            git.listing.branch = old.listing.branch;
        }
        git.loading = Some(spawn(move || section.load(&tools::worktree(&root)?)));
        self.git = Some(git);
        self.notice.clear();
        tx.wake_at(tx.clock() + 0.1);
    }

    fn inspect(&mut self, item: Item, tx: &mut Tx) {
        let (Some(root), Some(git)) = (self.root.clone(), &mut self.git) else {
            return;
        };
        git.error.clear();
        git.detail = Some(spawn(move || {
            let body = item.target.load(&tools::worktree(&root)?)?;
            Ok(Report::new(item, body))
        }));
        tx.wake_at(tx.clock() + 0.1);
    }

    fn view_request(&mut self, tx: &mut Tx) {
        let Some(host) = self.repo.host else { return };
        let Ok(number @ 1..) = self
            .number
            .text
            .trim()
            .trim_start_matches(['#', '!'])
            .parse::<u64>()
        else {
            self.notice = "Enter a positive request number".into();
            return;
        };
        self.inspect(
            Item {
                title: format!("{} #{number}", host.request_name()),
                detail: host.name().into(),
                target: Target::Request(host, number),
            },
            tx,
        );
    }

    fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.image_changed.swap(false, Ordering::Relaxed);
        if let Some(scan) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.notice.clear();
            if matches!(self.panel, Panel::Skim { .. }) {
                self.panel = Panel::Overview;
            }
            self.groups = scan.groups;
            self.root = Some(scan.root);
            self.files = Rc::new(scan.files);
            if scan.repo != self.repo {
                self.git = None;
            }
            self.repo = scan.repo;
            self.rebuild_tree();
            changed = true;
        }
        if let Some(git) = &mut self.git {
            if let Some(result) = git.loading.as_ref().and_then(|r| r.try_recv().ok()) {
                git.loading = None;
                match result {
                    Ok(listing) => git.listing = listing,
                    Err(e) => git.error = e,
                }
                changed = true;
            }
            if let Some(result) = git.detail.as_ref().and_then(|r| r.try_recv().ok()) {
                git.detail = None;
                match result {
                    Ok(report) => {
                        self.panel = Panel::Report(Box::new(report));
                        self.finding = false;
                        self.notice.clear();
                    }
                    Err(e) => git.error = e,
                }
                changed = true;
            }
        }
        if let Some(result) = self.updates.as_ref().and_then(|r| r.try_recv().ok()) {
            self.updates = None;
            let status = match result {
                Ok(Some(update)) => {
                    let status = format!("v{} ready", update.version);
                    self.ready_update = Some(update);
                    status
                }
                Ok(None) => "Up to date".into(),
                Err(error) => error,
            };
            if self.manual_check {
                self.notice = status;
                self.manual_check = false;
            }
            changed = true;
        }
        if self.pending.is_some()
            || self.updates.is_some()
            || self.git.as_ref().is_some_and(Git::busy)
        {
            tx.wake_at(clock + 0.1);
        }
        changed
    }

    fn editor_mut(&mut self) -> Option<&mut TextEdit> {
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

    fn next(&mut self, tx: &mut Tx) {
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

    fn leave(&mut self, _: &mut Tx) {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let dir = PathBuf::from(home).join("Library/Application Support/ide/Recovery");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        use std::io::Write;
        for tab in self.tabs.iter().filter(|tab| tab.dirty()) {
            if let Ok(mut file) = tempfile::Builder::new().prefix("edit-").tempfile_in(&dir) {
                let _ = file.write_all(tab.code.text.as_bytes());
                let _ = file.keep();
            }
        }
    }
}

fn main() {
    let spec = AppSpec {
        min_size: Some((860., 480.)),
        fonts: FONTS,
        families: ("system-ui", "OpenMono"),
        setup: Some(|s: &mut State, wake| {
            let changed = s.image_changed.clone();
            let cache = Rc::new(rune::ImageCache::new(Arc::new(move || {
                changed.store(true, Ordering::Relaxed);
                wake();
            })));
            for tab in &mut s.tabs {
                tab.load_image(&cache);
            }
            s.images = Some(cache);
        }),
        poll: Some(State::poll),
        ..AppSpec::new("ide", (1180., 760.), State::new, ui::view)
    };
    let mut app = rune::App::new(spec)
        .titlebar(Titlebar::new(52.))
        .on_close(State::leave)
        .on_quit(State::leave);
    app = app.menu_item(MenuItem::new(
        "Check for Updates…",
        |s: &mut State, tx: &mut Tx| {
            if s.ready_update.is_some() {
                s.notice = "Update ready. Choose Install & Relaunch in the sidebar.".into();
            } else {
                s.update_action(tx);
            }
        },
    ));
    type Action = fn(&mut State, &mut Tx);
    let commands: [(&str, Option<&str>, &str, &str, Action); 15] = [
        (
            "Toggle Sidebar",
            Some("cmd+ctrl+s"),
            "sidebar",
            "View",
            |s, _| s.toggle_sidebar(),
        ),
        (
            "Project Overview",
            Some("cmd+1"),
            "overview",
            "View",
            |s, _| s.overview(),
        ),
        (
            "Previous File in Group",
            Some("cmd+["),
            "skim-prev",
            "View",
            |s, _| s.step_skim(-1),
        ),
        (
            "Next File in Group",
            Some("cmd+]"),
            "skim-next",
            "View",
            |s, _| s.step_skim(1),
        ),
        ("Keep in Tabs", Some("cmd+enter"), "keep", "View", |s, _| {
            s.keep_skim()
        }),
        ("Open Folder…", Some("cmd+o"), "open", "File", State::choose),
        (
            "Open File(s)…",
            Some("cmd+shift+o"),
            "open-files",
            "File",
            State::choose_files,
        ),
        ("Save", Some("cmd+s"), "save", "File", |s, _| s.save()),
        ("Close Tab", Some("cmd+w"), "close-tab", "File", |s, _| {
            s.close_active()
        }),
        ("Refresh Folder", None, "refresh", "File", State::refresh),
        ("Find…", Some("cmd+f"), "find", "Edit", State::show_find),
        ("Find Next", Some("cmd+g"), "next", "Edit", State::next),
        (
            "Quick Open…",
            Some("cmd+p"),
            "search",
            "Edit",
            State::quick_open,
        ),
        (
            "Next Tab",
            Some("ctrl+tab"),
            "next-tab",
            "View",
            State::next_tab,
        ),
        (
            "Previous Tab",
            Some("ctrl+shift+tab"),
            "prev-tab",
            "View",
            State::prev_tab,
        ),
    ];
    for (title, key, id, menu, action) in commands {
        let mut item = MenuItem::new(title, action).id(id).menu(menu);
        if let Some(key) = key {
            item = item.key_equivalent(key.parse::<Shortcut>().unwrap());
        }
        app = app.menu_item(item);
    }
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State::empty()
    }

    #[test]
    fn rename_preserves_changes_and_save_uses_new_path() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().canonicalize().unwrap().join("original.txt");
        std::fs::write(&old, "draft").unwrap();
        let mut s = state();
        s.open_file(old.clone());
        s.tabs[0].code.insert("new ");
        let target = workspace::FileTarget::new(old.clone()).unwrap();
        s.rename_file(&target, "renamed.md").unwrap();
        let new = old.with_file_name("renamed.md");
        assert_eq!(s.tabs[0].path, new);
        assert!(s.tabs[0].kind == FileKind::Markdown);
        assert!(s.tabs[0].dirty());
        s.close_clean_file(&new);
        assert_eq!(s.tabs.len(), 1);
        s.save();
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "new draft");
        assert!(!old.exists());
        s.close_clean_file(&new);
        assert!(s.tabs.is_empty());
    }

    #[test]
    fn diff_counts_exclude_headers_and_keep_lines_starting_with_signs() {
        let item = Item {
            title: "Test".into(),
            target: Target::Commit("abc1234".into()),
            detail: String::new(),
        };
        let body = "Title\n--- a/path\n+++ b/path\n@@ -1 +1 @@\n--- old\n+++ new\ndiff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1 +1,2 @@\n+more";
        let report = Report::new(item, body.into());
        assert_eq!((report.added, report.removed), (2, 1));
        assert_eq!(report.marks.len(), 5);
    }

    #[test]
    fn skimming_wraps_and_keeps_unsaved_tabs_intact() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for name in ["a.md", "b.markdown"] {
            std::fs::write(root.join(name), "original").unwrap();
        }
        let mut s = state();
        s.files = Rc::new(workspace::index(&root));
        s.groups = workspace::groups(&s.files);
        s.root = Some(root.clone());
        s.open_file(root.join("a.md"));
        s.tabs[0].code.insert("edited ");
        s.overview();
        s.skim(0, 0);
        assert_eq!(s.active_tab().unwrap().code.text, "edited original");
        assert!(s.active_tab().unwrap().preview);
        s.step_skim(-1);
        assert_eq!(s.active_tab().unwrap().name(), "b.markdown");
        assert_eq!(s.tabs.len(), 1);
        s.keep_skim();
        assert_eq!(s.tabs.len(), 2);
        assert!(s.tabs[0].dirty());
        s.skim(0, 0);
        s.keep_skim();
        assert_eq!(s.tabs.len(), 2);
        assert_eq!(s.active_tab().unwrap().code.text, "edited original");
    }

    #[test]
    fn image_tabs_are_read_only_and_keep_edits_in_other_tabs() {
        let mut s = state();
        s.tabs.push(Tab::new("draft".into(), "draft".into()));
        s.tabs[0].code.insert("new ");
        s.open_file("assets/ide.png".into());
        let image = s.active_tab().unwrap();
        assert!(image.preview && image.code.text.is_empty() && !image.dirty());
        s.close_active();
        assert_eq!(s.active_tab().unwrap().code.text, "new draft");
    }

    #[test]
    fn opens_multiple_tabs_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, "alpha").unwrap();
        std::fs::write(&b, "beta").unwrap();
        let mut s = state();
        s.open_many(vec![a.clone(), b.clone()]);
        assert_eq!(s.tabs.len(), 2);
        assert_eq!(s.active, 1);
        assert_eq!(s.active_tab().unwrap().path, b.canonicalize().unwrap());

        s.open_file(a.clone());
        assert_eq!(s.tabs.len(), 2, "reopening focuses the existing tab");
        assert_eq!(s.active, 0);
        assert_eq!(s.active_tab().unwrap().code.text, "alpha");
    }

    #[test]
    fn dirty_tabs_stay_independent_and_discard_restores_original() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, "alpha").unwrap();
        std::fs::write(&b, "beta").unwrap();
        let mut s = state();
        s.open_many(vec![a, b]);
        s.tabs[0].code = TextEdit::new("changed");
        assert!(s.tabs[0].dirty());
        assert!(!s.tabs[1].dirty());
        assert!(s.any_dirty());
        assert!(s.active_tab().unwrap().code.text == "beta");

        s.discard_tab(0);
        assert!(!s.any_dirty());
        assert_eq!(s.tabs[0].code.text, "alpha");
    }

    #[test]
    fn closing_tabs_keeps_the_active_tab_in_range() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<_> = (0..3)
            .map(|i| {
                let path = dir.path().join(format!("{i}.txt"));
                std::fs::write(&path, i.to_string()).unwrap();
                path
            })
            .collect();
        let mut s = state();
        s.open_many(files);
        assert_eq!(s.active, 2);
        s.remove_tab(2);
        assert_eq!(s.active, 1);
        assert_eq!(s.active_tab().unwrap().name(), "1.txt");
        s.remove_tab(0);
        assert_eq!(s.active, 0);
        assert_eq!(s.active_tab().unwrap().name(), "1.txt");
        s.remove_tab(0);
        assert!(s.tabs.is_empty());
        assert_eq!(s.active, 0);
    }
}
