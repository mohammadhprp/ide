use super::FileKind;
use ignore::WalkBuilder;
use notify::{RecursiveMode, Watcher};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct FileGroup {
    pub label: String,
    pub indices: Vec<usize>,
}

/// Indices refer to the sorted paths returned by the same scan.
pub fn groups(files: &[PathBuf]) -> Vec<FileGroup> {
    let mut groups = BTreeMap::<String, Vec<usize>>::new();
    for (index, path) in files.iter().enumerate() {
        let label = match FileKind::for_path(path) {
            FileKind::Image | FileKind::Svg => "Images".into(),
            FileKind::Markdown => "Markdown".into(),
            FileKind::Csv => "CSV".into(),
            FileKind::Text => match path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "" => "No extension".into(),
                "rs" => "Rust".into(),
                "js" | "jsx" => "JavaScript".into(),
                "ts" | "tsx" => "TypeScript".into(),
                "py" => "Python".into(),
                "sh" | "zsh" => "Shell".into(),
                "yaml" | "yml" => "YAML".into(),
                "ttf" | "otf" | "woff" | "woff2" | "zip" | "dmg" | "pdf" => continue,
                ext => ext.to_uppercase(),
            },
        };
        groups.entry(label).or_default().push(index);
    }
    let mut groups: Vec<_> = groups
        .into_iter()
        .map(|(label, indices)| FileGroup { label, indices })
        .collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.indices.len()));
    groups
}

pub fn watch(
    root: &Path,
    wake: rune::Waker,
    changes: std::sync::mpsc::SyncSender<()>,
) -> notify::Result<notify::RecommendedWatcher> {
    let base = root.to_owned();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        let paths = match result {
            Ok(event) if event.kind.is_access() => return,
            Ok(event) if !event.need_rescan() && !event.paths.is_empty() => event.paths,
            _ => vec![base.clone()],
        };
        for path in paths {
            let relative = path.strip_prefix(&base).unwrap_or(&path);
            if relative
                .iter()
                .any(|part| part == "node_modules" || part == "target" || part == ".DS_Store")
                || relative.starts_with(".git/objects")
                || relative.starts_with(".git/logs")
            {
                continue;
            }
            if changes.try_send(()).is_ok() {
                wake();
            }
            break;
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

pub fn index(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some(".git" | "node_modules" | "target")
            )
        })
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .map(|e| e.into_path())
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::read;
    use std::fs;
    #[test]
    fn watcher_reports_nested_file_creation() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let nested = root.join("docs");
        fs::create_dir(&nested).unwrap();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let _watcher = watch(&root, std::sync::Arc::new(|| {}), send).unwrap();
        let file = nested.join("note.md");
        fs::write(&file, "hello").unwrap();
        receive
            .recv_timeout(std::time::Duration::from_secs(8))
            .unwrap();
        assert_eq!(index(&root), vec![file]);
    }

    #[test]
    fn skips_binary_and_git_metadata() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git/config"), "private").unwrap();
        let binary = dir.path().join("bin");
        fs::write(&binary, b"x\0y").unwrap();
        assert!(read(&binary).is_err());
        assert_eq!(index(dir.path()), vec![binary]);
    }
}
