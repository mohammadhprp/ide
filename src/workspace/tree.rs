use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: u16,
    pub dir: bool,
    pub file_count: usize,
}

/// Flattens indexed files into a collapsible folder tree. A non-empty query keeps only matching
/// files and their parent folders, expanding folders so matches stay visible.
pub fn tree(
    files: &[PathBuf],
    root: &Path,
    query: &str,
    expanded: &HashSet<PathBuf>,
) -> Vec<TreeEntry> {
    let needle = query.trim().to_lowercase();
    let filtering = !needle.is_empty();
    let mut dirs = BTreeMap::new();
    let mut children_dirs: BTreeMap<PathBuf, Vec<(PathBuf, usize)>> = BTreeMap::new();
    let mut children_files: BTreeMap<PathBuf, Vec<(String, PathBuf)>> = BTreeMap::new();
    for file in files {
        let Ok(relative) = file.strip_prefix(root) else {
            continue;
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        if filtering && !relative.to_string_lossy().to_lowercase().contains(&needle) {
            continue;
        }
        let Some(name) = relative.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(parent) = file.parent() else {
            continue;
        };
        children_files
            .entry(parent.to_path_buf())
            .or_default()
            .push((name.to_owned(), file.clone()));
        let mut dir = parent;
        while dir != root && dir.starts_with(root) {
            *dirs.entry(dir).or_default() += 1;
            let Some(upper) = dir.parent() else {
                break;
            };
            dir = upper;
        }
    }
    for (dir, count) in dirs {
        if let Some(parent) = dir.parent() {
            children_dirs
                .entry(parent.to_path_buf())
                .or_default()
                .push((dir.to_path_buf(), count));
        }
    }
    let by_name = |path: &Path| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    };
    for list in children_dirs.values_mut() {
        list.sort_by_cached_key(|(path, _)| by_name(path));
    }
    for list in children_files.values_mut() {
        list.sort_by(|a, b| {
            a.0.to_lowercase()
                .cmp(&b.0.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });
    }
    fn walk(
        dir: &Path,
        depth: u16,
        filtering: bool,
        expanded: &HashSet<PathBuf>,
        children_dirs: &BTreeMap<PathBuf, Vec<(PathBuf, usize)>>,
        children_files: &BTreeMap<PathBuf, Vec<(String, PathBuf)>>,
        out: &mut Vec<TreeEntry>,
    ) {
        if let Some(dirs) = children_dirs.get(dir) {
            for (child, count) in dirs {
                out.push(TreeEntry {
                    path: child.clone(),
                    name: child
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    depth,
                    dir: true,
                    file_count: *count,
                });
                if filtering || expanded.contains(child) {
                    walk(
                        child,
                        depth.saturating_add(1),
                        filtering,
                        expanded,
                        children_dirs,
                        children_files,
                        out,
                    );
                }
            }
        }
        if let Some(files) = children_files.get(dir) {
            for (name, path) in files {
                out.push(TreeEntry {
                    path: path.clone(),
                    name: name.clone(),
                    depth,
                    dir: false,
                    file_count: 1,
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(
        root,
        0,
        filtering,
        expanded,
        &children_dirs,
        &children_files,
        &mut out,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample_tree() -> (PathBuf, Vec<PathBuf>) {
        let root = PathBuf::from("/root");
        let files = vec![
            root.join("a.txt"),
            root.join("docs/readme.md"),
            root.join("src/main.rs"),
            root.join("src/lib/mod.rs"),
        ];
        (root, files)
    }

    #[test]
    fn tree_nests_folders_and_honors_collapse() {
        let (root, files) = sample_tree();
        let entries = tree(&files, &root, "", &HashSet::new());
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[1].file_count, 2);
        assert!(entries.iter().all(|entry| entry.depth == 0));
        let expanded = HashSet::from([root.join("src"), root.join("docs"), root.join("src/lib")]);
        let entries = tree(&files, &root, "", &expanded);
        let names: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.depth, entry.dir))
            .collect();
        assert_eq!(
            names,
            vec![
                ("docs", 0, true),
                ("readme.md", 1, false),
                ("src", 0, true),
                ("lib", 1, true),
                ("mod.rs", 2, false),
                ("main.rs", 1, false),
                ("a.txt", 0, false),
            ]
        );

        let expanded = HashSet::from([root.join("docs")]);
        let entries = tree(&files, &root, "", &expanded);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["docs", "readme.md", "src", "a.txt"]);
    }

    #[test]
    fn tree_search_shows_matches_and_their_parents() {
        let (root, files) = sample_tree();
        let entries = tree(&files, &root, "main", &HashSet::new());
        let names: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.dir))
            .collect();
        assert_eq!(names, [("src", true), ("main.rs", false)]);

        let entries = tree(&files, &root, "docs", &HashSet::new());
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["docs", "readme.md"]);
    }
}
