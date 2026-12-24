use super::file_actions::file_menu;
use super::icons::{MARK, file_glyph};
use super::layout::sidebar_button;
use super::theme::Theme;
use crate::app::state::{Panel, State};
use crate::app::tab::Tab;
use crate::workspace::FileKind;
use rune::{Color, El, el, row};
use rune_kit::glyphs;

pub(super) fn tab_strip(s: &State, t: &Theme, inset: f32) -> El {
    let mut tabs = row()
        .key("file-tabs")
        .h_full()
        .items_center()
        .min_w(0.)
        .shrink()
        .scroll_x();
    for (index, tab) in s.tabs.iter().enumerate() {
        tabs = tabs.child(file_tab(s, t, index, tab));
    }
    let mut strip = row().h(52.).w_full().pr(12.).items_center().fill(t.bg);
    if !s.sidebar {
        strip = strip.pl(inset + 8.).child(sidebar_button(t));
    }
    if s.root.is_some() {
        let active = matches!(s.panel, Panel::Overview | Panel::Skim { .. }) || s.tabs.is_empty();
        strip = strip.child(
            t.button("overview", "Project overview", false)
                .ml(9.)
                .w(32.)
                .self_center()
                .fill(if active {
                    Color::srgb(0xffd43b)
                } else {
                    t.raised
                })
                .child(t.icon(&MARK, 16., if active { Color::BLACK } else { t.muted }))
                .help("Project overview (⌘1)")
                .on_press(State::overview),
        );
    }
    strip
        .child(row().h_full().px(5.).min_w(0.).shrink().child(tabs))
        .child(el().grow(1.).min_w(12.).h_full().window_drag())
        .child(document_actions(s, t))
        .child(
            t.icon_btn("new-tab", &glyphs::PLUS, "Open files", false)
                .help("Open files (⇧⌘O)")
                .on_press(State::choose_files),
        )
}

fn file_tab(s: &State, t: &Theme, index: usize, tab: &Tab) -> El {
    let active = index == s.active && matches!(s.panel, Panel::Files);
    let name = s.tab_label(index);
    let dirty = tab.dirty();
    let mut tab_el = row()
        .key(format!("tab-{index}-{}", tab.path.display()))
        .mx(2.)
        .h(32.)
        .items_center()
        .pl(9.)
        .pr(3.)
        .gap(6.)
        .radius(7.)
        .role("button")
        .label(name.clone())
        .help(tab.path.display().to_string())
        .fill(if active { t.raised } else { Color::TRANSPARENT })
        .hover(t.hover)
        .press(t.pressed)
        .on_press(move |s: &mut State| s.select_tab(index));
    if active {
        tab_el = tab_el.border(1., t.border);
    }
    file_menu(tab_el, &tab.path, false)
        .child(t.icon(
            file_glyph(&tab.name()),
            13.,
            if active { t.ink } else { t.faint },
        ))
        .child(
            t.label(&name, 12.5, if active { 550. } else { 450. })
                .color(if active { t.ink } else { t.muted })
                .max_w(150.)
                .min_w(0.),
        )
        .children(dirty.then(|| el().size(6., 6.).radius(3.).fill(t.accent)))
        .child(
            row()
                .key(format!("tab-close-{index}"))
                .size(20., 20.)
                .center()
                .radius(4.)
                .hover(t.hover)
                .press(t.pressed)
                .role("button")
                .label(format!("Close {name}"))
                .help("Close tab (⌘W)")
                .on_press(move |s: &mut State| s.close_tab(index))
                .child(t.icon(&glyphs::CLOSE, 10., if active { t.muted } else { t.faint })),
        )
}

fn document_actions(s: &State, t: &Theme) -> El {
    let mut actions = row().items_center().gap(4.);
    if let Panel::Report(report) = &s.panel {
        actions = actions
            .child(
                t.icon_btn(
                    "toolbar-back",
                    &glyphs::CHEVRON_LEFT,
                    "Back to files",
                    false,
                )
                .help("Back to files")
                .on_press(|s: &mut State| {
                    s.panel = Panel::Files;
                    s.git = None;
                }),
            )
            .child(
                t.label(&report.item.title, 13., 600.)
                    .max_w(175.)
                    .help(report.item.title.clone()),
            )
            .child(t.pill(&format!("+{}", report.added), t.kit.c.success.fg, None))
            .child(t.pill(&format!("−{}", report.removed), t.danger, None));
    } else if matches!(s.panel, Panel::Files)
        && let Some(tab) = s.active_tab()
    {
        if tab.kind.can_toggle_preview() && tab.comparison.is_none() {
            let preview = tab.preview;
            actions = actions.child(
                t.action(
                    "preview",
                    if preview {
                        &glyphs::CURSOR_TEXT
                    } else {
                        &glyphs::EYE
                    },
                    if preview { "Source" } else { "Preview" },
                    preview,
                )
                .help(if preview {
                    "Edit source"
                } else {
                    "Show rendered preview"
                })
                .on_press(|s: &mut State| s.toggle_preview()),
            );
        }
        if tab.dirty() {
            actions = actions
                .child(
                    t.ghost("discard", "Discard", false)
                        .help("Discard unsaved changes")
                        .on_press(|s: &mut State| s.discard_active()),
                )
                .child(
                    t.primary("save", "Save")
                        .help("Save (⌘S)")
                        .on_press(|s: &mut State| s.save()),
                );
        }
    }
    if matches!(s.panel, Panel::Report(..))
        || s.active_tab()
            .is_some_and(|tab| tab.kind != FileKind::Image)
    {
        actions = actions.child(
            t.icon_btn("show-find", &glyphs::SEARCH, "Find", s.finding)
                .help("Find (⌘F)")
                .on_press(State::show_find),
        );
    }
    actions
}

pub(super) fn find_bar(s: &State, t: &Theme) -> El {
    let find = t
        .field(&s.find, "find", "Find", |s| &mut s.find)
        .grow(1.)
        .on_submit(State::next);
    let actions = row().grow(1.).items_center().gap(4.).child(find).child(
        t.icon_btn("find-next", &glyphs::CHEVRON_RIGHT, "Find next", false)
            .help("Find next (⌘G)")
            .on_press(State::next),
    );
    row()
        .h(42.)
        .w_full()
        .px(12.)
        .gap(8.)
        .items_center()
        .fill(t.bg)
        .border_sides([0., 0., 1., 0.], t.border_soft)
        .child(actions)
        .child(
            t.icon_btn("close-find", &glyphs::CLOSE, "Close Find", false)
                .on_press(|s: &mut State| s.finding = false),
        )
}
