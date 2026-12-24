use super::background::spawn;
use super::state::{Panel, State};
use crate::tools;
use crate::tools::{Item, Listing, Section, Target};
use rune::{TextEdit, Tx};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct Git {
    pub(super) collapsed: HashSet<(bool, String)>,
    pub(super) section: Section,
    pub(super) listing: Listing,
    pub(super) loading: Option<Receiver<Result<Listing, String>>>,
    pub(super) detail: Option<Receiver<Result<Report, String>>>,
    pub(super) error: String,
    pub(super) limit: usize,
}

impl Git {
    pub(super) fn busy(&self) -> bool {
        self.loading.is_some() || self.detail.is_some()
    }
}

pub(super) struct Report {
    pub(super) item: Item,
    pub(super) edit: TextEdit,
    pub(super) added: usize,
    pub(super) removed: usize,
    pub(super) marks: Vec<(usize, usize, char)>,
}

impl Report {
    pub(super) fn new(item: Item, body: String) -> Self {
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

impl State {
    pub(super) fn refresh_changes(&mut self) {
        let (Some(root), Some(git)) = (self.root.clone(), &mut self.git) else {
            return;
        };
        if !matches!(git.section, Section::Requests(_)) {
            let section = git.section;
            let path = root.clone();
            git.loading = Some(spawn(move || section.load(&tools::worktree(&path)?)));
        }
        if git.detail.is_none()
            && let Panel::Report(report) = &self.panel
            && matches!(report.item.target, Target::File { .. })
        {
            git.detail = Some(Self::load_report(root, report.item.clone()));
        }
    }

    pub(super) fn switch_branch(&mut self, branch: String, tx: &mut Tx) {
        let Some(git) = &self.git else { return };
        if self.switching.is_some() || !git.listing.branches.contains(&branch) {
            return;
        }
        if self.any_dirty() || self.trashing.is_some() || self.file_prompt.is_some() {
            self.notice = "Finish file operations and save edits before switching branches".into();
            return;
        }
        let root = git.listing.root.clone();
        self.switching = Some(spawn(move || tools::switch_branch(&root, &branch)));
        tx.wake_at(tx.clock() + 0.1);
    }

    pub(super) fn toggle_git(&mut self, tx: &mut Tx) {
        self.sidebar = true;
        if self.git.take().is_none() {
            self.load_section(Section::Changes, tx);
        } else if matches!(self.panel, Panel::Report(..)) {
            self.panel = Panel::Files;
        }
    }

    pub(super) fn load_section(&mut self, section: Section, tx: &mut Tx) {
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
            git.listing.branches = old.listing.branches;
            git.listing.root = old.listing.root;
            git.collapsed = old.collapsed;
        }
        git.loading = Some(spawn(move || section.load(&tools::worktree(&root)?)));
        self.git = Some(git);
        tx.wake_at(tx.clock() + 0.1);
    }

    pub(super) fn inspect(&mut self, item: Item, tx: &mut Tx) {
        let (Some(root), Some(git)) = (self.root.clone(), &mut self.git) else {
            return;
        };
        git.error.clear();
        git.detail = Some(Self::load_report(root, item));
        tx.wake_at(tx.clock() + 0.1);
    }

    fn load_report(root: PathBuf, item: Item) -> Receiver<Result<Report, String>> {
        spawn(move || {
            let body = item.target.load(&tools::worktree(&root)?)?;
            Ok(Report::new(item, body))
        })
    }

    pub(super) fn view_request(&mut self, tx: &mut Tx) {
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
}
