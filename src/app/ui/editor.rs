use super::overview::overview;
use super::preview::{csv_view, markdown_view};
use super::theme::{Theme, code_style};
use super::welcome::welcome;
use crate::app::state::{Panel, State};
use crate::workspace::FileKind;
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, row};
use rune_kit::CodeEditor;
use rune_kit::syntax::lang_for_path;

pub(super) fn content(s: &State, t: &Theme) -> El {
    if let Panel::Report(report) = &s.panel {
        return editor_view(
            t,
            &report.edit,
            &report.item.title,
            "diff",
            true,
            &report.marks,
        );
    }
    let Some(tab) = s.active_tab() else {
        return if s.groups.is_empty() {
            welcome(s, t)
        } else {
            overview(s, t)
        };
    };
    if tab.preview
        && let Some(image) = &tab.image
    {
        let panel = col().grow(1.).min_h(0.).center().padding(24.);
        return if let Some(error) = image.error() {
            panel.child(
                t.label(&format!("Cannot preview image: {error}"), 13., 500.)
                    .color(t.danger),
            )
        } else {
            panel.child(
                el().w_full()
                    .h_full()
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
            )
        };
    }
    if tab.preview && tab.kind == FileKind::Csv {
        return csv_view(&tab.code.text, t);
    }
    if tab.preview && tab.kind == FileKind::Markdown {
        return markdown_view(s, tab, t);
    }
    let lang = lang_for_path(&tab.path.to_string_lossy()).unwrap_or("text");
    if let Some(disk) = &tab.comparison {
        let disk_view = CodeEditor::new(disk)
            .key("disk-version")
            .language(lang)
            .label("On disk")
            .read_only(true)
            .line_numbers(true)
            .wrap(false)
            .syntax_theme(t.syntax)
            .style(code_style())
            .on_edit_opt(|s: &mut State| s.tabs.get_mut(s.active)?.comparison.as_mut())
            .plain()
            .padding(16., 14.)
            .build(&t.kit);
        let pane = |title: &str, body: El| {
            col()
                .w(0.)
                .grow(1.)
                .min_w(0.)
                .min_h(0.)
                .child(t.label(title, 12., 550.).mx(12.))
                .child(body)
        };
        return row()
            .grow(1.)
            .min_h(0.)
            .w_full()
            .child(pane(
                "Your edits",
                editor_view(t, &tab.code, &tab.name(), lang, false, &[]),
            ))
            .child(pane(
                "On disk · read-only",
                col()
                    .key("disk-scroll")
                    .grow(1.)
                    .min_h(0.)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(disk_view),
            ));
    }
    editor_view(
        t,
        &tab.code,
        &tab.name(),
        lang,
        matches!(s.panel, Panel::Skim { .. }) || s.trashing.as_ref() == Some(&tab.path),
        &[],
    )
}

fn editor_view(
    t: &Theme,
    edit: &TextEdit,
    label: &str,
    lang: &str,
    read_only: bool,
    marks: &[(usize, usize, char)],
) -> El {
    let fills = marks.iter().map(|&(start, end, kind)| {
        let color = match kind {
            '+' => t.kit.c.success.fg,
            '-' => t.danger,
            _ => t.accent,
        };
        rune::LineFill::new(start, end)
            .bg(color.alpha(0.13))
            .radius(0.)
    });
    let editor = CodeEditor::new(edit)
        .label(label)
        .key("editor")
        .language(lang)
        .read_only(read_only)
        .wrap(false)
        .line_numbers(true)
        .highlight_active_line(!read_only)
        .line_fills(fills)
        .line_fills_include_gutter(true)
        .highlight_matching_brackets(true)
        .auto_indent(true)
        .tab_width(4)
        .syntax_theme(t.syntax)
        .style(code_style())
        .caret_color(t.cursor)
        .selection_color(t.selection)
        .on_edit_opt(State::editor_mut)
        .on_change(|s: &mut State, _: &mut Tx| s.notice.clear())
        .plain()
        .padding(16., 14.)
        .build(&t.kit);
    col()
        .key(if read_only {
            "report-scroll"
        } else {
            "source-scroll"
        })
        .grow(1.)
        .min_h(0.)
        .fill(t.code_bg)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(editor)
}
