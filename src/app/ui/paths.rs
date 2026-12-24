use crate::app::state::State;
use std::path::Path;

pub(super) fn project_name(s: &State) -> String {
    s.root
        .as_ref()
        .and_then(|root| root.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("ide")
        .to_owned()
}

pub(super) fn display_path(s: &State, path: &Path) -> String {
    s.root
        .as_ref()
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}
