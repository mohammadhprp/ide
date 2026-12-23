use ignore::WalkBuilder;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Recheck the file the user saw when the confirmation opened.
pub struct FileTarget {
    pub path: PathBuf,
    metadata: fs::Metadata,
}

impl FileTarget {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let metadata = path.symlink_metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other(
                "Only regular files can be renamed or trashed",
            ));
        }
        Ok(Self { path, metadata })
    }

    pub fn check(&self) -> io::Result<()> {
        let now = self.path.symlink_metadata()?;
        if now.dev() != self.metadata.dev()
            || now.ino() != self.metadata.ino()
            || now.modified()? != self.metadata.modified()?
            || now.len() != self.metadata.len()
        {
            return Err(io::Error::other(
                "File changed on disk. Check it and try again.",
            ));
        }
        Ok(())
    }

    pub fn destination(&self, name: &str) -> io::Result<PathBuf> {
        if name.trim().is_empty() || matches!(name, "." | "..") || name.contains(['/', '\0']) {
            return Err(io::Error::other("Enter a filename without a folder path"));
        }
        Ok(self.path.with_file_name(name))
    }

    pub fn rename(&self, name: &str) -> io::Result<PathBuf> {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        let dest = self.destination(name)?;
        self.check()?;
        if self.path != dest {
            renameat_with(CWD, &self.path, CWD, &dest, RenameFlags::NOREPLACE)?;
        }
        Ok(dest)
    }
}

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Text,
    Markdown,
    Csv,
    Svg,
    Image,
}

impl FileKind {
    pub fn for_path(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        match ext.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Self::Markdown,
            "csv" => Self::Csv,
            "svg" => Self::Svg,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => Self::Image,
            _ => Self::Text,
        }
    }

    pub fn is_image(self) -> bool {
        matches!(self, Self::Image | Self::Svg)
    }

    pub fn can_toggle_preview(self) -> bool {
        matches!(self, Self::Markdown | Self::Csv | Self::Svg)
    }
}

pub fn linked_file(document: &Path, target: &str) -> Option<PathBuf> {
    let path = target.split(['#', '?']).next()?;
    let path = path
        .strip_prefix("file://")
        .filter(|p| p.starts_with('/'))
        .unwrap_or(path);
    if path.is_empty() || path.starts_with("//") || path.split('/').next()?.contains(':') {
        return None;
    }
    let decoded = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    Some(document.parent()?.join(decoded.as_ref()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: u16,
    pub dir: bool,
    pub file_count: usize,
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

pub fn read(path: &Path) -> io::Result<String> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Only regular files are supported"));
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES || text.contains('\0') {
        return Err(io::Error::other("Choose a UTF-8 text file up to 4 MiB"));
    }
    Ok(text)
}

pub fn save(path: &Path, original: &str, content: &str) -> io::Result<()> {
    if content.len() as u64 > MAX_BYTES || content.contains('\0') {
        return Err(io::Error::other("Cannot save binary or oversized text"));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(content.as_bytes())?;
    tmp.as_file()
        .set_permissions(path.metadata()?.permissions())?;
    tmp.as_file().sync_all()?;
    if read(path)? != original {
        return Err(io::Error::other(
            "File changed on disk. Copy your edits before reloading.",
        ));
    }
    tmp.persist(path)?;
    Ok(())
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

pub fn table(source: &str) -> Result<Vec<Vec<String>>, csv::Error> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(source.as_bytes())
        .records()
        .take(501)
        .map(|r| r.map(|row| row.iter().take(41).map(String::from).collect()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_stays_in_place_and_never_replaces_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("first.txt");
        let other = dir.path().join("other.txt");
        fs::write(&source, "first").unwrap();
        fs::write(&other, "other").unwrap();
        let target = FileTarget::new(source.clone()).unwrap();
        for invalid in [
            "",
            " ",
            ".",
            "..",
            "../escape",
            "/absolute",
            "sub/file",
            "other.txt",
        ] {
            assert!(target.rename(invalid).is_err());
        }
        assert_eq!(fs::read_to_string(other).unwrap(), "other");
        let renamed = target.rename("renamed file.txt").unwrap();
        assert_eq!(fs::read_to_string(renamed).unwrap(), "first");
        assert!(!source.exists());
    }

    #[test]
    fn file_actions_reject_folders_and_changed_targets() {
        let dir = tempfile::tempdir().unwrap();
        assert!(FileTarget::new(dir.path().to_owned()).is_err());
        let path = dir.path().join("original");
        fs::write(&path, "first").unwrap();
        let target = FileTarget::new(path.clone()).unwrap();
        fs::write(&path, "changed externally").unwrap();
        assert!(target.check().is_err());
        assert!(target.rename("new").is_err());
        assert!(path.exists());
    }

    #[test]
    fn markdown_links_resolve_relative_to_the_document() {
        let doc = Path::new("/project/docs/readme.md");
        assert_eq!(
            linked_file(doc, "my%20file.rs#L2").unwrap(),
            Path::new("/project/docs/my file.rs")
        );
        assert_eq!(
            linked_file(doc, "file:///project/logo.PNG").unwrap(),
            Path::new("/project/logo.PNG")
        );
        assert!(FileKind::for_path(Path::new("logo.PNG")).is_image());
        for target in [
            "javascript:alert(1)",
            "https://example.com",
            "//host/path",
            "file://host/path",
        ] {
            assert!(linked_file(doc, target).is_none());
        }
    }

    #[test]
    fn protects_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test");
        fs::write(&file, "old").unwrap();
        save(&file, "old", "new").unwrap();
        assert!(save(&file, "old", "lost").is_err());
        assert_eq!(read(&file).unwrap(), "new");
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

    #[test]
    fn csv_preserves_quoted_fields() {
        let rows = table("a,b\r\n\"x,y\",\"two\nlines\"\r\n").unwrap();
        assert_eq!(rows[1], ["x,y", "two\nlines"]);
    }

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
