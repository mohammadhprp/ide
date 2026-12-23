use std::path::Path;
use std::process::{Command, Stdio};

pub fn run(root: &Path, name: &str, args: &[&str]) -> Result<String, String> {
    let path = std::env::var("PATH").unwrap_or_default();
    let output = Command::new(name)
        .current_dir(root)
        .env(
            "PATH",
            format!("/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:{path}"),
        )
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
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
        Err(format!(
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
    GitLab,
}

impl Host {
    pub fn name(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
        }
    }

    pub fn request_name(self) -> &'static str {
        match self {
            Self::GitHub => "PR",
            Self::GitLab => "MR",
        }
    }

    pub fn cli(self) -> &'static str {
        match self {
            Self::GitHub => "gh",
            Self::GitLab => "glab",
        }
    }

    pub fn request_kind(self) -> &'static str {
        match self {
            Self::GitHub => "pr",
            Self::GitLab => "mr",
        }
    }

    pub fn request_plural(self) -> &'static str {
        match self {
            Self::GitHub => "PRs",
            Self::GitLab => "MRs",
        }
    }
}

/// Native macOS confirmation dialog. Returns `true` only when the user chooses the action button.
pub fn confirm(message: &str) -> bool {
    let escaped = message.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display dialog \"{escaped}\" buttons {{\"Cancel\", \"Discard\"}} default button \"Cancel\" cancel button \"Cancel\""
    );
    run(Path::new("/"), "/usr/bin/osascript", &["-e", &script]).is_ok()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Repo {
    pub is_git: bool,
    pub host: Option<Host>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Changes,
    History,
    Requests(Host),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File {
        path: String,
        staged: bool,
        status: char,
    },
    Commit(String),
    Request(Host, u64),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub target: Target,
    pub title: String,
    pub detail: String,
}

#[derive(Default)]
pub struct Listing {
    pub root: std::path::PathBuf,
    pub branch: String,
    pub items: Vec<Item>,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Changes => "Changes",
            Self::History => "History",
            Self::Requests(host) => host.request_plural(),
        }
    }

    pub fn load(self, root: &Path) -> Result<Listing, String> {
        let branch = run(root, "git", &["branch", "--show-current"])?;
        let branch = if branch.trim().is_empty() {
            format!(
                "Detached · {}",
                run(root, "git", &["rev-parse", "--short", "HEAD"])?.trim()
            )
        } else {
            branch.trim().to_owned()
        };
        let items = match self {
            Self::Changes => changes(&run(
                root,
                "git",
                &["status", "--porcelain=v1", "-z", "-uall", "--no-renames"],
            )?),
            Self::History => {
                if run(root, "git", &["rev-parse", "--verify", "HEAD"]).is_err() {
                    Vec::new()
                } else {
                    let log = run(
                        root,
                        "git",
                        &["log", "-80", "-z", "--format=%H%x00%s%x00%an%x00%ar"],
                    )?;
                    history(&log)
                }
            }
            Self::Requests(host) => {
                let args: &[&str] = match host {
                    Host::GitHub => &[
                        "pr",
                        "list",
                        "--limit",
                        "50",
                        "--json",
                        "number,title,author",
                    ],
                    Host::GitLab => &["mr", "list", "--per-page", "50", "--output", "json"],
                };
                requests(host, &run(root, host.cli(), args)?)?
            }
        };
        Ok(Listing {
            root: root.to_owned(),
            branch,
            items,
        })
    }
}

fn changes(status: &str) -> Vec<Item> {
    let mut items = Vec::new();
    for record in status.split_terminator('\0') {
        let Some(path) = record.get(3..) else {
            continue;
        };
        let xy = &record[..2];
        let conflict = matches!(xy, "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU");
        for (index, mut status) in xy.chars().enumerate() {
            let staged = index == 0;
            if status == ' ' || (staged && (conflict || status == '?')) {
                continue;
            }
            if conflict {
                status = 'U';
            }
            let (detail, title) = path.rsplit_once('/').unwrap_or(("", path));
            items.push(Item {
                target: Target::File {
                    path: path.into(),
                    staged,
                    status,
                },
                title: title.into(),
                detail: detail.into(),
            });
        }
    }
    items.sort_by_key(|item| matches!(item.target, Target::File { staged: true, .. }));
    items
}

