use crate::workspace;
use crate::workspace::FileKind;
use rune::TextEdit;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

pub(super) struct Tab {
    pub(super) path: PathBuf,
    pub(super) kind: FileKind,
    pub(super) code: TextEdit,
    pub(super) original: Arc<String>,
    pub(super) conflict: bool,
    pub(super) comparison: Option<TextEdit>,
    pub(super) preview: bool,
    pub(super) image: Option<rune::Image>,
    pub(super) inline_images: Rc<RefCell<HashMap<PathBuf, rune::Image>>>,
}

impl Tab {
    pub(super) fn read(path: &Path) -> std::io::Result<String> {
        if FileKind::for_path(path) == FileKind::Image {
            if !path.is_file() {
                return Err(std::io::Error::other("Image not found"));
            }
            Ok(String::new())
        } else {
            workspace::read(path)
        }
    }

    pub(super) fn open(path: &Path, cache: Option<&rune::ImageCache>) -> std::io::Result<Self> {
        let source = Self::read(path)?;
        let mut tab = Self::new(path.to_owned(), source);
        if let Some(cache) = cache {
            tab.load_image(cache);
        }
        Ok(tab)
    }

    pub(super) fn load_image(&mut self, cache: &rune::ImageCache) {
        self.image = match self.kind {
            FileKind::Svg => Some(cache.svg(self.code.text.as_bytes(), 1024., 2.)),
            FileKind::Image => Some(cache.file(&self.path, 1024., 2.)),
            _ => None,
        };
    }

    pub(super) fn new(path: PathBuf, source: String) -> Self {
        let kind = FileKind::for_path(&path);
        let mut code = TextEdit::new(source.clone());
        code.set_selection(0, 0);
        Self {
            path,
            kind,
            code,
            original: Arc::new(source),
            conflict: false,
            comparison: None,
            preview: kind.is_image(),
            image: None,
            inline_images: Rc::default(),
        }
    }

    pub(super) fn dirty(&self) -> bool {
        self.code.text != *self.original
    }

    pub(super) fn check_disk(
        &mut self,
        disk: std::io::Result<String>,
        cache: Option<&rune::ImageCache>,
    ) -> Result<(), String> {
        self.conflict = false;
        let text = disk.map_err(|e| {
            self.conflict = true;
            format!("{}: {e}", self.path.display())
        })?;
        if self.kind == FileKind::Image {
            if let Some(cache) = cache {
                if let Some(image) = &self.image {
                    cache.evict(image.id());
                }
                self.load_image(cache);
            }
        } else if text != *self.original {
            if self.dirty() && self.code.text != text {
                self.conflict = true;
                if self
                    .comparison
                    .as_ref()
                    .is_some_and(|disk| disk.text != text)
                {
                    self.comparison = Some(TextEdit::new(text));
                }
                return Err(format!("{} changed on disk. Edits kept.", self.name()));
            }
            if self.code.text != text {
                let (a, b) = self.code.range();
                self.code = TextEdit::new(text.clone());
                self.code
                    .set_selection(text.floor_char_boundary(a), text.floor_char_boundary(b));
            }
            self.original = Arc::new(text);
            self.inline_images.borrow_mut().clear();
            if let Some(cache) = cache {
                self.load_image(cache);
            }
        }
        self.comparison = None;
        Ok(())
    }

    pub(super) fn name(&self) -> String {
        self.path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Untitled")
            .to_owned()
    }
}
