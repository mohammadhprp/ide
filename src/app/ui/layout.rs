use super::editor::content;
use super::explorer::explorer;
use super::file_actions::file_prompt;
use super::icons::{ICON_GIT, SIDEBAR};
use super::overview::skim_bar;
use super::source_control::source_control;
use super::status::status_bar;
use super::tabs::{find_bar, tab_strip};
use super::theme::Theme;
use crate::app::state::{Panel, State};
use crate::workspace::FileKind;
use rune::{Cx, El, Tx, col, el, row};
use rune_kit::glyphs;

const EXPLORER_W: f32 = 246.;

pub(in crate::app) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let theme = Theme::new(dark);
    let inset = cx.titlebar_inset();
    row()
        .w_full()
        .h_full()
        .fill(theme.bg)
        .children(s.sidebar.then(|| left_panel(s, &theme, inset)))
        .child(main_panel(s, &theme, inset))
}

pub(super) fn sidebar_button(t: &Theme) -> El {
    t.icon_btn("sidebar", &SIDEBAR, "Toggle sidebar", false)
        .help("Toggle sidebar (⌃⌘S)")
        .on_press(State::toggle_sidebar)
}

fn left_panel(s: &State, t: &Theme, inset: f32) -> El {
    let mut title = row()
        .h(52.)
        .w_full()
        .items_center()
        .pl(inset + 8.)
        .pr(10.)
        .child(sidebar_button(t))
        .child(el().grow(1.).h_full().window_drag());
    if s.repo.is_git {
        title = title.child(
            t.icon_btn("activity-git", &ICON_GIT, "Source Control", s.git.is_some())
                .help("Source Control")
                .on_press(State::toggle_git),
        );
    }
    let body = if let Some(git) = &s.git {
        source_control(s, git, t).key("source-control")
    } else {
        explorer(s, t).key("explorer")
    };
    let panel = col()
        .key("sidebar-panel")
        .w(EXPLORER_W)
        .h_full()
        .fill(t.side)
        .border_sides([0., 1., 0., 0.], t.border)
        .child(title)
        .child(body);
    if let Some(update) = &s.ready_update {
        panel.child(
            t.primary("update", "Install & Relaunch")
                .mx(12.)
                .my(8.)
                .help(format!("Install ide v{}", update.version))
                .on_press(State::update_action),
        )
    } else {
        panel
    }
}

fn main_panel(s: &State, t: &Theme, inset: f32) -> El {
    let mut main = col()
        .key("document")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .fill(t.bg)
        .child(tab_strip(s, t, inset));
    if let Some(prompt) = &s.file_prompt {
        main = main.child(file_prompt(s, prompt, t));
    }
    if let Some(dir) = &s.recovery {
        let dir = dir.clone();
        main = main.child(
            row()
                .px(12.)
                .gap(8.)
                .items_center()
                .child(
                    t.label("Unsaved recovery copies available", 12., 500.)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(t.secondary("recovery", "Show in Finder").on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        if let Err(e) = tx.reveal_path(&dir) {
                            s.notice = e.to_string();
                        }
                    },
                ))
                .child(
                    t.icon_btn(
                        "dismiss-recovery",
                        &glyphs::CLOSE,
                        "Dismiss recovery notice",
                        false,
                    )
                    .on_press(|s: &mut State| s.recovery = None),
                ),
        );
    }
    if matches!(s.panel, Panel::Files)
        && let Some(tab) = s.active_tab()
        && tab.conflict
        && tab.kind != FileKind::Image
    {
        main = main.child(
            row()
                .px(12.)
                .py(4.)
                .gap(6.)
                .items_center()
                .child(
                    t.label("Check disk version", 12., 500.)
                        .color(t.warning)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(
                    t.secondary(
                        "compare",
                        if tab.comparison.is_some() {
                            "End Compare"
                        } else {
                            "Compare"
                        },
                    )
                    .on_press(State::compare),
                )
                .child(t.secondary("reload", "Reload").on_press(State::reload))
                .child(t.primary("save-as", "Save As…").on_press(State::save_as)),
        );
    }
    if let Panel::Skim {
        group,
        position,
        tab,
    } = &s.panel
    {
        main = main.child(skim_bar(s, t, *group, *position, tab));
    }
    if s.finding
        && (matches!(s.panel, Panel::Report(..))
            || s.active_tab()
                .is_some_and(|tab| tab.kind != FileKind::Image))
    {
        main = main.child(find_bar(s, t));
    }
    main.child(content(s, t)).child(status_bar(s, t))
}