fn history(log: &str) -> Vec<Item> {
    let fields: Vec<_> = log.split_terminator('\0').collect();
    fields
        .as_chunks::<4>()
        .0
        .iter()
        .map(|row| Item {
            target: Target::Commit(row[0].into()),
            title: row[1].into(),
            detail: format!("{} · {}", row[2], row[3]),
        })
        .collect()
}

fn requests(host: Host, json: &str) -> Result<Vec<Item>, String> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let (id, author) = match host {
        Host::GitHub => ("number", "login"),
        Host::GitLab => ("iid", "username"),
    };
    rows.iter()
        .map(|row| {
            let number = row[id].as_u64().ok_or("Missing request number")?;
            let user = row["author"][author].as_str().unwrap_or("unknown");
            Ok(Item {
                target: Target::Request(host, number),
                title: row["title"].as_str().unwrap_or("Untitled").into(),
                detail: format!("#{number} · {user}"),
            })
        })
        .collect()
}

impl Target {
    pub fn load(&self, root: &Path) -> Result<String, String> {
        match self {
            Self::File {
                path, status: '?', ..
            } => {
                let source = crate::workspace::read(&root.join(path))
                    .map_err(|_| "New file · Binary or unavailable for text preview".to_owned())?;
                let mut patch = format!("@@ -0,0 +1,{} @@\n", source.lines().count());
                for line in source.lines() {
                    patch.push('+');
                    patch.push_str(line);
                    patch.push('\n');
                }
                Ok(patch)
            }
            Self::File { path, staged, .. } => {
                let mut args = vec![
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--no-renames",
                ];
                if *staged {
                    args.push("--cached");
                }
                args.extend(["--", path]);
                run(root, "git", &args)
            }
            Self::Commit(hash) => run(
                root,
                "git",
                &[
                    "show",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--format=%s%n%n%b",
                    hash,
                    "--",
                ],
            ),
            Self::Request(host, number) => review(root, *host, *number),
        }
    }
}

pub fn worktree(root: &Path) -> Result<std::path::PathBuf, String> {
    let path = run(root, "git", &["rev-parse", "--show-toplevel"])?;
    Ok(Path::new(path.trim_end_matches('\n')).to_owned())
}

/// Recognizes GitHub and GitLab remotes from HTTPS, SSH (`git@host:owner/repo`) and `ssh://` URLs.
pub fn parse_host(url: &str) -> Option<Host> {
    let trimmed = url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let rest = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let authority = if trimmed.contains("://") {
        rest.split('/').next().unwrap_or("")
    } else if let Some((before_path, _)) = rest.split_once(':') {
        before_path
    } else {
        rest.split('/').next().unwrap_or("")
    };
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_port
        .split(':')
        .next()
        .unwrap_or(host_port)
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host == "github.com" || host.ends_with(".github.com") || host.contains("github") {
        Some(Host::GitHub)
    } else if host == "gitlab.com" || host.ends_with(".gitlab.com") || host.contains("gitlab") {
        Some(Host::GitLab)
    } else {
        None
    }
}

fn remote_url(root: &Path) -> Option<String> {
    if let Ok(url) = run(root, "git", &["remote", "get-url", "origin"]) {
        let url = url.trim();
        if !url.is_empty() {
            return Some(url.to_owned());
        }
    }
    let output = run(root, "git", &["remote", "-v"]).ok()?;
    let mut fallback = None;
    for line in output.lines() {
        if !line.contains("(fetch)") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name = parts.next().unwrap_or("");
        let url = parts.next().unwrap_or("");
        if url.is_empty() {
            continue;
        }
        if name == "origin" {
            return Some(url.to_owned());
        }
        if fallback.is_none() {
            fallback = Some(url.to_owned());
        }
    }
    fallback
}

/// Detects whether `root` is inside a Git work tree and which request host its remotes use.
pub fn detect_repo(root: &Path) -> Repo {
    if worktree(root).is_err() {
        return Repo::default();
    }
    Repo {
        is_git: true,
        host: remote_url(root).as_deref().and_then(parse_host),
    }
}

