use std::path::{Path, PathBuf};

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
    fn csv_preserves_quoted_fields() {
        let rows = table("a,b\r\n\"x,y\",\"two\nlines\"\r\n").unwrap();
        assert_eq!(rows[1], ["x,y", "two\nlines"]);
    }
}
