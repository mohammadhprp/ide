use super::file_actions::file_menu;
use super::icons::file_glyph;
use super::open_recent;
use super::paths::project_name;
use super::theme::Theme;
use crate::app::state::State;
use rune::{Color, El, ScrollSpec, col, el, row};
use rune_kit::glyphs;

pub(super) fn explorer(s: &State, t: &Theme) -> El {
    let heading = t
        .button("project-recent", "Open Recent", false)
        .mx(10.)
        .px(6.)
        .gap(6.)
        .justify_start()
        .child(t.label(&project_name(s), 19., 680.).min_w(0.).shrink())
        .child(t.icon(&glyphs::CHEVRON_DOWN, 12., t.muted))
        .help("Open Recent")
        .on_press(open_recent);
    let search = row().px(10.).py(8.).child(
        t.field(&s.search, "search", "Search files", |s| &mut s.search)
            .on_input_key(State::search_key)
            .on_submit(State::open_match)
            .w_full(),
    );
    col()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .fill(t.side)
        .child(heading)
        .child(search)
        .child(tree_view(s, t))
}

fn tree_view(s: &State, t: &Theme) -> El {
    let query = s.search.text.trim();
    let filtering = !query.is_empty();
    if s.root.is_none() {
        return col()
            .grow(1.)
            .min_h(0.)
            .px(14.)
            .pt(10.)
            .gap(8.)
            .child(t.label("No folder open", 12.5, 550.))
            .child(
                t.label("Choose a folder to browse its files", 12., 400.)
                    .color(t.muted),
            )
            .child(t.label("and review changes.", 12., 400.).color(t.muted))
            .child(
                t.secondary("explorer-open", "Open Folder…")
                    .on_press(State::choose),
            );
    };
    let entries = &s.tree;
    let mut list = col()
        .key(format!("tree-{query}"))
        .grow(1.)
        .min_h(0.)
        .gap(1.)
        .pt(2.)
        .pb(6.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if entries.is_empty() {
        let message = if filtering {
            format!("No matches for “{query}”")
        } else {
            String::from("No files to show")
        };
        return list.child(
            row()
                .px(14.)
                .py(8.)
                .child(t.label(&message, 12., 400.).color(t.faint)),
        );
    }
    for (index, entry) in entries.iter().take(s.limit).enumerate() {
        let indent = 6. + f32::from(entry.depth) * 12.;
        if entry.dir {
            let collapsed = !filtering && !s.expanded.contains(&entry.path);
            let path = entry.path.clone();
            let row = row()
                .key(format!("tree-dir-{}", entry.path.display()))
                .mx(6.)
                .h(30.)
                .pl(indent)
                .pr(6.)
                .gap(4.)
                .items_center()
                .radius(6.);
            let row = if filtering {
                row.child(el().w(12.))
            } else {
                row.hover(t.hover)
                    .press(t.pressed)
                    .role("button")
                    .label(entry.name.clone())
                    .on_press(move |s: &mut State| s.toggle_dir(path.clone()))
                    .child(t.icon(
                        if collapsed {
                            &glyphs::CHEVRON_RIGHT
                        } else {
                            &glyphs::CHEVRON_DOWN
                        },
                        12.,
                        t.faint,
                    ))
            };
            let row = row
                .child(t.icon(
                    if collapsed {
                        &glyphs::FOLDER
                    } else {
                        &glyphs::FOLDER_OPEN
                    },
                    16.,
                    if t.dark {
                        Color::srgb(0xffd453)
                    } else {
                        Color::srgb(0xb27b05)
                    },
                ))
                .child(
                    t.label(&entry.name, 13., 550.)
                        .color(t.ink)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(
                    t.label(&entry.file_count.to_string(), 12., 400.)
                        .color(t.muted),
                );
            list = list.child(file_menu(row, &entry.path, true));
        } else {
            let path = entry.path.clone();
            let selected = if filtering {
                s.selected_match == Some(index)
            } else {
                s.active_tab().is_some_and(|tab| tab.path == entry.path)
            };
            let dirty = s
                .tabs
                .iter()
                .any(|tab| tab.path == entry.path && tab.dirty());
            let mut row = row()
                .key(format!("tree-file-{}", entry.path.display()))
                .mx(6.)
                .h(30.)
                .pl(indent)
                .pr(6.)
                .gap(4.)
                .items_center()
                .radius(6.)
                .fill(if selected {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover(t.hover)
                .press(t.pressed)
                .role("button")
                .label(entry.name.clone())
                .on_press(move |s: &mut State| s.open_file(path.clone()))
                .child(el().w(12.))
                .child(t.icon(
                    file_glyph(&entry.name),
                    14.,
                    if selected { t.accent } else { t.muted },
                ))
                .child(
                    t.label(&entry.name, 12.5, if selected { 600. } else { 450. })
                        .color(t.ink)
                        .grow(1.)
                        .min_w(0.),
                );
            if dirty {
                row = row.child(el().size(6., 6.).radius(3.).fill(t.accent));
            }
            list = list.child(file_menu(row, &entry.path, false));
        }
    }
    if entries.len() > s.limit {
        let hidden = entries.len() - s.limit;
        list = list.child(
            row()
                .key("tree-more")
                .mx(6.)
                .h(28.)
                .center()
                .radius(6.)
                .hover(t.hover)
                .press(t.pressed)
                .role("button")
                .label("Show more files")
                .on_press(|s: &mut State| s.limit += 150)
                .child(
                    t.label(&format!("Show more ({hidden} hidden)"), 11.5, 500.)
                        .color(t.accent),
                ),
        );
    }
    list
}
