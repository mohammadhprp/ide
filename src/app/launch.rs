use super::state::State;
use super::ui;
use rune::{AppSpec, MenuItem, Shortcut, Titlebar, Tx};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

static FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/OpenMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/OpenMono-Bold.ttf"),
    include_bytes!("../../assets/fonts/OpenMono-Italic.ttf"),
];
pub(crate) fn run() {
    let spec = AppSpec {
        min_size: Some((860., 480.)),
        fonts: FONTS,
        families: ("system-ui", "OpenMono"),
        setup: Some(|s: &mut State, wake| {
            s.wake = Some(wake.clone());
            s.watch_folder();
            let changed = s.image_changed.clone();
            let cache = Rc::new(rune::ImageCache::new(Arc::new(move || {
                changed.store(true, Ordering::Relaxed);
                wake();
            })));
            for tab in &mut s.tabs {
                tab.load_image(&cache);
            }
            s.images = Some(cache);
        }),
        poll: Some(State::poll),
        ..AppSpec::new("ide", (1180., 760.), State::new, ui::view)
    };
    let mut app = rune::App::new(spec)
        .titlebar(Titlebar::new(52.))
        .on_close_request(|s, tx| match s.leave(tx) {
            rune::QuitResponse::Quit => rune::CloseResponse::Close,
            _ => rune::CloseResponse::Defer,
        })
        .on_quit_request(State::leave);
    app = app.menu_item(MenuItem::new(
        "Check for Updates…",
        |s: &mut State, tx: &mut Tx| {
            if s.ready_update.is_some() {
                s.notice = "Update ready. Choose Install & Relaunch in the sidebar.".into();
            } else {
                s.update_action(tx);
            }
        },
    ));
    type Action = fn(&mut State, &mut Tx);
    let commands: &[(&str, Option<&str>, &str, &str, Action)] = &[
        (
            "Toggle Sidebar",
            Some("cmd+ctrl+s"),
            "sidebar",
            "View",
            |s, _| s.toggle_sidebar(),
        ),
        (
            "Project Overview",
            Some("cmd+1"),
            "overview",
            "View",
            |s, _| s.overview(),
        ),
        (
            "Previous File in Group",
            Some("cmd+["),
            "skim-prev",
            "View",
            |s, _| s.step_skim(-1),
        ),
        (
            "Next File in Group",
            Some("cmd+]"),
            "skim-next",
            "View",
            |s, _| s.step_skim(1),
        ),
        ("Keep in Tabs", Some("cmd+enter"), "keep", "View", |s, _| {
            s.keep_skim()
        }),
        ("Open Folder…", Some("cmd+o"), "open", "File", State::choose),
        ("Refresh Folder", None, "refresh", "File", State::refresh),
        (
            "Open File(s)…",
            Some("cmd+shift+o"),
            "open-files",
            "File",
            State::choose_files,
        ),
        ("Save", Some("cmd+s"), "save", "File", |s, _| s.save()),
        (
            "Save As…",
            Some("cmd+shift+s"),
            "save-as",
            "File",
            State::save_as,
        ),
        ("Reload from Disk", None, "reload", "File", |s, _| {
            s.reload()
        }),
        ("Close Tab", Some("cmd+w"), "close-tab", "File", |s, _| {
            s.close_active()
        }),
        ("Open Recent…", None, "recent", "File", ui::open_recent),
        ("Find…", Some("cmd+f"), "find", "Edit", State::show_find),
        ("Find Next", Some("cmd+g"), "next", "Edit", State::next),
        (
            "Quick Open…",
            Some("cmd+p"),
            "search",
            "Edit",
            State::quick_open,
        ),
        (
            "Next Tab",
            Some("ctrl+tab"),
            "next-tab",
            "View",
            State::next_tab,
        ),
        (
            "Previous Tab",
            Some("ctrl+shift+tab"),
            "prev-tab",
            "View",
            State::prev_tab,
        ),
    ];
    for &(title, key, id, menu, action) in commands {
        let mut item = MenuItem::new(title, action).id(id).menu(menu);
        if let Some(key) = key {
            item = item.key_equivalent(
                key.parse::<Shortcut>()
                    .expect("valid built-in keyboard shortcut"),
            );
        }
        app = app.menu_item(item);
    }
    app.run();
}
