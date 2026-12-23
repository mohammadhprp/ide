#![forbid(unsafe_code)]

mod tools;
mod ui;
mod update;
mod workspace;

use rune::{AppSpec, MenuItem, Shortcut, TextEdit, Titlebar, Tx};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use tools::Report;

enum Loaded {
    Folder(PathBuf, Vec<PathBuf>),
    Report(String, String),
}

struct State {
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    path: Option<PathBuf>,
    code: TextEdit,
    original: String,
    search: TextEdit,
    find: TextEdit,
    number: TextEdit,
    preview: bool,
    report: Option<(String, TextEdit)>,
    pending: Option<Receiver<Result<Loaded, String>>>,
    updates: Option<Receiver<Result<Option<update::Ready>, String>>>,
    ready_update: Option<update::Ready>,
    notice: String,
    update_status: String,
    limit: usize,
}

fn spawn<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(task());
    });
    receive
}

impl State {
    fn new() -> Self {
        let mut state = Self {
            root: None,
            files: vec![],
            path: None,
            code: TextEdit::new(""),
            original: String::new(),
            search: TextEdit::new(""),
            find: TextEdit::new(""),
            number: TextEdit::new(""),
            preview: false,
            report: None,
            pending: None,
            updates: None,
            ready_update: None,
            notice: String::new(),
            update_status: String::new(),
            limit: 150,
        };
        if std::env::var_os("IDE_NO_UPDATE").is_none() {
            state.check_updates();
        }
        if let Some(path) = std::env::args_os().nth(1).and_then(|p| PathBuf::from(p).canonicalize().ok()) {
            let root = if path.is_file() {
                state.open(path.clone());
                path.parent().unwrap().to_owned()
            } else {
                path
            };
            state.root = Some(root.clone());
            state.pending = Some(spawn(move || Ok(Loaded::Folder(root.clone(), workspace::index(&root)))));
        }
        state
    }

    fn check_updates(&mut self) {
        if self.updates.is_none() && self.ready_update.is_none() {
            self.update_status = "Checking for updates…".into();
            self.updates = Some(spawn(update::check));
        }
    }

    fn update_action(&mut self, tx: &mut Tx) {
        if let Some(update) = &self.ready_update {
            if self.dirty() || self.pending.is_some() {
                self.notice = "Finish pending work and save edits before restarting".into();
                return;
            }
            if let Err(e) = update.install(self.path.as_deref().or(self.root.as_deref())) {
                self.notice = e;
            }
        } else {
            self.check_updates();
            tx.wake_at(tx.clock() + 0.1);
        }
    }

    fn dirty(&self) -> bool {
        self.code.text != self.original
    }

    fn ready(&mut self) -> bool {
        if self.dirty() {
            self.notice = "Save or discard your edits first".into();
            return false;
        }
        self.pending.is_none()
    }

