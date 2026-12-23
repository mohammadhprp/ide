use crate::{Report, State, tools, workspace};
use rune::{Align, Color, Cx, El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::{CodeEditor, Kit, Markdown, syntax::lang_for_path};

struct Theme {
    paper: Color,
    side: Color,
    field: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    selection: Color,
}

impl Theme {
    fn new(dark: bool) -> Self {
        let c = |light, night| Color::srgb(if dark { night } else { light });
        Self {
            paper: c(0xffffff, 0x19191d),
            side: c(0xf5f5f8, 0x232328),
            field: c(0xe9e9ee, 0x323239),
            ink: c(0x202026, 0xf3f3f6),
            muted: c(0x686875, 0xababba),
            accent: c(0x5341cc, 0xb9aaff),
            selection: c(0xe2defc, 0x403762),
        }
    }

    fn label(&self, value: &str, size: f32, weight: f32) -> El {
        text(value.to_owned()).font(TextStyle::new(size, weight)).color(self.ink).truncate()
    }

    fn button(&self, id: &str, label: &str, active: bool) -> El {
        row().key(id.to_owned()).role("button").label(label.to_owned())
            .items_center().h(28.).px(9.).radius(7.).hover(self.field)
            .fill(if active { self.selection } else { Color::srgba(0) })
            .child(self.label(label, 13., 550.).color(if active { self.accent } else { self.ink }))
    }

    fn field(&self, id: &'static str, hint: &str, edit: &TextEdit, lens: fn(&mut State) -> &mut TextEdit) -> El {
        text_input(edit, TextStyle::new(13., 400.)).key(id).label(hint.to_owned())
            .placeholder(hint.to_owned(), self.muted).single_line().color(self.ink)
            .caret(self.accent, self.selection).align_y(Align::Center)
            .no_focus_ring().h(30.).px(9.).radius(8.).fill(self.field).on_edit(lens)
    }

    fn sidebar(&self, s: &State, inset: f32) -> El {
        let title = row().h(52.).pl(inset + 8.).pr(10.).items_center().window_drag()
            .child(el().grow(1.))
            .child(self.button("open", "Open folder…", false).on_press(State::choose));
        let query = s.search.text.to_lowercase();
        let mut files = col().key(format!("files-{query}")).min_h(0.).grow(1.).gap(2.)
            .scroll(ScrollSpec { stick_bottom: false });
        if let Some(root) = &s.root {
            let mut shown = 0;
            for path in &s.files {
                let relative = path.strip_prefix(root).unwrap_or(path);
                if !relative.to_string_lossy().to_lowercase().contains(&query) {
                    continue;
                }
                if shown == s.limit {
                    files = files.child(self.button("more", "Show more", true)
                        .on_press(|s: &mut State| s.limit += 150));
                    break;
                }
                shown += 1;
                let file = path.clone();
                let name = relative.file_name().unwrap_or_default().to_string_lossy();
                let parent = relative.parent().unwrap_or(root).to_string_lossy();
                let selected = s.path.as_ref() == Some(path);
                let mut entry = col().key(format!("file-{shown}")).px(10.).py(7.).gap(3.)
                    .radius(8.).hover(self.field).role("button").label(name.to_string())
                    .child(self.label(&name, 13., 550.))
                    .child(self.label(if parent.is_empty() { "Project root" } else { &parent }, 12., 400.).color(self.muted))
                    .on_press(move |s: &mut State| s.open(file.clone()));
                if selected {
                    entry = entry.fill(self.selection);
                }
                files = files.child(entry);
            }
            if shown == 0 {
                files = files.child(self.label("No matching files", 13., 400.).color(self.muted));
            }
        }
        let count = format!("{} files", s.files.len());
        let project = s.root.as_ref().and_then(|p| p.file_name()).and_then(|p| p.to_str()).unwrap_or("ide");
        col().w(248.).h_full().fill(self.side).px(10.).gap(8.)
            .child(title)
            .child(self.field("search", "Search files and paths", &s.search, |s| &mut s.search))
            .child(files)
            .child(row().h(36.).px(7.).items_center().gap(8.)
                .child(self.label(project, 12., 600.).grow(1.).min_w(0.))
                .child(self.label(&count, 12., 400.).color(self.muted)))
    }

    fn toolbar(&self, s: &State, ext: &str) -> El {
        let name = s.path.as_ref().and_then(|p| p.file_name()).and_then(|p| p.to_str()).unwrap_or("ide");
        let title = s.report.as_ref().map(|r| r.0.as_str()).unwrap_or(name);
        let mut bar = row().h(52.).items_center().window_drag().px(16.).gap(5.)
            .child(self.label(title, 15., 600.).grow(1.).min_w(0.));
        if s.report.is_some() {
            bar = bar.child(self.button("back", "Back to files", true)
                .on_press(|s: &mut State| s.report = None));
        } else if s.path.is_some() {
            if matches!(ext, "md" | "markdown" | "csv") {
                bar = bar.child(self.button("preview", if s.preview { "Source" } else { "Preview" }, s.preview)
                    .on_press(|s: &mut State| s.preview = !s.preview));
            }
            if s.dirty() {
                bar = bar.child(self.button("discard", "Discard…", false).on_press(|s: &mut State| {
                    if tools::run(std::path::Path::new("/"), "/usr/bin/osascript",
                        &["-e", "display dialog \"Discard unsaved edits?\" buttons {\"Cancel\", \"Discard\"} default button \"Cancel\" cancel button \"Cancel\""]).is_ok() {
                        s.code = TextEdit::new(s.original.clone());
                        if let Some(path) = s.path.clone() {
                            s.open(path);
                        }
                    }
                }));
            }
            bar = bar.child(self.button("save", if s.dirty() { "• Save" } else { "Save" }, s.dirty())
                .on_press(|s: &mut State| s.save()));
        }
        bar.child(self.field("find", "Find in text", &s.find, |s| &mut s.find)
            .w(145.).on_submit(State::next))
            .child(self.button("next", "Next", false).on_press(State::next))
    }

    fn repository(&self, s: &State) -> El {
        let mut bar = row().h(38.).px(10.).items_center().gap(2.).fill(self.side);
        for (title, report) in [
            ("Git", Report::Status), ("Diff", Report::Changes), ("Staged", Report::Staged),
            ("History", Report::History), ("PR", Report::Pulls), ("MR", Report::Merges),
        ] {
            let active = s.report.as_ref().is_some_and(|r| r.0 == title);
            bar = bar.child(self.button(title, title, active)
                .on_press(move |s: &mut State, tx: &mut Tx| s.load(title, move |root| report.load(root), tx)));
        }
        bar = bar.child(el().grow(1.))
            .child(self.field("number", "ID", &s.number, |s| &mut s.number).w(58.));
        for (label, github) in [("View PR", true), ("View MR", false)] {
            bar = bar.child(self.button(label, label, false)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    if let Ok(n) = s.number.text.trim().parse::<u64>() {
                        s.load(label, move |root| tools::review(root, github, n), tx);
                    } else {
                        s.notice = "Enter a request number".into();
                    }
                }));
        }
        bar
    }

    fn content(&self, s: &State, kit: &Kit, ext: &str) -> El {
        if let Some((_, report)) = &s.report {
            let editor = CodeEditor::new(report).key("editor").language("diff").read_only(true)
                .on_edit_opt(|s: &mut State| s.report.as_mut().map(|r| &mut r.1))
                .plain().build(kit);
            return col().key("source-scroll").grow(1.).min_h(0.)
                .scroll(ScrollSpec { stick_bottom: false }).child(editor);
        }
        let Some(path) = &s.path else {
            return col().grow(1.).center().gap(12.)
                .child(self.label("ide", 30., 650.).color(self.accent))
                .child(self.label("Open a folder with ⌘O, then find a file with ⌘P.", 14., 400.).color(self.muted))
                .child(self.button("start", "Open folder…", true).on_press(State::choose));
        };
        if !s.preview {
            let lang = lang_for_path(&path.to_string_lossy()).unwrap_or("text");
            let editor = CodeEditor::new(&s.code).key("editor").language(lang)
                .auto_indent(true).highlight_matching_brackets(true)
                .on_edit(|s: &mut State| &mut s.code)
                .on_change(|s: &mut State, _: &mut Tx| s.notice.clear())
                .plain().build(kit);
            return col().key("source-scroll").grow(1.).min_h(0.)
                .scroll(ScrollSpec { stick_bottom: false }).child(editor);
        }
        let panel = col().key("preview-pane").grow(1.).min_h(0.).px(24.).py(18.);
        if ext != "csv" {
            return panel.scroll(ScrollSpec { stick_bottom: false })
                .child(Markdown::new(&s.code.text).build(kit));
        }
        let mut grid = panel.scroll_xy();
        match workspace::table(&s.code.text) {
            Err(e) => grid.child(self.label(&e.to_string(), 13., 400.)),
            Ok(rows) => {
                if rows.len() > 500 || rows.iter().any(|r| r.len() > 40) {
                    grid = grid.child(self.label("Showing up to 500 rows and 40 columns", 12., 500.));
                }
                for (i, record) in rows.iter().take(500).enumerate() {
                    let mut line = row().h(30.).items_center()
                        .fill(if i == 0 { self.selection } else if i % 2 == 0 { self.side } else { self.paper });
                    line = line.child(self.label(&(i + 1).to_string(), 12., 500.).color(self.muted).w(48.));
                    for field in record.iter().take(40) {
                        line = line.child(self.label(field, 13., if i == 0 { 600. } else { 400. }).w(165.).px(8.));
                    }
                    grid = grid.child(line);
                }
                grid
            }
        }
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = Theme::new(dark);
    let ext = s.path.as_ref().and_then(|p| p.extension()).and_then(|v| v.to_str())
        .unwrap_or("").to_ascii_lowercase();
    let mut body = col().grow(1.).min_w(0.).h_full().child(t.toolbar(s, &ext));
    if s.root.is_some() {
        body = body.child(t.repository(s));
    }
    let status = if s.pending.is_some() { "Loading…" } else if !s.notice.is_empty() {
        &s.notice
    } else if s.dirty() { "Unsaved changes" } else { "UTF-8" };
    body = body.child(t.content(s, &Kit::neutral(dark), &ext))
        .child(row().h(30.).px(14.).items_center().gap(10.).fill(t.side)
            .child(t.label(status, 12., 500.).color(t.muted).grow(1.).min_w(0.))
            .child(t.label(&s.update_status, 12., 400.).color(t.muted).max_w(300.))
            .children(s.updates.is_none().then(|| {
                let ready = s.ready_update.is_some();
                let label = if ready { "Install & Relaunch" } else { "Check for Updates" };
                t.button("update", label, ready).on_press(State::update_action)
            })));
    row().w_full().h_full().fill(t.paper)
        .child(t.sidebar(s, cx.titlebar_inset()))
        .child(el().w(1.).h_full().fill(t.field))
        .child(body)
}
