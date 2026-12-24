# ide

A lightweight macOS editor for reading code, making quick edits, and reviewing Git changes.

[Download for Apple silicon](https://github.com/mohammadhprp/ide/releases/latest/download/ide.dmg) · [Changelog](CHANGELOG.md)

![ide showing the file tree and Browse by type overview](assets/preview.png)

Open the disk image and drag **ide.app** to **Applications**. Pre-release builds are ad hoc signed and macOS may block them until they’re notarized.

## Getting around

- Press **⌘P** to find a file or **⌘1** to skim the project by file type.
- Open files in tabs, preview Markdown, CSV, and images, or right-click to rename a file or move it to Trash.
- Select the branch icon to review changes grouped by folder. Click the branch name to switch local branches after saving edits. For remote reviews, sign in with [gh](https://cli.github.com/) or [glab](https://gitlab.com/gitlab-org/cli).


## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| ⌘O / ⇧⌘O | Open a folder / files |
| ⌘P | Find a file by name or path; use ↑ / ↓ to select and Return to open |
| ⌃⌘S | Toggle the sidebar |
| ⌘1 | Browse by type |
| ⌘[ / ⌘] | Skim the previous / next file |
| ⌘Return | Keep the current file in a tab |
| ⌃Tab / ⌃⇧Tab | Switch to the next / previous tab |
| ⌘F / ⌘G | Find text / next match |
| ⌘S / ⇧⌘S | Save / Save As a new file |
| ⌘W | Close the tab or report |


<details>
<summary>File support and recovery</summary>

- Edit UTF-8 files up to 4 MiB. CSV previews show up to 500 rows and 40 columns.
- Preview PNG, JPEG, GIF, WebP, BMP, ICO, and SVG images. SVG also supports source editing.
- ide respects Git ignore rules and skips symlinks, Git metadata, `target`, and `node_modules`.
- Reopening a file or choosing **File → Refresh Folder** reloads clean tabs and keeps local edits. When a file changes on disk, **Compare** shows both versions side by side. **Reload** discards edits after confirmation. **Save As** moves the tab to a new file and leaves the original untouched.
- Closing a modified tab offers Save, Don’t Save, and Cancel. Quitting with unsaved edits stores text copies and `Original paths.json` in a timestamped folder under `~/Library/Application Support/ide/Recovery`. If recovery fails, ide stays open. Use **Show in Finder** after relaunch to retrieve copies. Dismissing the notice keeps the copies on disk.
- Git review is read-only and shows up to 80 commits and 50 open requests.

</details>

<details>
<summary>Verify a download or update ide</summary>

Download `ide.dmg.sha256` from [Releases](https://github.com/mohammadhprp/ide/releases/latest) alongside the disk image and run `shasum -a 256 -c ide.dmg.sha256`.

The packaged app checks for updates at startup. Save your work and choose **Install & Relaunch** when an update is ready. The app must be in a writable folder. Set `IDE_NO_UPDATE=1` to skip startup checks.

</details>

<details>
<summary>Build from source</summary>

Install Rust with rustup and Xcode Command Line Tools on an Apple silicon Mac.

```sh
git clone https://github.com/mohammadhprp/ide.git
cd ide
cargo run --release -- .
```

</details>

---

Built with Rust and [Rune](https://github.com/anomalyco/rune). Inspired by [Tables](https://github.com/taylorotwell/tables).

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [MIT license](LICENSE) · [OpenMono license](assets/fonts/OFL.txt)