pub fn review(root: &Path, host: Host, number: u64) -> Result<String, String> {
    let id = number.to_string();
    let cli = host.cli();
    let kind = host.request_kind();
    let info = run(root, cli, &[kind, "view", &id])?;
    let diff = run(root, cli, &[kind, "diff", &id])?;
    Ok(format!("{info}\n\n{diff}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_request_hosts_from_remote_urls() {
        assert_eq!(
            parse_host("https://github.com/owner/repo.git"),
            Some(Host::GitHub)
        );
        assert_eq!(
            parse_host("git@github.com:owner/repo.git"),
            Some(Host::GitHub)
        );
        assert_eq!(
            parse_host("ssh://git@github.com:22/owner/repo.git"),
            Some(Host::GitHub)
        );
        assert_eq!(
            parse_host("https://www.gitlab.com/group/project"),
            Some(Host::GitLab)
        );
        assert_eq!(
            parse_host("git@gitlab.com:group/sub/project.git"),
            Some(Host::GitLab)
        );
        assert_eq!(
            parse_host("ssh://git@gitlab.example.com/group/project.git"),
            Some(Host::GitLab)
        );
        assert_eq!(parse_host("https://git.example.com/team/repo.git"), None);
        assert_eq!(parse_host("/tmp/local-repo"), None);
        assert_eq!(parse_host(""), None);
    }

    #[test]
    fn maps_hosts_to_the_matching_request_view() {
        assert_eq!(Host::GitHub.request_name(), "PR");
        assert_eq!(Host::GitLab.request_name(), "MR");
        assert_eq!(Section::Requests(Host::GitHub).title(), "PRs");
        assert_eq!(Section::Requests(Host::GitLab).title(), "MRs");
    }

    #[test]
    fn non_git_folders_have_no_repo_metadata() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!detect_repo(dir.path()).is_git);
        assert_eq!(detect_repo(dir.path()).host, None);
    }

    #[test]
    fn changes_keep_both_versions_and_literal_filenames() {
        let rows = changes("MM src/a b.rs\0?? notes\nfile.md\0UU conflict\0");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].title, "a b.rs");
        assert_eq!(rows[1].title, "notes\nfile.md");
        assert!(matches!(
            rows[2].target,
            Target::File {
                status: 'U',
                staged: false,
                ..
            }
        ));
        assert!(matches!(rows[3].target, Target::File { staged: true, .. }));
    }

    #[test]
    fn git_diffs_are_scoped_to_the_selected_version_and_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        run(root, "git", &["init", "-q"]).unwrap();
        let file = root.join("a[1].txt");
        std::fs::write(&file, "first\n").unwrap();
        std::fs::write(root.join("a1.txt"), "unrelated\n").unwrap();
        run(root, "git", &["add", "--", "a[1].txt", "a1.txt"]).unwrap();
        std::fs::write(&file, "second\n").unwrap();
        let listing = Section::Changes.load(root).unwrap();
        let patches: Vec<_> = listing
            .items
            .iter()
            .filter(|item| item.title == "a[1].txt")
            .map(|item| item.target.load(root).unwrap())
            .collect();
        assert_eq!(patches.len(), 2);
        assert!(patches[0].contains("+second"));
        assert!(patches[1].contains("+first"));
        assert!(!patches[1].contains("unrelated"));
    }

    #[test]
    fn reads_host_specific_request_identifiers_and_authors() {
        let github = requests(
            Host::GitHub,
            r#"[{"number":12,"title":"Fix","author":{"login":"dev"}}]"#,
        )
        .unwrap();
        let gitlab = requests(
            Host::GitLab,
            r#"[{"id":999,"iid":12,"title":"Fix","author":{"username":"dev"}}]"#,
        )
        .unwrap();
        assert_eq!(github[0].detail, "#12 · dev");
        assert_eq!(github[0].detail, gitlab[0].detail);
        assert_eq!(gitlab[0].target, Target::Request(Host::GitLab, 12));
    }
}
