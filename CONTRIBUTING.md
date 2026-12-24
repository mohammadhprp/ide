# Contributing to ide

Keep changes focused on reading, small edits and review. For a larger feature, open an issue first with a concrete workflow and a short example.

## Commit messages

Use `feat(topic): message` for every commit. For example, `feat(search): wrap to the first match`. See [AGENTS.md](AGENTS.md) for the full convention.

## Local development

Use stable Rust on an Apple silicon Mac. Run `cargo run -- .` to browse the checkout. Before submitting, run `cargo test`, `cargo clippy --all-targets` and `cargo build --release`. Include regression tests for changed behavior. For UI changes include light and dark screenshots and verify keyboard navigation at minimum window size.

- `src/main.rs` starts the app. `src/app/` owns editor state, commands, sessions and background work.
- `src/app/ui/` builds the Rune element tree and defines the theme.
- `src/workspace/` handles file indexing, reads, guarded saves and CSV parsing.
- `src/tools/` invokes tools with argument arrays. Keep credentials in the CLI.
- `src/update.rs` checks versions and verifies downloaded archives.

Test against a disposable repository. Check quoted CSV fields, Markdown fences, an external write before Save, a missing CLI, and an empty Git diff. Remove personal data from logs and screenshots.

## Releases

Build releases on an Apple silicon Mac with Xcode Command Line Tools. To test and package the current checkout without creating a tag or publishing anything:

```sh
bash scripts/release.sh --check
```

To publish, sign in with `gh auth login`, update `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md`, then commit and push to `main`. From a clean checkout with `origin` pointing to `mohammadhprp/ide`, run the command with the new version, for example:

```sh
bash scripts/release.sh 0.3.0
```

The script tests and packages ide locally, pushes the matching version tag, and uploads both archives and their checksums to a GitHub draft. It verifies all four GitHub digests before publishing. If an upload or verification fails, inspect the draft in GitHub Releases. Verify the download on a clean Mac before announcing it.

## Testing updates

Run `bash scripts/test-update.sh` to exercise the installer with disposable folders. On macOS, test a packaged build against a newer tagged release. Verify that unsaved edits block installation, saving enables a restart, and the same file reopens. Run from a writable folder and use a test account or a disposable Mac.

Keep the release assets named `ide.zip` and `ide.zip.sha256`. The app also requires GitHub's SHA-256 digest for the archive. The helper in `scripts/swap.c` exchanges the two bundles atomically on macOS.
