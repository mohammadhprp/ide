use super::paths::display_path;
use super::theme::Theme;
use crate::app::state::State;
use crate::app::tab::Tab;
use rune::{Color, El, ScrollSpec, col, el, row};
use rune_kit::glyphs;

fn group_color(index: usize) -> Color {
    const COLORS: [u32; 7] = [
        0xffce33, 0x52a8ff, 0x44c79d, 0xb69aff, 0xf68670, 0x58cadb, 0xec8bbc,
    ];
    Color::srgb(COLORS[index % COLORS.len()])
}

pub(super) fn overview(s: &State, t: &Theme) -> El {
    let mut chart = row().h(9.).gap(3.).my(18.);
    let mut list = col().gap(2.);
    for (index, group) in s.groups.iter().enumerate() {
        let count = group.indices.len();
        let color = group_color(index);
        let label = format!("Skim {} · {count}", group.label);
        let open = move |s: &mut State| s.skim(index, 0);
        if index < 24 {
            chart = chart.child(
                el().grow(count as f32)
                    .w(0.)
                    .min_w(4.)
                    .radius(4.)
                    .fill(color)
                    .hover(t.hover)
                    .role("button")
                    .label(label.clone())
                    .help(label.clone())
                    .on_press(open),
            );
        }
        let first = &s.files[group.indices[0]];
        list = list.child(
            row()
                .key(format!("group-{index}"))
                .role("button")
                .label(label)
                .h(43.)
                .items_center()
                .gap(12.)
                .px(10.)
                .radius(8.)
                .hover(t.hover)
                .press(t.pressed)
                .on_press(open)
                .child(el().w(4.).h(19.).radius(2.).fill(color))
                .child(t.label(&group.label, 14., 600.).w(112.))
                .child(
                    t.label(&display_path(s, first), 12., 400.)
                        .color(t.muted)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(t.label(&count.to_string(), 13., 550.))
                .child(t.icon(&glyphs::CHEVRON_RIGHT, 13., t.muted)),
        );
    }
    let body = col()
        .w_full()
        .max_w(680.)
        .self_center()
        .child(t.label("Browse by type", 28., 700.))
        .child(
            t.label(
                "Pick a group to skim files without opening tabs.",
                13.,
                400.,
            )
            .color(t.muted)
            .mt(6.),
        )
        .child(chart)
        .child(list);
    col()
        .key("project-overview")
        .grow(1.)
        .min_h(0.)
        .px(34.)
        .py(30.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}

pub(super) fn skim_bar(s: &State, t: &Theme, group: usize, position: usize, tab: &Tab) -> El {
    let files = &s.groups[group];
    let count = files.indices.len();
    let mut bar = row()
        .h(44.)
        .items_center()
        .gap(6.)
        .px(12.)
        .child(el().size(8., 8.).radius(4.).fill(group_color(group)))
        .child(t.label(&files.label, 12., 550.).color(t.muted).max_w(92.))
        .child(
            t.label(&tab.name(), 13., 600.)
                .grow(1.)
                .min_w(0.)
                .help(display_path(s, &tab.path)),
        );
    if count > 1 {
        bar = bar
            .child(
                t.icon_btn("skim-prev", &glyphs::CHEVRON_LEFT, "Previous file", false)
                    .help("Previous file (⌘[)")
                    .on_press(|s: &mut State| s.step_skim(-1)),
            )
            .child(
                t.label(&format!("{} / {count}", position + 1), 12., 500.)
                    .color(t.muted),
            )
            .child(
                t.icon_btn("skim-next", &glyphs::CHEVRON_RIGHT, "Next file", false)
                    .help("Next file (⌘])")
                    .on_press(|s: &mut State| s.step_skim(1)),
            );
    }
    bar.child(
        t.secondary("keep", "Keep in Tabs")
            .help("Open for editing (⌘Return)")
            .on_press(State::keep_skim),
    )
    .border_sides([0., 0., 1., 0.], t.border)
}
