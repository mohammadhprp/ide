use std::path::Path;
use std::process::{Command, Stdio};

pub fn run(root: &Path, name: &str, args: &[&str]) -> Result<String, String> {
    let path = std::env::var("PATH").unwrap_or_default();
    let output = Command::new(name)
        .current_dir(root)
        .env("PATH", format!("/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:{path}"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env("PAGER", "cat")
        .stdin(Stdio::null())
        .args(args)
        .output()
        .map_err(|e| format!("{name}: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!("{name}: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

#[derive(Clone, Copy)]
pub enum Report {
    Status,
    Changes,
    Staged,
    History,
    Pulls,
    Merges,
}

impl Report {
    pub fn load(self, root: &Path) -> Result<String, String> {
        match self {
            Self::Status => run(root, "git", &["status", "--short", "--branch"]),
            Self::Changes => run(root, "git", &["diff", "--no-ext-diff", "--no-textconv"]),
            Self::Staged => run(root, "git", &["diff", "--cached", "--no-ext-diff", "--no-textconv"]),
            Self::History => run(root, "git", &["log", "-80", "--oneline", "--decorate"]),
            Self::Pulls => run(root, "gh", &["pr", "list", "--limit", "50"]),
            Self::Merges => run(root, "glab", &["mr", "list", "--per-page", "50"]),
        }
    }
}

pub fn review(root: &Path, github: bool, number: u64) -> Result<String, String> {
    let (cli, kind) = if github { ("gh", "pr") } else { ("glab", "mr") };
    let id = number.to_string();
    let info = run(root, cli, &[kind, "view", &id])?;
    let diff = run(root, cli, &[kind, "diff", &id])?;
    Ok(format!("{info}\n\n{diff}"))
}
