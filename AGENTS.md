# Working on ide

These instructions apply to the entire repository.

## Commits

Use `feat(topic): message` for every commit, including fixes, tests, documentation, and maintenance. Keep the literal `feat` prefix. Choose a short lowercase topic, use a single space after the colon, and write an imperative summary without a trailing period.

Good examples

- `feat(editor): preserve the selection when switching views`
- `feat(csv): handle quoted line breaks`
- `feat(docs): explain how to verify a download`

Keep each commit focused. Check the staged diff and the commit subject before pushing. Use the same format for squash commits.

## Project scope

Keep ide a lightweight native macOS code viewer and quick editor. Use lowercase `ide` for the app name. Preserve the black slashes on a white notepad with a yellow header and the compact Rune interface.

| Area | File |
| --- | --- |
| Session, shortcuts, and background tasks | `src/app/` |
| Rune interface and themes | `src/app/ui/` |
| File indexing, guarded saves, and CSV parsing | `src/workspace/` |
| Git, gh, and glab commands | `src/tools/` |
| Release checks and verified downloads | `src/update.rs` |
| macOS bundle and local releases | `scripts/package.sh`, `scripts/release.sh` |

## Implementation

- Keep disk scans and network calls off the UI thread.
- Preserve unsaved edits and check for external changes before replacing a file.
- Keep review commands read-only. Pass arguments directly to the CLI and leave authentication to the installed tools.
- Verify the release digest, checksum, and app bundle before offering Install & Relaunch. Never restart with unsaved edits. Preserve rollback on launch failure.
- Update the README when changing shortcuts, supported formats, limits, or installation steps.

## Releases

Publish only from a stable version tag matching Cargo.toml, such as `v0.1.1`. Never create a release branch. Run `bash scripts/release.sh <version>` on an Apple silicon Mac to build and attach `ide.dmg` for installation, `ide.zip` for updates, and both SHA-256 checksums to the GitHub release.

## Verification

Run the following on an Apple silicon Mac with stable Rust and Xcode Command Line Tools.

```sh
cargo test
cargo clippy --all-targets
cargo build --release
```

Add regression tests for changed behavior. For UI work, run `cargo run -- .`, check both themes at minimum window size, and test keyboard navigation. For packaging changes, run `bash scripts/package.sh` after the release build and verify the archive.

Report any checks you could not run. See [CONTRIBUTING.md](CONTRIBUTING.md) for release steps and [SECURITY.md](SECURITY.md) for private reporting.
