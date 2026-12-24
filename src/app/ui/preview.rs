use super::theme::Theme;
use crate::app::state::State;
use crate::app::tab::Tab;
use crate::workspace;
use crate::workspace::FileKind;
use rune::{El, ScrollSpec, TextStyle, Tx, col, row};
use rune_kit::{Markdown, MarkdownStyle};

pub(super) fn markdown_view(s: &State, tab: &Tab, t: &Theme) -> El {
    let style = MarkdownStyle::from_kit(&t.kit)
        .body_font(TextStyle::new(15., 400.).lh(24.))
        .heading_font(1, TextStyle::new(29., 700.).lh(38.))
        .heading_font(2, TextStyle::new(22., 650.).lh(31.))
        .heading_font(3, TextStyle::new(17., 600.).lh(26.))
        .link(t.accent)
        .inline_code_bg(t.raised)
        .code_block(t.surface, t.border);
    let files = s.files.clone();
    let cache = s.images.clone();
    let document = tab.path.clone();
    let images = tab.inline_images.clone();
    let markdown = Markdown::new(&tab.code.text)
        .style(style)
        .scroll_wide(true)
        .autolink(true)
        .on_link_tx(State::follow_link)
        .link_help(|url| Some(url.to_owned()))
        .images(move |src| {
            let path = workspace::linked_file(&document, src)?;
            // Only preload local images found by the project scan.
            if !FileKind::for_path(&path).is_image() || files.binary_search(&path).is_err() {
                return None;
            }
            let cache = cache.as_ref()?;
            let mut images = images.borrow_mut();
            Some(
                images
                    .entry(path)
                    .or_insert_with_key(|path| cache.file(path, 768., 2.))
                    .clone(),
            )
        })
        .image_frame(|image, frame| {
            let src = frame.src.to_owned();
            image
                .help(src.clone())
                .on_press(move |s: &mut State, tx: &mut Tx| s.follow_link(&src, tx))
        })
        .build(&t.kit);
    let document = col().w_full().max_w(740.).self_center().child(markdown);
    col()
        .key(format!("preview-{}", tab.path.display()))
        .grow(1.)
        .min_h(0.)
        .fill(t.bg)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .px(32.)
        .pt(30.)
        .pb(64.)
        .child(document)
}

pub(super) fn csv_view(source: &str, t: &Theme) -> El {
    let outer = col()
        .key("csv-scroll")
        .grow(1.)
        .min_h(0.)
        .fill(t.bg)
        .scroll_xy()
        .px(24.)
        .py(20.);
    match workspace::table(source) {
        Err(error) => outer.child(
            col()
                .max_w(520.)
                .gap(6.)
                .fill(t.surface)
                .border(1., t.border)
                .radius(10.)
                .px(14.)
                .py(12.)
                .child(t.label("Could not read CSV", 13., 600.).color(t.danger))
                .child(
                    t.label(&error.to_string(), 12., 400.)
                        .color(t.muted)
                        .truncate(),
                ),
        ),
        Ok(rows) => {
            let truncated = rows.len() > 500 || rows.iter().any(|row| row.len() > 40);
            let mut wrap = col().gap(10.).items_start();
            if truncated {
                wrap = wrap.child(t.pill("Showing up to 500 rows and 40 columns", t.muted, None));
            }
            let mut table = col()
                .key("csv-table")
                .radius(10.)
                .border(1., t.border)
                .fill(t.bg)
                .clip_rounded(10.);
            for (index, record) in rows.iter().take(500).enumerate() {
                let header = index == 0;
                let number = if header {
                    String::new()
                } else {
                    index.to_string()
                };
                let mut line = row()
                    .h(32.)
                    .items_center()
                    .border_sides([0., 0., 1., 0.], t.border_soft)
                    .fill(if header {
                        t.surface
                    } else if index % 2 == 0 {
                        t.panel
                    } else {
                        t.bg
                    })
                    .child(
                        row()
                            .w(46.)
                            .h(32.)
                            .pr(8.)
                            .items_center()
                            .justify_end()
                            .border_sides([0., 1., 0., 0.], t.border_soft)
                            .child(t.label(&number, 11., 500.).color(t.faint)),
                    );
                for field in record.iter().take(40) {
                    line = line.child(
                        row()
                            .w(168.)
                            .h(32.)
                            .items_center()
                            .border_sides([0., 1., 0., 0.], t.border_soft)
                            .child(
                                t.label(field, 12.5, if header { 600. } else { 400. })
                                    .color(if header { t.ink } else { t.muted })
                                    .w_full()
                                    .min_w(0.)
                                    .px(10.),
                            ),
                    );
                }
                table = table.child(line);
            }
            outer.child(wrap.child(table))
        }
    }
}
