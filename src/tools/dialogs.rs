use super::command::run;
use std::path::Path;

/// Native macOS confirmation dialog. Returns `true` only when the user chooses the action button.
pub fn confirm(message: &str) -> bool {
    let escaped = message.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display dialog \"{escaped}\" buttons {{\"Cancel\", \"Discard\"}} default button \"Cancel\" cancel button \"Cancel\""
    );
    run(Path::new("/"), "/usr/bin/osascript", &["-e", &script]).is_ok()
}

pub enum CloseChoice {
    Save,
    Discard,
    Cancel,
}

pub fn confirm_close(path: &Path) -> CloseChoice {
    let script = r#"on run argv
        return button returned of (display dialog ("Save changes to " & item 1 of argv & "?") buttons {"Don’t Save", "Cancel", "Save"} default button "Save" cancel button "Cancel")
    end run"#;
    match run(
        Path::new("/"),
        "/usr/bin/osascript",
        &["-e", script, &path.to_string_lossy()],
    ) {
        Ok(answer) if answer.trim() == "Save" => CloseChoice::Save,
        Ok(answer) if answer.trim() == "Don’t Save" => CloseChoice::Discard,
        _ => CloseChoice::Cancel,
    }
}
