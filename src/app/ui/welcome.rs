use super::paths::project_name;
use super::theme::Theme;
use crate::app::state::State;
use rune::{El, TextStyle, col, row, text};

pub(super) fn welcome(s: &State, t: &Theme) -> El {
    let subtitle = if s.root.is_some() {
        format!(
            "{} is ready. Pick a file in the explorer or open files.",
            project_name(s)
        )
    } else {
        String::from("Read code, make quick edits, and review changes.")
    };
    col()
        .key("welcome")
        .grow(1.)
        .min_h(0.)
        .center()
        .gap(10.)
        .px(32.)
        .child(
            row()
                .size(54., 54.)
                .radius(14.)
                .center()
                .fill(t.raised)
                .border(1., t.border)
                .child(
                    text("ide".to_owned())
                        .font(TextStyle::new(20.0, 700.0))
                        .color(t.ink),
                ),
        )
        .child(
            text(subtitle)
                .font(TextStyle::new(13.0, 400.0))
                .color(t.muted)
                .truncate()
                .max_w(440.),
        )
        .child(
            row()
                .mt(6.)
                .gap(8.)
                .items_center()
                .child(
                    t.primary("welcome-open-folder", "Open Folder…")
                        .help("Open folder (⌘O)")
                        .on_press(State::choose),
                )
                .child(
                    t.secondary("welcome-open-files", "Open Files…")
                        .help("Open files (⇧⌘O)")
                        .on_press(State::choose_files),
                ),
        )
        .child(
            text("⌘O Open folder   ·   ⇧⌘O Open files   ·   ⌘P Search".to_owned())
                .font(TextStyle::new(11.5, 450.0))
                .color(t.faint)
                .truncate()
                .max_w(440.),
        )
}