    fn open(&mut self, path: PathBuf) {
        if !self.ready() {
            return;
        }
        match workspace::read(&path) {
            Ok(source) => {
                self.original = source.clone();
                self.code = TextEdit::new(source);
                self.path = Some(path);
                self.report = None;
                self.preview = false;
                self.notice.clear();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn save(&mut self) {
        if let Some(path) = &self.path && self.dirty() {
            match workspace::save(path, &self.original, &self.code.text) {
                Ok(()) => {
                    self.original.clone_from(&self.code.text);
                    self.notice = "Saved".into();
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
    }

    fn choose(&mut self, tx: &mut Tx) {
        if !self.ready() {
            return;
        }
        self.pending = Some(spawn(|| {
            let chosen = tools::run(std::path::Path::new("/"), "/usr/bin/osascript",
                &["-e", "POSIX path of (choose folder with prompt \"Open a folder in ide\")"])?;
            let root = PathBuf::from(chosen.trim_end_matches('\n'));
            let files = workspace::index(&root);
            Ok(Loaded::Folder(root, files))
        }));
        tx.wake_at(tx.clock() + 0.1);
    }

    fn load(&mut self, title: &'static str, action: impl FnOnce(&std::path::Path) -> Result<String, String> + Send + 'static, tx: &mut Tx) {
        let Some(root) = self.root.clone() else { return };
        if self.pending.is_some() {
            return;
        }
        self.pending = Some(spawn(move || {
            let output = action(&root)?;
            Ok(Loaded::Report(title.into(), output))
        }));
        tx.wake_at(tx.clock() + 0.1);
    }

    fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.notice.clear();
            match result {
                Ok(Loaded::Folder(root, files)) if !self.dirty() => {
                    if self.root.as_ref() != Some(&root) {
                        self.path = None;
                        self.original.clear();
                        self.code = TextEdit::new("");
                        self.report = None;
                        self.preview = false;
                    }
                    self.root = Some(root);
                    self.files = files;
                    self.search = TextEdit::new("");
                    self.limit = 150;
                }
                Ok(Loaded::Folder(..)) => self.notice = "Save your edits and open the folder again".into(),
                Ok(Loaded::Report(title, body)) => {
                    self.report = Some((title, TextEdit::new(if body.trim().is_empty() {
                        String::from("No results")
                    } else { body })));
                }
                Err(e) => self.notice = e,
            }
            changed = true;
        }
        if let Some(result) = self.updates.as_ref().and_then(|r| r.try_recv().ok()) {
            self.updates = None;
            self.update_status = match result {
                Ok(Some(update)) => {
                    let status = format!("v{} ready", update.version);
                    self.ready_update = Some(update);
                    status
                }
                Ok(None) => "Up to date".into(),
                Err(error) => error,
            };
            changed = true;
        }
        if self.pending.is_some() || self.updates.is_some() {
            tx.wake_at(clock + 0.1);
        }
        changed
    }

    fn next(&mut self, tx: &mut Tx) {
        let needle = self.find.text.as_str();
        if needle.is_empty() {
            return;
        }
        let edit = match &mut self.report {
            Some((_, report)) => report,
            None => &mut self.code,
        };
        let from = edit.range().1;
        if let Some(i) = edit.text[from..].find(needle).map(|i| i + from).or_else(|| edit.text.find(needle)) {
            edit.set_selection(i, i + needle.len());
            self.preview = false;
            self.notice.clear();
            tx.focus("editor", false);
        } else {
            self.notice = "No match".into();
        }
    }

    fn leave(&mut self, _: &mut Tx) {
        if self.dirty() {
            let Some(home) = std::env::var_os("HOME") else { return };
            let dir = PathBuf::from(home).join("Library/Application Support/ide/Recovery");
            if std::fs::create_dir_all(&dir).is_ok() {
                use std::io::Write;
                if let Ok(mut f) = tempfile::Builder::new().prefix("edit-").tempfile_in(dir) {
                    let _ = f.write_all(self.code.text.as_bytes());
                    let _ = f.keep();
                }
            }
        }
    }
}

fn main() {
    let spec = AppSpec {
        min_size: Some((860., 480.)),
        families: ("system-ui", "ui-monospace"),
        poll: Some(State::poll),
        ..AppSpec::new("ide", (1180., 760.), State::new, ui::view)
    };
    let mut app = rune::App::new(spec)
        .titlebar(Titlebar::new(52.))
        .on_close(State::leave)
        .on_quit(State::leave);
    app = app.menu_item(MenuItem::new("Check for Updates…", |s: &mut State, tx: &mut Tx| {
        if s.ready_update.is_some() {
            s.notice = "Update downloaded. Choose Install & Relaunch below.".into();
        } else {
            s.update_action(tx);
        }
    }));
    type Action = fn(&mut State, &mut Tx);
    let commands: [(&str, &str, &str, Action); 5] = [
        ("Open Folder…", "cmd+o", "open", State::choose),
        ("Save", "cmd+s", "save", |s, _| s.save()),
        ("Find…", "cmd+f", "find", |_, tx| { tx.focus("find", true); }),
        ("Find Next", "cmd+g", "next", State::next),
        ("Quick Open…", "cmd+p", "search", |_, tx| { tx.focus("search", true); }),
    ];
    for (title, key, id, action) in commands {
        let item = MenuItem::new(title, action).id(id).menu("File");
        app = app.menu_item(item.key_equivalent(key.parse::<Shortcut>().unwrap()));
    }
    app.run();
}
