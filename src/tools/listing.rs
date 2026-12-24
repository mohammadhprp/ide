use super::command::run;
use super::repository::Host;
use std::path::Path;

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
    pub branches: Vec<String>,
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
        let branches = run(
            root,
            "git",
            &[
                "for-each-ref",
                "--sort=refname",
                "--format=%(refname:strip=2)",
                "refs/heads/",
            ],
        )?
        .lines()
        .map(str::to_owned)
        .collect();
        Ok(Listing {
            root: root.to_owned(),
            branches,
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
    let staged = |item: &Item| matches!(item.target, Target::File { staged: true, .. });
    items.sort_by(|a, b| {
        staged(a)
            .cmp(&staged(b))
            .then_with(|| a.detail.cmp(&b.detail))
    });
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

fn review(root: &Path, host: Host, number: u64) -> Result<String, String> {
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
    fn changes_keep_both_versions_and_literal_filenames() {
        let rows = changes("MM src/a b.rs\0?? notes\nfile.md\0UU conflict\0");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2].title, "a b.rs");
        assert_eq!(rows[0].title, "notes\nfile.md");
        assert!(matches!(
            rows[1].target,
            Target::File {
                status: 'U',
                staged: false,
                ..
            }
        ));
        assert!(matches!(rows[3].target, Target::File { staged: true, .. }));
    }

    #[test]
    fn groups_changes_by_directory_within_each_version() {
        let rows = changes("MM src/a\0 M src/nested/b\0MM src/z\0?? README\0");
        assert_eq!(
            rows.iter().map(|r| r.detail.as_str()).collect::<Vec<_>>(),
            ["", "src", "src", "src/nested", "src", "src"]
        );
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
