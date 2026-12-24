use super::icons::extension;
use super::paths::display_path;
use super::theme::Theme;
use crate::app::review::Git;
use crate::app::state::{Panel, State};
use crate::tools::Target;
use rune::{El, TextEdit, el, row};
use rune_kit::syntax::lang_for_path;

fn editor_info(edit: &TextEdit, language: &str) -> String {
    let line = edit.line_of_byte(edit.focus) + 1;
    let prefix = &edit.text[..edit.focus];
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    let selection = if edit.selected().is_empty() {
        String::new()
    } else {
        format!(" ({} selected)", edit.selected().chars().count())
    };
    let ending = match edit.text.split_once('\n') {
        Some((first, _)) if first.ends_with('\r') => "CRLF",
        _ => "LF",
    };
    format!(
        "Ln {line}, Col {column}{selection}     Tab Size: 4     UTF-8     {ending}     {language}"
    )
}

pub(super) fn status_bar(s: &State, t: &Theme) -> El {
    let mut left = row().items_center().gap(6.).min_w(0.).grow(1.);
    let loading = if s.switching.is_some() {
        Some("Switching branches…")
    } else if s.manual_check {
        Some("Checking for updates…")
    } else if s.pending.is_some() || s.git.as_ref().is_some_and(Git::busy) {
        Some("Loading…")
    } else {
        None
    };
    if let Some(message) = loading {
        left = left
            .child(el().size(6., 6.).radius(3.).fill(t.accent))
            .child(t.label(message, 11.5, 500.).color(t.muted));
    }
    if !s.notice.is_empty() {
        left = left.child(
            t.label(&s.notice, 11.5, 450.)
                .color(t.ink)
                .help(s.notice.clone())
                .min_w(0.)
                .shrink(),
        );
    } else if s.any_dirty() {
        left = left
            .child(el().size(6., 6.).radius(3.).fill(t.warning))
            .child(t.label("Unsaved changes", 11.5, 500.).color(t.warning));
    } else if let Panel::Report(report) = &s.panel {
        let context = match &report.item.target {
            Target::File { path, staged, .. } => format!(
                "{} · {path}",
                if *staged { "Staged" } else { "Working tree" }
            ),
            _ => report.item.detail.clone(),
        };
        left = left.child(t.label(&context, 11.5, 400.).color(t.muted));
    } else if let Some(tab) = s.active_tab() {
        left = left.child(
            t.label(&display_path(s, &tab.path), 11.5, 400.)
                .color(t.muted),
        );
    }
    let info = if let Panel::Report(report) = &s.panel {
        editor_info(&report.edit, "Read-only")
    } else if let Some(tab) = s.active_tab() {
        if tab.preview {
            let format = extension(&tab.path).to_uppercase();
            match tab.image.as_ref().and_then(rune::Image::size) {
                Some([w, h]) => format!("{w} × {h} px     {format}"),
                None => format!("{format} preview"),
            }
        } else {
            let lang = lang_for_path(&tab.path.to_string_lossy()).unwrap_or("Plain Text");
            editor_info(&tab.code, lang)
        }
    } else {
        format!("{} files", s.files.len())
    };
    let right = t
        .label(if s.notice.is_empty() { &info } else { "" }, 11.5, 450.)
        .color(t.muted);
    row()
        .h(28.)
        .w_full()
        .px(12.)
        .items_center()
        .gap(10.)
        .fill(t.panel)
        .border_sides([1., 0., 0., 0.], t.border)
        .child(left)
        .child(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_counts_characters_and_handles_reverse_selections() {
        let mut edit = TextEdit::new("first\r\né🦀z");
        edit.set_selection(edit.text.len(), "first\r\né".len());
        let info = editor_info(&edit, "Rust");
        assert!(info.starts_with("Ln 2, Col 2 (2 selected)"));
        assert!(info.contains("CRLF"));
    }
}
