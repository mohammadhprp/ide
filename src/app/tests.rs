use super::folder::Scan;
use super::recovery;
use super::review::{Git, Report};
use super::state::{Panel, State};
use super::tab::Tab;
use crate::tools::{Item, Section, Target};
use crate::workspace::FileKind;
use crate::{tools, workspace};
use rune::{TextEdit, Tx};
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;

fn state() -> State {
    State::empty()
}

fn scan(s: &mut State, root: &Path) -> Scan {
    s.start_scan(root.to_owned());
    s.pending.take().unwrap().recv().unwrap()
}

#[test]
fn reopen_refresh_and_save_as_preserve_both_versions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let path = root.join("note.txt");
    let copy = root.join("copy.md");
    let mut s = state();
    std::fs::write(&path, "original").unwrap();
    s.open_many(vec![root.join("missing"), path.clone()]);
    let initial = scan(&mut s, &root);
    s.apply_scan(initial);
    assert!(s.notice.contains("missing"));
    std::fs::write(&path, "changed").unwrap();
    s.open_file(path.clone());
    assert_eq!(s.tabs[0].code.text, "changed");
    std::fs::write(&path, "disk").unwrap();
    let pending = scan(&mut s, &root);
    s.tabs[0].code.insert("local ");
    s.apply_scan(pending);
    assert!(s.tabs[0].conflict);
    s.save();
    assert!(s.tabs[0].dirty());
    s.compare();
    assert_eq!(s.tabs[0].comparison.as_ref().unwrap().text, "disk");
    std::fs::write(&copy, "existing").unwrap();
    assert!(s.save_copy(&path, &copy).is_err());
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "existing");
    std::fs::remove_file(&copy).unwrap();
    s.save_copy(&path, &copy).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "disk");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "local changed");
    assert!(!s.any_dirty());
    assert_eq!(s.tabs[0].path, copy);
}

#[test]
fn scan_reloads_clean_text_but_cannot_undo_a_later_save() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let path = root.join("note.txt");
    std::fs::write(&path, "first").unwrap();
    let mut s = state();
    s.open_file(path.clone());
    std::fs::write(&path, "second").unwrap();
    let first = scan(&mut s, &root);
    s.apply_scan(first);
    assert_eq!(s.tabs[0].code.text, "second");
    let stale = scan(&mut s, &root);
    s.tabs[0].code.insert("new ");
    s.save();
    s.apply_scan(stale);
    assert_eq!(s.tabs[0].code.text, "new second");
    assert!(!s.any_dirty());
}

#[test]
fn skim_skips_binary_in_both_directions_and_follows_path_across_scan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for (name, body) in [("a.txt", "a"), ("b.txt", "\0"), ("c.txt", "c")] {
        std::fs::write(root.join(name), body).unwrap();
    }
    let mut s = state();
    let first = scan(&mut s, &root);
    s.apply_scan(first);
    s.skim(0, 0);
    s.step_skim(1);
    assert_eq!(s.active_tab().unwrap().name(), "c.txt");
    std::fs::write(root.join("0.txt"), "zero").unwrap();
    let second = scan(&mut s, &root);
    s.apply_scan(second);
    assert!(matches!(s.panel, Panel::Skim { position: 3, .. }));
    s.step_skim(-1);
    assert_eq!(s.active_tab().unwrap().name(), "a.txt");
}

#[test]
fn quick_open_selects_files_without_modifying_folder_expansion() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut s = state();
    for name in ["one", "two"] {
        let folder = root.join(name);
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), name).unwrap();
    }
    let first = scan(&mut s, &root);
    s.apply_scan(first);
    s.open_file(root.join("one/a.txt"));
    s.search = TextEdit::new("a.txt");
    let mut tx = Tx::default();
    s.poll(0., &mut tx);
    s.toggle_dir(root.join("one"));
    assert!(s.expanded.is_empty());
    assert!(s.search_key(
        &rune::KeyEvent {
            key: rune::Key::Down,
            mods: Default::default()
        },
        &mut tx
    ));
    s.open_match(&mut tx);
    assert_eq!(s.active_tab().unwrap().code.text, "two");
    assert_eq!(s.tab_label(0), "one/a.txt");
    assert_eq!(s.tab_label(1), "two/a.txt");
    assert!(s.tree.iter().all(|e| e.dir));
}

#[test]
fn save_refreshes_changes_and_visible_diff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    tools::run(&root, "git", &["init", "-q"]).unwrap();
    let path = root.join("note.txt");
    std::fs::write(&path, "first\n").unwrap();
    let mut s = state();
    s.root = Some(root.clone());
    s.open_file(path);
    let item = Section::Changes.load(&root).unwrap().items.remove(0);
    s.git = Some(Git::default());
    s.panel = Panel::Report(Box::new(Report::new(item, "old diff".into())));
    s.tabs[0].code.insert("new ");
    assert!(s.save_tab(0));
    let git = s.git.as_mut().unwrap();
    let listing = git.loading.take().unwrap().recv().unwrap().unwrap();
    assert_eq!(listing.items[0].title, "note.txt");
    let report = git.detail.take().unwrap().recv().unwrap().unwrap();
    assert!(report.edit.text.contains("+new first"));
}

#[test]
fn recovery_notice_survives_scan_and_open() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let path = root.join("note.txt");
    std::fs::write(&path, "original").unwrap();
    let mut s = state();
    s.session_path = Some(root.join("session.json"));
    s.open_file(path.clone());
    s.tabs[0].code.insert("unsaved ");
    assert!(matches!(
        s.leave(&mut Tx::default()),
        rune::QuitResponse::Quit
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
    let mut restored = state();
    let (send, receive) = mpsc::channel();
    send.send(recovery::find(root.join("Recovery"))).unwrap();
    restored.recovery_check = Some(receive);
    restored.poll(0., &mut Tx::default());
    let first = scan(&mut restored, &root);
    restored.apply_scan(first);
    restored.open_file(path);
    assert_eq!(restored.recovery, Some(root.join("Recovery")));
}

#[test]
fn failed_recovery_defers_quit() {
    let mut s = state();
    s.tabs.push(Tab::new("/draft".into(), String::new()));
    s.tabs[0].code.insert("draft");
    assert!(matches!(
        s.leave(&mut Tx::default()),
        rune::QuitResponse::Defer
    ));
    assert!(s.notice.contains("recovery failed"));
    assert!(s.any_dirty());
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
