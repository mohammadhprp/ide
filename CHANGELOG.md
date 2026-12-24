# Changelog

## [0.3.0] — 2026-12-24

### Projects and Git

- Reopen the last folder, tabs, selections, and previews at launch. Use the project name or **File → Open Recent…** to revisit folders and files.
- The file tree and local Git changes refresh automatically. Expand or collapse folders separately in **Working tree** and **Staged**.
- Click the branch name in Source Control to switch local branches. Save unsaved edits first.
- Use the arrow keys in Quick Open to select a result and press Return to open it.

### Editing and recovery

- Clean tabs reload when their files change on disk. If a tab has unsaved edits, compare the two versions side by side or save a separate copy with **⇧⌘S**.
- Closing a modified tab offers Save, Don’t Save, and Cancel. On quit, ide keeps recovery copies with their original paths and offers to reveal them in Finder on relaunch.

### Releases

- Builds now run on an Apple silicon Mac. The local release script checks both archives and verifies GitHub’s SHA-256 digests before publishing.

## [0.2.0] — 2026-12-24

### Editing and browsing

- Open multiple files in tabs. Each tab keeps its edits and shows when it has unsaved changes.
- Navigate a collapsible folder tree, filter paths with Quick Open, or hide the sidebar for more space.
- Use **Browse by type** to skim a group of files read-only. Choose **Keep in Tabs** to start editing.
- Right-click files and tabs to copy paths, reveal files in Finder, rename them, or move them to Trash. Rename preserves unsaved text and refuses to overwrite an existing file.
- Read code in OpenMono with light and dark themes. The footer shows cursor position, selection size, encoding, line endings, and language.

### Previews and review

- Preview images and see their dimensions. Markdown previews display local images, open linked files in tabs, and send web links to the browser.
- Review working tree and staged changes separately. Select a file or commit to see a highlighted diff and line counts.
- Browse recent commits and open requests from the Source Control sidebar. ide detects GitHub or GitLab remotes and uses `gh` or `glab` for read-only review.

## [0.1.2] — 2026-12-23

- Added a drag-to-install macOS disk image and a SHA-256 checksum. The in-app updater continues to use the ZIP archive.
- Added release checks that mount the disk image, verify the signed app, and check the Applications shortcut.

## [0.1.1] — 2026-12-23

- Introduced the native Apple silicon app with folder browsing, syntax highlighting, search, and saves that check for changes on disk.
- Added Markdown and CSV previews, Git history and diffs, and GitHub and GitLab request review.
- Added verified in-app updates with relaunch and rollback support.

[0.3.0]: https://github.com/mohammadhprp/ide/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/mohammadhprp/ide/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/mohammadhprp/ide/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/mohammadhprp/ide/tree/v0.1.1
