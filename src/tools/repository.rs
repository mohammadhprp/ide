use super::command::run;
use std::path::Path;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Repo {
    pub is_git: bool,
    pub host: Option<Host>,
}

pub fn switch_branch(root: &Path, branch: &str) -> Result<(), String> {
    run(
        root,
        "git",
        &[
            "switch",
            "--no-guess",
            "--no-overwrite-ignore",
            "--no-recurse-submodules",
            "--",
            branch,
        ],
    )?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Section;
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
    fn switch_local_branch_keeps_conflicting_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        run(root, "git", &["init", "-q", "-b", "main"]).unwrap();
        let path = root.join("note");
        let commit = || {
            run(root, "git", &["add", "note"]).unwrap();
            run(
                root,
                "git",
                &[
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.com",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                    "commit",
                    "-qm",
                    "test",
                ],
            )
            .unwrap();
        };
        std::fs::write(&path, "first").unwrap();
        commit();
        run(root, "git", &["branch", "topic/test"]).unwrap();
        std::fs::write(&path, "second").unwrap();
        commit();
        switch_branch(root, "topic/test").unwrap();
        let listing = Section::Changes.load(root).unwrap();
        assert_eq!(listing.branch, "topic/test");
        assert_eq!(listing.branches, ["main", "topic/test"]);
        std::fs::write(&path, "local").unwrap();
        assert!(switch_branch(root, "main").is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "local");
    }
}
