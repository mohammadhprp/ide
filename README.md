<p align="center"><img src="assets/ide.png" width="104" alt="ide"></p>

# ide

A small native macOS app for reading code, making a quick edit, and reviewing changes. Built with Rust and [Rune](https://github.com/anomalyco/rune), inspired by [Tables](https://github.com/taylorotwell/tables).

**Pre-release · Apple silicon · MIT**

## Get started

Build from source with stable Rust and Xcode Command Line Tools.

```sh
git clone https://github.com/mohammadhprp/ide.git
cd ide
cargo run --release -- .
```

Pass a file or directory as the first argument, or open a folder from the window. Run `cargo build --release && bash scripts/package.sh` to make a local app archive.

Tagged builds appear under [Releases](https://github.com/mohammadhprp/ide/releases) as **ide.zip** and **ide.zip.sha256**. Run `shasum -a 256 -c ide.zip.sha256` in the download folder with both files present. Builds use ad hoc signing. macOS may block downloaded builds until Developer ID signing and notarization are available.

## Working in ide

| Action | How |
| --- | --- |
| Open a project | ⌘O |
| Filter files by name or path | ⌘P |
| Search the current source or report | ⌘F, then Return or ⌘G for the next exact match |
| Write changes | ⌘S |
| Read Markdown or CSV | Select Preview. Select Source to edit again. |
| Inspect a repository | Git for status, Diff for unstaged changes, Staged for the index, History for recent commits |
| Review requests | PR or MR lists open requests. Enter a number and choose View PR or View MR for details and a diff. |

Git operations are read-only. Install and authenticate [gh](https://cli.github.com/) or [glab](https://gitlab.com/gitlab-org/cli) for the corresponding host. Open a trusted local clone with a configured remote. ide uses the CLI's existing credentials.

The file list respects Git ignore rules and skips symlinks, Git metadata, target and node_modules. Open the folder again to refresh it. The editor supports UTF-8 files up to 4 MiB. CSV preview shows the first 500 rows and 40 columns. Closing with unsaved edits attempts to preserve a copy under `~/Library/Application Support/ide/Recovery`. Save explicitly before quitting.

## Updates

At launch ide checks the public GitHub Releases API for a newer stable version. It downloads the archive into Downloads as `ide-VERSION.zip` after checking its SHA-256 digest. Installation is manual. Set `IDE_NO_UPDATE=1` when launching from a shell to disable this check.

## Contributing

See [Contributing](CONTRIBUTING.md) for the development workflow and [Security](SECURITY.md) for reporting vulnerabilities. Released under the [MIT license](LICENSE).
