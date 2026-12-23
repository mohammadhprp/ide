<p align="center">
  <img src="assets/ide.png" width="96" alt="ide app icon">
</p>

# ide

A native macOS app for reading code, making quick edits, and reviewing changes.

**Apple silicon** · **Pre-release** · [Changelog](CHANGELOG.md) · [MIT license](LICENSE) · [OpenMono license](assets/fonts/OFL.txt)

![ide in dark mode showing the project sidebar and Browse by type overview](assets/preview.png)

- **Browse** a collapsible folder tree and filter files by path.
- **Edit** multiple files in tabs. Each tab keeps its own changes, and saves check for changes on disk.
- **Preview** Markdown, CSV, and images without leaving the editor.
- **Review** Git diffs, recent commits, GitHub pull requests, and GitLab merge requests.

## Get started

### Build from source

Install stable Rust and Xcode Command Line Tools on an Apple silicon Mac. Run these commands to open the project in ide.

```sh
git clone https://github.com/mohammadhprp/ide.git
cd ide
cargo run --release -- .
```

Replace `.` with a file or folder path to open another project.

### Install the macOS app

1. Download [ide.dmg](https://github.com/mohammadhprp/ide/releases/latest/download/ide.dmg) from [Releases](https://github.com/mohammadhprp/ide/releases).
2. Open the disk image and drag **ide.app** to **Applications**.
3. Eject the disk image and launch **ide** from Applications.

To verify the image, download `ide.dmg.sha256` alongside it and run `shasum -a 256 -c ide.dmg.sha256`. Test builds are ad hoc signed and macOS may block them until notarization is available. The ZIP asset is for in-app updates.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| ⌘O | Open a folder |
| ⇧⌘O | Open one or more files |
| ⌘P | Filter files by name or path, then press Return to open the first match |
| ⌃⌘S | Show or hide the sidebar |
| ⌘1 | Show the project overview |
| ⌘[ / ⌘] | Skim the previous / next file in a group |
| ⌘Return | Keep the current skimmed file in a tab |
| ⌃Tab / ⌃⇧Tab | Switch to the next / previous tab |
| ⌘W | Close the current report or tab |
| ⌘F | Find text in the current file or report |
| ⌘G or Return in Find | Select the next exact match |
| ⌘S | Save the current file |

ide follows the macOS appearance, with a Vercel-inspired dark palette and OpenMono for code. Folders start collapsed, with a count of the indexed files inside. Search reveals matching paths without changing which folders are expanded. Click a file to open a tab. A dot marks unsaved edits.

Choose **//** to browse the project by file type. Select a group to skim its files read-only, including edits in open tabs. Use the arrows to move through the group, **Keep in Tabs** to edit a file, or ⌘W to return to the overview.

Right-click a file, tab, or existing file in **Changes** to open it, reveal it in Finder, or copy its name or path. The menu also offers preview, save, and close actions when applicable.

Choose **Rename…** to change the filename in place. Press Return to confirm. Existing files are never overwritten. **Move to Trash…** asks for confirmation and uses macOS Trash. Save or discard unsaved edits before moving a file to Trash.

For Markdown and CSV, choose **Preview** to see the document or table. **Source** returns to the editor. Markdown file links open in tabs relative to the document, and HTTP(S) links open in your browser. Click an embedded project image to open it in a tab.

PNG, JPEG, GIF, WebP, BMP, ICO, and SVG files open in preview. SVG also supports source editing.

## Review changes

Open a trusted local clone and select the branch icon at the top of the sidebar. **Source Control** detects GitHub or GitLab from the remote and shows the matching request controls. All Git and request views are read-only.

| View | What it shows |
| --- | --- |
| Changes | Working tree and staged changes grouped separately. Select a file to see its diff. |
| History | Up to 80 recent commits. Select a commit to read its message and patch. |
| PRs / MRs | Up to 50 open requests with titles and authors. Select a request for its description and diff. |

For **GitHub**, install [gh](https://cli.github.com/) and run `gh auth login`. For **GitLab**, install [glab](https://gitlab.com/gitlab-org/cli) and run `glab auth login`. You only need the CLI for the host you use.

You can also enter a request number and press Return. Use the refresh button next to the branch name to reload the current list. Git reads saved files on disk; unsaved edits stay in their tabs.

## Files and updates

<details>
<summary>File limits, refresh, and recovery</summary>

- The editor supports UTF-8 text files up to 4 MiB. CSV previews show up to 500 rows and 40 columns.
- The file list respects Git ignore rules and skips symlinks, Git metadata, `target`, and `node_modules`. Use **File → Refresh Folder** to rescan.
- Save before quitting. If you close with unsaved edits, ide attempts to keep a copy in `~/Library/Application Support/ide/Recovery`.

</details>

<details>
<summary>Check for updates and install in the app</summary>

Launch the packaged **ide.app** from a writable location such as `~/Applications`. It checks GitHub Releases at startup and downloads a newer stable build in the background. Choose **Check for Updates…** to check again at any time.

When the update is ready, save your work and choose **Install & Relaunch** in the sidebar. ide replaces its app bundle and reopens the current file or folder. You do not need to unzip or move the update yourself.

Private releases require an authenticated GitHub CLI with repository access. Set `IDE_NO_UPDATE=1` to skip startup checks. Builds launched through Cargo cannot replace themselves.

</details>

## Contributing

Read the [contribution guide](CONTRIBUTING.md) for development and packaging instructions. Report vulnerabilities through the [security policy](SECURITY.md).

Built with Rust and [Rune](https://github.com/anomalyco/rune). Inspired by [Tables](https://github.com/taylorotwell/tables).
