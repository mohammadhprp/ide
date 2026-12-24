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

Run `cargo build --release && bash scripts/package.sh` to create `dist/ide.dmg` and `dist/ide.zip` locally.

Run the local checks above, push the release commit to `main`, then push a stable tag matching the version in Cargo.toml, such as `v0.2.0`. Only version tags trigger the release workflow. The macOS job tests and packages the app. A separate job with release permissions publishes the disk image, the updater archive, and their checksums. Verify the download on a clean Mac before announcing it.

## Testing updates

Run `bash scripts/test-update.sh` to exercise the installer with disposable folders. On macOS, test a packaged build against a newer tagged release. Verify that unsaved edits block installation, saving enables a restart, and the same file reopens. Run from a writable folder and use a test account or a disposable Mac.

Keep the release assets named `ide.zip` and `ide.zip.sha256`. The app also requires GitHub's SHA-256 digest for the archive. The helper in `scripts/swap.c` exchanges the two bundles atomically on macOS.
