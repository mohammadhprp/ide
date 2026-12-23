<p align="center">
  <img src="assets/ide.png" width="96" alt="ide app icon">
</p>

# ide

A native macOS app for reading code, making quick edits, and reviewing changes.

**Apple silicon** · **Pre-release** · [MIT license](LICENSE)

- **Browse** a folder, filter files by path, and read syntax-highlighted code.
- **Edit** a file and save it with a check for changes made on disk.
- **Preview** Markdown and CSV without leaving the editor.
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

### Download a tagged build

When a build is available, download **ide.zip** and **ide.zip.sha256** from [Releases](https://github.com/mohammadhprp/ide/releases). In the download folder, verify the archive.

```sh
shasum -a 256 -c ide.zip.sha256
```

If the result is `ide.zip: OK`, unzip the archive and move **ide.app** to Applications. Builds are ad hoc signed. macOS may block them until Developer ID signing and notarization are available.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| ⌘O | Open a folder |
| ⌘P | Filter files by name or path |
| ⌘F | Find text in the current file or report |
| ⌘G or Return in Find | Select the next exact match |
| ⌘S | Save the current file |

For Markdown and CSV, choose **Preview** to see the rendered document or table. Choose **Source** to edit it again.

## Review changes

Open a trusted local clone. All Git and request views are read-only.

| View | What it shows |
| --- | --- |
| Git | Current branch and working tree status |
| Diff | Unstaged changes |
| Staged | Changes in the index |
| History | Recent commits |
| PR / MR | Open pull or merge requests |

For **GitHub**, install [gh](https://cli.github.com/) and run `gh auth login`. For **GitLab**, install [glab](https://gitlab.com/gitlab-org/cli) and run `glab auth login`. You only need the CLI for the host you use.

Choose **PR** or **MR**, enter the request number in **ID**, then select **View PR** or **View MR** to read the description and diff.

## Files and updates

<details>
<summary>File limits, refresh, and recovery</summary>

- The editor supports UTF-8 text files up to 4 MiB. CSV previews show up to 500 rows and 40 columns.
- The file list respects Git ignore rules and skips symlinks, Git metadata, `target`, and `node_modules`. Reopen the folder to refresh it.
- Save before quitting. If you close with unsaved edits, ide attempts to keep a copy in `~/Library/Application Support/ide/Recovery`.

</details>

<details>
<summary>Automatic downloads and manual installation</summary>

At launch, ide checks GitHub Releases for a newer stable version. It verifies the archive against the published SHA-256 checksum and saves it as `~/Downloads/ide-VERSION.zip`. You choose when to install it.

Set `IDE_NO_UPDATE=1` when launching from a shell to skip the check.

</details>

## Contributing

Read the [contribution guide](CONTRIBUTING.md) for development and packaging instructions. Report vulnerabilities through the [security policy](SECURITY.md).

Built with Rust and [Rune](https://github.com/anomalyco/rune). Inspired by [Tables](https://github.com/taylorotwell/tables).
