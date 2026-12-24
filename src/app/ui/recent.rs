use crate::app::state::State;
use rune::{PopupItem, PopupMenu, Tx};
use std::path::Path;

pub(in crate::app) fn open_recent(s: &mut State, tx: &mut Tx) {
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("folder", "Open Folder…"))
        .item(PopupItem::new("files", "Open Files…"));
    let mut entries = Vec::new();
    for (heading, paths, folder) in [
        ("Recent Folders", &s.session.folders, true),
        ("Recent Files", &s.session.files, false),
    ] {
        if paths.is_empty() {
            continue;
        }
        menu = menu
            .separator()
            .item(PopupItem::new(heading, heading).enabled(false));
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let parent = path.parent().unwrap_or(Path::new(""));
            let label = format!("{name}  —  {}", parent.display());
            menu = menu.item(PopupItem::new(entries.len().to_string(), label));
            entries.push((path.clone(), folder));
        }
    }
    if !entries.is_empty() {
        menu = menu
            .separator()
            .item(PopupItem::new("clear", "Clear Recent Items"));
    }
    let anchor = if s.sidebar && s.git.is_none() {
        "project-recent"
    } else {
        "new-tab"
    };
    tx.popup_menu(
        menu,
        anchor,
        move |s: &mut State, picked, tx| match picked {
            Some("folder") => s.choose(tx),
            Some("files") => s.choose_files(tx),
            Some("clear") => {
                s.session.folders.clear();
                s.session.files.clear();
            }
            Some(id) => {
                let Some((path, folder)) = id.parse::<usize>().ok().and_then(|i| entries.get(i))
                else {
                    return;
                };
                if *folder {
                    if !path.is_dir() {
                        s.notice = format!("Folder unavailable: {}", path.display());
                        return;
                    }
                    if s.root.as_ref() != Some(path)
                        && s.any_dirty()
                        && !crate::tools::confirm(
                            "Discard unsaved changes when opening another folder?",
                        )
                    {
                        return;
                    }
                    s.accept_folder(path.clone());
                } else {
                    if s.root.is_none()
                        && path.is_file()
                        && let Some(parent) = path.parent()
                    {
                        s.accept_folder(parent.to_owned());
                    }
                    s.open_file(path.clone());
                }
                tx.wake_at(tx.clock() + 0.1);
            }
            None => {}
        },
    );
}
