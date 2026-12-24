use super::file_actions::file_menu;
use super::icons::{ICON_GIT, file_glyph};
use super::theme::Theme;
use crate::app::review::Git;
use crate::app::state::{Panel, State};
use crate::tools::{Item, Section, Target};
use rune::{Color, El, PopupItem, PopupMenu, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::glyphs;

fn branch_menu(s: &mut State, tx: &mut Tx) {
    let Some(git) = &s.git else { return };
    let listing = &git.listing;
    let mut menu =
        PopupMenu::new().item(PopupItem::new("Switch Branch", "Switch Branch").enabled(false));
    if listing.branches.is_empty() {
        menu = menu.item(PopupItem::new("No branches", "No local branches yet").enabled(false));
    }
    for branch in &listing.branches {
        let current = *branch == listing.branch;
        menu = menu.item(
            PopupItem::new(branch, branch)
                .checked(current)
                .enabled(!current && s.switching.is_none()),
        );
    }
    tx.popup_menu(menu, "git-branch", |s: &mut State, picked, tx| {
        if let Some(branch) = picked {
            s.switch_branch(branch.to_owned(), tx);
        }
    });
}

pub(super) fn source_control(s: &State, git: &Git, t: &Theme) -> El {
    let section = git.section;
    let branch = &git.listing.branch;
    let header = t
        .button("git-branch", "Switch Branch", false)
        .justify_start()
        .gap(6.)
        .pl(6.)
        .child(t.icon(&ICON_GIT, 16., t.muted))
        .child(
            t.label(if branch.is_empty() { "Git" } else { branch }, 17., 650.)
                .min_w(0.)
                .shrink()
                .help(branch.clone()),
        )
        .child(t.icon(&glyphs::CHEVRON_DOWN, 12., t.muted))
        .help("Switch Branch")
        .on_press(branch_menu);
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
        if let Target::File { staged, .. } = item.target
            && !item.detail.is_empty()
        {
            let key = (staged, item.detail.clone());
            let closed = git.collapsed.contains(&key);
            if index == 0 || index == unstaged || items[index - 1].detail != item.detail {
                let count = items[index..].iter().take_while(|i| i.detail == item.detail
                    && matches!(i.target, Target::File {staged: current,..} if current == staged)).count();
                list = list.child(
                    t.button(
                        &format!("git-folder-{staged}-{}", item.detail),
                        &item.detail,
                        false,
                    )
                    .px(6.)
                    .gap(5.)
                    .h(30.)
                    .child(t.icon(
                        if closed {
                            &glyphs::CHEVRON_RIGHT
                        } else {
                            &glyphs::CHEVRON_DOWN
                        },
                        12.,
                        t.faint,
                    ))
                    .child(t.icon(
                        if closed {
                            &glyphs::FOLDER
                        } else {
                            &glyphs::FOLDER_OPEN
                        },
                        15.,
                        t.warning,
                    ))
                    .child(t.label(&item.detail, 13., 550.).grow(1.).min_w(0.))
                    .child(t.label(&count.to_string(), 11.5, 450.).color(t.muted))
                    .help(item.detail.clone())
                    .on_press(move |s: &mut State| {
                        if let Some(git) = &mut s.git
                            && !git.collapsed.remove(&key)
                        {
                            git.collapsed.insert(key.clone());
                        }
                    }),
                );
            }
            if closed {
                continue;
            }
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
        Target::File { status, path, .. } => {
            if !detail.is_empty() {
                line = line.pl(27.);
            }
            line = line.h(30.).help(path.clone());
            detail.clear();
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
