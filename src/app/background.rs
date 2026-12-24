use super::review::Git;
use super::state::{Panel, State};
use crate::update;
use rune::Tx;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;

pub(super) fn spawn<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(task());
    });
    receive
}

impl State {
    pub(super) fn check_updates(&mut self) {
        if self.updates.is_none() && self.ready_update.is_none() {
            self.updates = Some(spawn(update::check));
        }
    }

    pub(super) fn update_action(&mut self, tx: &mut Tx) {
        if let Some(update) = &self.ready_update {
            if self.any_dirty()
                || self.switching.is_some()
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
            self.check_updates();
            tx.wake_at(tx.clock() + 0.1);
        }
    }

    pub(super) fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.image_changed.swap(false, Ordering::Relaxed);
        if let Some(result) = self.switching.as_ref().and_then(|r| r.try_recv().ok()) {
            self.switching = None;
            match result {
                Ok(()) => {
                    if matches!(self.panel, Panel::Report(_)) {
                        self.panel = Panel::Files;
                    }
                    self.refresh_files(tx);
                }
                Err(error) => {
                    if let Some(git) = &mut self.git {
                        git.error = error;
                    } else {
                        self.append_notice(&error);
                    }
                }
            }
            changed = true;
        }
        if self.tree_query != self.search.text {
            self.rebuild_tree();
            changed = true;
        }
        if let Some(result) = self.recovery_check.as_ref().and_then(|r| r.try_recv().ok()) {
            self.recovery_check = None;
            match result {
                Ok(path) => self.recovery = path,
                Err(e) => self.append_notice(&format!("Cannot check recovery: {e}")),
            }
            changed = true;
        }
        if let Some(scan) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.apply_scan(scan);
            changed = true;
        }
        self.poll_folder(clock, tx);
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
                self.append_notice(&status);
                self.manual_check = false;
            }
            changed = true;
        }
        if self.pending.is_some()
            || self.switching.is_some()
            || self.recovery_check.is_some()
            || self.updates.is_some()
            || self.git.as_ref().is_some_and(Git::busy)
        {
            tx.wake_at(clock + 0.1);
        }
        changed
    }
}
