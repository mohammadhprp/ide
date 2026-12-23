use crate::{FileKind, Git, Item, Panel, Section, State, Tab, Target, workspace};
use rune::{
    Align, Color, Cx, El, Icon, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input,
};
use rune::{PointerPress, PopupItem, PopupMenu};
use rune_kit::{
    CodeEditor, Kit, Markdown, MarkdownStyle, glyphs,
    syntax::{Syntax, SyntaxTheme, lang_for_path},
};
use std::path::Path;

const EXPLORER_W: f32 = 246.;

static MARK: Icon = Icon {
    name: "ide-mark",
    view: 20.,
    body: r#"<path d="M2 17 7 3h4L6 17zm8 0 5-14h4l-5 14z" fill="currentColor"/>"#,
};

static SIDEBAR: Icon = Icon {
    name: "ide-sidebar",
    view: 16.0,
    body: r#"<rect x="1" y="2" width="14" height="12" rx="2" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M6 2v12 M3 5h1 M3 7h1 M3 9h1" stroke="currentColor" stroke-width="1.2"/>"#,
};

static ICON_REFRESH: Icon = Icon {
    name: "ide-refresh",
    view: 16.0,
    body: r#"<path d="M12.8 8A4.8 4.8 0 1 1 11.4 4.6" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round"/><path d="M12.9 2.6v2.6h-2.6" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

static ICON_GIT: Icon = Icon {
    name: "ide-git",
    view: 16.0,
    body: r#"<circle cx="4.5" cy="3" r="1.5" fill="currentColor"/><circle cx="4.5" cy="13" r="1.5" fill="currentColor"/><circle cx="11.5" cy="13" r="1.5" fill="currentColor"/><path d="M4.5 4.5v7M11.5 11.5V8a2 2 0 0 0-2-2h-5" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

struct Theme {
    dark: bool,
    kit: Kit,
    syntax: SyntaxTheme,
    bg: Color,
    side: Color,
    panel: Color,
    surface: Color,
    raised: Color,
    hover: Color,
    pressed: Color,
    ink: Color,
    muted: Color,
    faint: Color,
    accent: Color,
    accent_soft: Color,
    on_accent: Color,
    border: Color,
    border_soft: Color,
    field: Color,
    danger: Color,
    warning: Color,
    code_bg: Color,
    selection: Color,
    cursor: Color,
}

impl Theme {
    fn new(dark: bool) -> Self {
        let pick =
            |dark_hex: u32, light_hex: u32| Color::srgb(if dark { dark_hex } else { light_hex });
        let bg = pick(0x000000, 0xffffff);
        let side = pick(0x0a0a0a, 0xfafafa);
        let panel = pick(0x0a0a0a, 0xfafafa);
        let surface = pick(0x111111, 0xf5f5f5);
        let raised = pick(0x1a1a1a, 0xffffff);
        let ink = pick(0xededed, 0x171717);
        let muted = pick(0xa1a1a1, 0x666666);
        let faint = pick(0x666666, 0x7d7d7d);
        let accent = pick(0x52a8ff, 0x0068d6);
        let accent_soft = accent.alpha(if dark { 0.16 } else { 0.10 });
        let on_accent = pick(0x000000, 0xffffff);
        let border = pick(0x262626, 0xe5e5e5);
        let border_soft = pick(0x1a1a1a, 0xefefef);
        let field = pick(0x111111, 0xf5f5f5);
        let danger = pick(0xff6166, 0xcb2a2f);
        let success = pick(0x62c073, 0x297a3a);
        let warning = pick(0xf7b955, 0x7a4500);
        let code_bg = pick(0x000000, 0xffffff);
        let selection = pick(0x404859, 0xb9d6ff);
        let cursor = pick(0x528bff, 0x0068d6);
        let hover = if dark {
            Color::WHITE.alpha(0.07)
        } else {
            Color::BLACK.alpha(0.05)
        };
        let pressed = if dark {
            Color::WHITE.alpha(0.12)
        } else {
            Color::BLACK.alpha(0.09)
        };

        let mut kit = Kit::neutral(dark);
        {
            let c = &mut kit.c;
            c.page = bg;
            c.bg_base = bg;
            c.bg_deep = bg;
            c.layer_01 = side;
            c.layer_02 = surface;
            c.layer_03 = raised;
            c.layer_04 = pick(0x1f1f1f, 0xeaeaea);
            c.bg_inverse = ink;
            c.bg_contrast = ink;
            c.bg_button_neutral = raised;
            c.bg_icon_button_contrast = ink;
            c.bg_accent = accent;
            c.submit_highlight = Color::WHITE.alpha(0.18);
            c.submit_hover = Color::WHITE.alpha(0.12);
            c.submit_fg = on_accent;
            c.submit_icon = on_accent;
            c.text_base = ink;
            c.text_muted = muted;
            c.text_faint = faint;
            c.text_inverse = bg;
            c.text_contrast = bg;
            c.text_accent = accent;
            c.icon_base = ink;
            c.icon_muted = muted;
            c.icon_faint = faint;
            c.icon_inverse = bg;
            c.icon_contrast = bg;
            c.icon_accent = accent;
            c.border_muted = border_soft;
            c.border_base = border;
            c.border_strong = pick(0x333333, 0xc9c9c9);
            c.border_focus = accent;
            c.hover = hover;
            c.pressed = pressed;
            c.contrast_hover = if dark {
                Color::WHITE.alpha(0.10)
            } else {
                Color::BLACK.alpha(0.08)
            };
            c.contrast_pressed = if dark {
                Color::WHITE.alpha(0.18)
            } else {
                Color::BLACK.alpha(0.14)
            };
            c.scrim = Color::BLACK.alpha(0.35);
            c.knob = ink;
            c.knob_on = on_accent;
            let state = |fg: Color| rune_kit::StateColors {
                bg: fg.alpha(0.14),
                fg,
                border: fg.alpha(0.36),
                icon: fg,
            };
            c.success = state(success);
            c.warning = state(warning);
            c.danger = state(danger);
            c.info = state(accent);
            c.surface_base = surface;
            c.surface_weak = side;
            c.surface_hover = raised;
            c.surface_raised = raised;
            c.surface_raised_base = raised;
            c.surface_raised_hover = pick(0x1f1f1f, 0xeaeaea);
            c.surface_float = raised;
            c.surface_disabled = surface;
            c.border_weak = border_soft;
            c.border_hover = pick(0x333333, 0xc9c9c9);
            c.border_active = accent;
            c.border_disabled = border_soft;
            c.text_strong = ink;
            c.text_weak = muted;
            c.text_invert_strong = bg;
            c.icon_weaker = faint;
            c.std_border = border;
            c.std_icon = muted;
            c.std_icon_invert = bg;
            c.std_icon_strong = ink;
            c.std_text = ink;
        }
        kit.ty.mono = code_style();
        let blue = pick(0x61afef, 0x0068d6);
        let green = pick(0x98c379, 0x297a3a);
        let red = pick(0xe06c63, 0xcb2a2f);
        let syntax = SyntaxTheme::from_kit(&kit)
            .with(Syntax::Comment, pick(0x8b949e, 0x6b7280))
            .with(Syntax::String, green)
            .with(Syntax::Regex, green)
            .with(Syntax::Number, pick(0xd19a66, 0xa4520a))
            .with(Syntax::Keyword, pick(0xc678dd, 0x7820bc))
            .with(Syntax::Type, blue)
            .with(Syntax::Function, blue)
            .with(Syntax::Property, blue)
            .with(Syntax::Attribute, blue)
            .with(Syntax::Link, blue)
            .with(Syntax::Operator, pick(0x56b6c2, 0x0f766e))
            .with(Syntax::Punctuation, pick(0xabb2bf, 0x525252))
            .with(Syntax::Variable, pick(0xe06c75, 0xcb2a2f))
            .with(Syntax::Parameter, pick(0xe5aa69, 0xa4520a))
            .with(Syntax::Heading, red)
            .with(Syntax::Inserted, success)
            .with(Syntax::Deleted, red);

        Self {
            dark,
            kit,
            syntax,
            bg,
            side,
            panel,
            surface,
            raised,
            hover,
            pressed,
            ink,
            muted,
            faint,
            accent,
            accent_soft,
            on_accent,
            border,
            border_soft,
            field,
            danger,
            warning,
            code_bg,
            selection,
            cursor,
        }
    }

    fn label(&self, value: &str, size: f32, weight: f32) -> El {
        text(value.to_owned())
            .font(TextStyle::new(size, weight))
            .color(self.ink)
            .truncate()
    }

    fn icon(&self, glyph: &'static Icon, size: f32, color: Color) -> El {
        rune::icon(glyph, size).color(color)
    }

    fn pill(&self, label: &str, color: Color, glyph: Option<&'static Icon>) -> El {
        let mut pill = row()
            .h(20.)
            .px(6.)
            .gap(4.)
            .items_center()
            .radius(5.)
            .fill(color.alpha(0.12));
        if let Some(glyph) = glyph {
            pill = pill.child(self.icon(glyph, 10., color));
        }
        pill.child(
            text(label.to_owned())
                .font(TextStyle::new(10.5, 600.0))
                .color(color)
                .truncate(),
        )
    }

    fn button(&self, key: &str, label: &str, active: bool) -> El {
        row()
            .key(key.to_owned())
            .role("button")
            .label(label.to_owned())
            .h(28.)
            .center()
            .radius(6.)
            .fill(if active {
                self.accent_soft
            } else {
                Color::TRANSPARENT
            })
            .hover(self.hover)
            .press(self.pressed)
    }

    fn ghost(&self, key: &str, label: &str, active: bool) -> El {
        self.button(key, label, active).px(9.).child(
            self.label(label, 12.5, 500.)
                .color(if active { self.accent } else { self.muted }),
        )
    }

    fn icon_btn(&self, key: &str, glyph: &'static Icon, label: &str, active: bool) -> El {
        self.button(key, label, active).w(28.).child(self.icon(
            glyph,
            16.,
            if active { self.accent } else { self.muted },
        ))
    }

    fn action(&self, key: &str, glyph: &'static Icon, label: &str, active: bool) -> El {
        self.button(key, label, active)
            .px(9.)
            .gap(5.)
            .child(self.icon(glyph, 13., if active { self.accent } else { self.muted }))
            .child(
                self.label(label, 12.5, 500.)
                    .color(if active { self.accent } else { self.ink }),
            )
    }

    fn primary(&self, key: &str, label: &str) -> El {
        self.button(key, label, false)
            .px(11.)
            .fill(self.accent)
            .hover(Color::WHITE.alpha(if self.dark { 0.16 } else { 0.12 }))
            .press(Color::BLACK.alpha(0.12))
            .child(
                text(label.to_owned())
                    .font(TextStyle::new(12.5, 600.0))
                    .color(self.on_accent)
                    .truncate(),
            )
    }

    fn secondary(&self, key: &str, label: &str) -> El {
        self.button(key, label, false)
            .px(10.)
            .fill(self.raised)
            .border(1., self.border)
            .child(self.label(label, 12.5, 500.))
    }

    fn field(
        &self,
        edit: &TextEdit,
        key: &'static str,
        hint: &str,
        lens: fn(&mut State) -> &mut TextEdit,
    ) -> El {
        text_input(edit, TextStyle::new(12.5, 400.))
            .key(key)
            .label(hint.to_owned())
            .placeholder(hint.to_owned(), self.faint)
            .single_line()
            .color(self.ink)
            .caret(self.cursor, self.selection)
            .align_y(Align::Center)
            .h(28.)
            .px(8.)
            .radius(6.)
            .fill(self.field)
            .border(1., self.border_soft)
            .on_edit(lens)
    }
}

fn code_style() -> TextStyle {
    TextStyle::new(13.0, 400.0).mono().lh(21.0)
}

fn project_name(s: &State) -> String {
    s.root
        .as_ref()
        .and_then(|root| root.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("ide")
        .to_owned()
}

fn display_path(s: &State, path: &Path) -> String {
    s.root
        .as_ref()
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn file_glyph(name: &str) -> &'static Icon {
    if FileKind::for_path(Path::new(name)).is_image() {
        return &glyphs::FILE_IMAGE;
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "md" | "markdown" | "txt" | "csv" | "json" | "toml" | "yaml" | "yml" | "lock" => {
            &glyphs::FILE_TEXT
        }
        _ => &glyphs::FILE_CODE,
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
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

fn sidebar_button(t: &Theme) -> El {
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

fn explorer(s: &State, t: &Theme) -> El {
    let heading = row()
        .pl(16.)
        .pr(10.)
        .items_center()
        .child(t.label(&project_name(s), 19., 680.).grow(1.))
        .child(
            t.icon_btn("activity-refresh", &ICON_REFRESH, "Refresh folder", false)
                .help("Refresh folder")
                .on_press(State::refresh),
        );
    let search = row().px(10.).py(8.).child(
        t.field(&s.search, "search", "Search files", |s| &mut s.search)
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

fn file_menu(element: El, path: &Path, directory: bool) -> El {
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
            Some("rename" | "trash") => s.prompt_file(path.clone(), picked == Some("rename"), tx),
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
                        s.select_tab(index);
                        s.save();
                    }
                }
            }
            _ => {}
        });
    })
}

fn tree_view(s: &State, t: &Theme) -> El {
    let query = s.search.text.trim();
    let filtering = !query.is_empty();
    let Some(root) = s.root.as_ref() else {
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
    let computed = if filtering {
        Some(workspace::tree(&s.files, root, query, &s.expanded))
    } else {
        None
    };
    let entries: &[workspace::TreeEntry] = match &computed {
        Some(entries) => entries,
        None => &s.tree,
    };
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
    for entry in entries.iter().take(s.limit) {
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
                .radius(6.)
                .hover(t.hover)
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
            let selected = s.active_tab().is_some_and(|tab| tab.path == entry.path);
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

fn file_prompt(s: &State, prompt: &crate::FilePrompt, t: &Theme) -> El {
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

fn tab_strip(s: &State, t: &Theme, inset: f32) -> El {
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
    let name = tab.name();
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
        .child(t.icon(file_glyph(&name), 13., if active { t.ink } else { t.faint }))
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
        if tab.kind.can_toggle_preview() {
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

fn find_bar(s: &State, t: &Theme) -> El {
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

fn source_control(s: &State, git: &Git, t: &Theme) -> El {
    let section = git.section;
    let branch = &git.listing.branch;
    let header = row()
        .items_center()
        .gap(6.)
        .pl(6.)
        .child(t.icon(&ICON_GIT, 16., t.muted))
        .child(
            t.label(if branch.is_empty() { "Git" } else { branch }, 17., 650.)
                .grow(1.)
                .help(branch.clone()),
        )
        .child(
            t.icon_btn("git-refresh", &ICON_REFRESH, "Refresh Git", false)
                .help("Refresh Git")
                .on_press(move |s: &mut State, tx: &mut Tx| s.load_section(section, tx)),
        );
    let mut picker = row().padding(3.).radius(9.).fill(t.surface);
    for choice in [Section::Changes, Section::History]
        .into_iter()
        .chain(s.repo.host.map(Section::Requests))
    {
        let active = choice == section;
        let title = choice.title();
        picker = picker.child(
            t.ghost(&format!("git-{title}"), title, false)
                .grow(1.)
                .px(6.)
                .h(26.)
                .fill(if active { t.raised } else { Color::TRANSPARENT })
                .on_press(move |s: &mut State, tx: &mut Tx| s.load_section(choice, tx)),
        );
    }
    let mut panel = col()
        .grow(1.)
        .min_h(0.)
        .px(10.)
        .gap(9.)
        .child(header)
        .child(picker);
    if let Section::Requests(host) = section {
        let hint = format!("{} · {} number", host.name(), host.request_name());
        panel = panel.child(
            row()
                .gap(4.)
                .child(
                    t.field(&s.number, "number", &hint, |s| &mut s.number)
                        .grow(1.)
                        .min_w(0.)
                        .on_submit(State::view_request),
                )
                .child(
                    t.icon_btn("view-request", &glyphs::ARROW_RIGHT, "Open request", false)
                        .on_press(State::view_request),
                ),
        );
    }
    let items = &git.listing.items;
    let mut list = col()
        .key(format!("git-list-{}", section.title()))
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if !git.error.is_empty() {
        list = list.child(
            text(git.error.clone())
                .font(TextStyle::new(12., 400.))
                .color(t.danger)
                .wrap_anywhere()
                .px(6.)
                .py(8.),
        );
    } else if items.is_empty() {
        let message = if git.loading.is_some() {
            "Loading…"
        } else {
            match section {
                Section::Changes => "Working tree clean",
                Section::History => "No commits yet",
                Section::Requests(_) => "No open requests",
            }
        };
        list = list.child(t.label(message, 13., 500.).color(t.muted).mx(6.).my(10.));
    }
    let unstaged =
        items.partition_point(|i| !matches!(i.target, Target::File { staged: true, .. }));
    for (index, item) in items.iter().take(git.limit).enumerate() {
        if section == Section::Changes && (index == 0 || index == unstaged) {
            let (title, count) = if index < unstaged {
                ("Working tree", unstaged)
            } else {
                ("Staged", items.len() - unstaged)
            };
            list = list.child(
                row()
                    .h(30.)
                    .items_center()
                    .px(6.)
                    .child(t.label(title, 12., 600.).color(t.muted).grow(1.))
                    .child(t.label(&count.to_string(), 12., 450.).color(t.muted)),
            );
        }
        let active = matches!(&s.panel, Panel::Report(report) if report.item.target == item.target);
        let line = git_row(t, item, index, active);
        list = list.child(match &item.target {
            Target::File { path, status, .. } if *status != 'D' => {
                file_menu(line, &git.listing.root.join(path), false)
            }
            _ => line,
        });
    }
    if items.len() > git.limit {
        list = list.child(
            t.ghost("git-more", "Show more", false)
                .on_press(|s: &mut State| {
                    if let Some(git) = &mut s.git {
                        git.limit += 150;
                    }
                }),
        );
    }
    panel.child(list)
}

fn git_row(t: &Theme, item: &Item, index: usize, active: bool) -> El {
    let mut line = t
        .button(&format!("git-item-{index}"), &item.title, active)
        .h(if item.detail.is_empty() { 34. } else { 49. })
        .px(7.)
        .gap(8.)
        .help(format!("{}\n{}", item.title, item.detail));
    let mut detail = item.detail.clone();
    let mut badge = None;
    match &item.target {
        Target::File { status, .. } => {
            let color = match status {
                'A' | '?' => t.kit.c.success.fg,
                'D' | 'U' => t.danger,
                _ => t.warning,
            };
            line = line.child(t.icon(file_glyph(&item.title), 15., t.muted));
            let label = if *status == '?' {
                "New".into()
            } else {
                status.to_string()
            };
            badge = Some(t.pill(&label, color, None));
        }
        Target::Commit(hash) => {
            line = line.child(
                col()
                    .w(10.)
                    .h_full()
                    .items_center()
                    .child(el().w(1.).grow(1.).fill(t.border))
                    .child(el().size(8., 8.).radius(4.).border(1.5, t.accent))
                    .child(el().w(1.).grow(1.).fill(t.border)),
            );
            detail = format!("{} · {}", &hash[..7], detail);
        }
        Target::Request(..) => line = line.child(t.icon(&ICON_GIT, 15., t.kit.c.success.fg)),
    }
    let mut labels = col()
        .grow(1.)
        .min_w(0.)
        .gap(3.)
        .child(t.label(&item.title, 13., 550.));
    if !detail.is_empty() {
        labels = labels.child(t.label(&detail, 11.5, 400.).color(t.muted));
    }
    let item = item.clone();
    line.child(labels)
        .children(badge)
        .on_press(move |s: &mut State, tx: &mut Tx| s.inspect(item.clone(), tx))
}

fn group_color(index: usize) -> Color {
    const COLORS: [u32; 7] = [
        0xffce33, 0x52a8ff, 0x44c79d, 0xb69aff, 0xf68670, 0x58cadb, 0xec8bbc,
    ];
    Color::srgb(COLORS[index % COLORS.len()])
}

fn overview(s: &State, t: &Theme) -> El {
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

fn skim_bar(s: &State, t: &Theme, group: usize, position: usize, tab: &Tab) -> El {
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

fn content(s: &State, t: &Theme) -> El {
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

fn welcome(s: &State, t: &Theme) -> El {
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

fn markdown_view(s: &State, tab: &Tab, t: &Theme) -> El {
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

fn csv_view(source: &str, t: &Theme) -> El {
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

fn status_bar(s: &State, t: &Theme) -> El {
    let mut left = row().items_center().gap(6.).min_w(0.).grow(1.);
    if s.pending.is_some() || s.git.as_ref().is_some_and(Git::busy) {
        left = left
            .child(el().size(6., 6.).radius(3.).fill(t.accent))
            .child(t.label("Loading…", 11.5, 500.).color(t.muted));
    } else if !s.notice.is_empty() {
        left = left.child(t.label(&s.notice, 11.5, 450.).color(t.ink));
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
    let right = t.label(&info, 11.5, 450.).color(t.muted);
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
