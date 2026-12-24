use crate::workspace::FileKind;
use rune::Icon;
use rune_kit::glyphs;
use std::path::Path;

pub(super) static MARK: Icon = Icon {
    name: "ide-mark",
    view: 20.,
    body: r#"<path d="M2 17 7 3h4L6 17zm8 0 5-14h4l-5 14z" fill="currentColor"/>"#,
};

pub(super) static SIDEBAR: Icon = Icon {
    name: "ide-sidebar",
    view: 16.0,
    body: r#"<rect x="1" y="2" width="14" height="12" rx="2" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M6 2v12 M3 5h1 M3 7h1 M3 9h1" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub(super) static ICON_GIT: Icon = Icon {
    name: "ide-git",
    view: 16.0,
    body: r#"<circle cx="4.5" cy="3" r="1.5" fill="currentColor"/><circle cx="4.5" cy="13" r="1.5" fill="currentColor"/><circle cx="11.5" cy="13" r="1.5" fill="currentColor"/><path d="M4.5 4.5v7M11.5 11.5V8a2 2 0 0 0-2-2h-5" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(super) fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub(super) fn file_glyph(name: &str) -> &'static Icon {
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
