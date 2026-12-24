use super::paths::display_path;
use super::theme::Theme;
use crate::app::file_actions::{FileAction, FilePrompt};
use crate::app::state::State;
use crate::workspace::FileKind;
use rune::{El, PointerPress, PopupItem, PopupMenu, TextStyle, Tx, row, text_input};
use std::path::Path;

pub(super) fn file_menu(element: El, path: &Path, directory: bool) -> El {
    let path = path.to_owned();
    element.on_secondary_press(move |s: &mut State, press: PointerPress, tx: &mut Tx| {
        let open = s.tabs.iter().find(|tab| tab.path == path);
        let preview = open.is_some_and(|tab| tab.preview);
        let mut menu = PopupMenu::new();
        if directory {
            let label = if s.expanded.contains(&path) {
                "Collapse Folder"
            } else {
                "Expand Folder"
            };
            menu =
                menu.item(PopupItem::new("toggle", label).enabled(s.search.text.trim().is_empty()));
        } else {
            menu = menu.item(PopupItem::new(
                "open",
                if open.is_some() {
                    "Go to Tab"
                } else {
                    "Open in Tab"
                },
            ));
            if FileKind::for_path(&path).can_toggle_preview() {
                menu = menu.item(PopupItem::new(
                    "preview",
                    if preview {
                        "Show Source"
                    } else {
                        "Show Preview"
                    },
                ));
            }
        }
        menu = menu
            .separator()
            .item(PopupItem::new("reveal", "Reveal in Finder"))
            .item(PopupItem::new("path", "Copy Path"))
            .item(
                PopupItem::new("relative", "Copy Relative Path")
                    .enabled(s.root.as_ref().is_some_and(|root| path.starts_with(root))),
            )
            .item(PopupItem::new("name", "Copy Name"));
        if let Some(tab) = open {
            menu = menu.separator();
            if tab.dirty() {
                menu = menu.item(PopupItem::new("save", "Save"));
            }
            menu = menu.item(PopupItem::new("close", "Close Tab"));
        }
        if !directory {
            menu = menu
                .separator()
                .item(PopupItem::new("rename", "Rename…"))
                .item(PopupItem::new("trash", "Move to Trash…"));
        }
        let path = path.clone();
        tx.popup_menu(menu, press, move |s: &mut State, picked, tx| match picked {
            Some("toggle") => s.toggle_dir(path.clone()),
            Some("rename") => s.prompt_file(path.clone(), FileAction::Rename, tx),
            Some("trash") => s.prompt_file(path.clone(), FileAction::Trash, tx),
            Some("open") => s.open_file(path.clone()),
            Some("preview") => {
                s.open_file(path.clone());
                if s.active_tab()
                    .is_some_and(|tab| tab.path == path && tab.preview == preview)
                {
                    s.toggle_preview();
                }
            }
            Some("reveal") => {
                if let Err(error) = tx.reveal_path(&path) {
                    s.notice = error.to_string();
                }
            }
            Some("path") => tx.copy(path.to_string_lossy().into_owned()),
            Some("relative") => tx.copy(display_path(s, &path)),
            Some("name") => tx.copy(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
            Some("close" | "save") => {
                if let Some(index) = s.tabs.iter().position(|tab| tab.path == path) {
                    if picked == Some("close") {
                        s.close_tab(index);
                    } else {
                        s.save_tab(index);
                    }
                }
            }
            _ => {}
        });
    })
}

pub(super) fn file_prompt(s: &State, prompt: &FilePrompt, t: &Theme) -> El {
    let path = display_path(s, &prompt.target.path);
    let cancel = |s: &mut State, _: &mut Tx| {
        s.file_prompt = None;
        s.notice.clear();
    };
    let mut bar = row()
        .key("file-prompt")
        .items_center()
        .h(48.)
        .px(12.)
        .gap(8.)
        .fill(t.side)
        .on_escape(cancel);
    let confirm = if let Some(name) = &prompt.new_name {
        let input = text_input(name, TextStyle::new(13., 400.))
            .key("rename-input")
            .label("New filename")
            .single_line()
            .color(t.ink)
            .caret(t.cursor, t.selection)
            .h(28.)
            .px(8.)
            .radius(6.)
            .fill(t.field)
            .border(1., t.border)
            .grow(1.)
            .min_w(0.)
            .on_edit_opt(|s: &mut State| s.file_prompt.as_mut()?.new_name.as_mut())
            .on_submit(State::confirm_file);
        bar = bar
            .child(t.label("Rename", 13., 500.).help(path))
            .child(input);
        t.primary("confirm-file", "Rename")
    } else {
        bar = bar.child(
            t.label(&format!("Move “{path}” to Trash?"), 13., 500.)
                .grow(1.)
                .min_w(0.)
                .help(path),
        );
        t.primary("confirm-file", "Move to Trash").fill(t.danger)
    };
    bar.child(t.secondary("cancel-file", "Cancel").on_press(cancel))
        .child(confirm.on_press(State::confirm_file))
}
