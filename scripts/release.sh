#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "$*" >&2; exit 1; }
[[ $# == 1 ]] || fail "Usage: bash scripts/release.sh <version> | --check"
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
[[ $version =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || fail "Expected a stable version in Cargo.toml"
[[ $1 == --check || $1 == "$version" ]] || fail "Expected version $version"
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || fail "Use an Apple silicon Mac"

tag="v$version"
repo=mohammadhprp/ide
check_source() {
  local status remote origin
  status=$(git status --porcelain)
  [[ -z $status && $(git branch --show-current) == main && $(git rev-parse HEAD) == "$commit" ]] ||
    fail "Release from a clean, committed main checkout"
  origin=$(git remote get-url --push origin)
  case "${origin%.git}" in
    "git@github.com:$repo"|"https://github.com/$repo"|"ssh://git@github.com/$repo") ;;
    *) fail "Expected origin to point to github.com/$repo" ;;
  esac
  remote=$(gh api "repos/$repo/commits/main" --jq .sha)
  [[ $remote == "$commit" ]] || fail "Local main must match GitHub main"
}

if [[ $1 != --check ]]; then
  commit=$(git rev-parse HEAD)
  check_source
  if git show-ref --verify --quiet "refs/tags/$tag"; then
    [[ $(git rev-parse "$tag^{commit}") == "$commit" ]] || fail "$tag already points elsewhere"
  fi
  if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
    fail "$tag already has a release or draft. Check GitHub Releases."
  fi
fi

export CARGO_TARGET_DIR="$PWD/target"
bash scripts/test-update.sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
lipo -verify_arch arm64 target/release/ide
bash scripts/package.sh
if [[ $1 == --check ]]; then
  echo "Verified local archives in dist/. Nothing published."
  exit 0
fi

check_source
if ! git show-ref --verify --quiet "refs/tags/$tag"; then
  git tag -a "$tag" "$commit" -m "ide $tag"
fi
[[ $(git rev-parse "$tag^{commit}") == "$commit" ]] || fail "Tag changed during build"
git push origin "refs/tags/$tag"

cd dist
assets=(ide.dmg ide.dmg.sha256 ide.zip ide.zip.sha256)
shasum -a 256 -c ide.dmg.sha256 ide.zip.sha256
gh release create "$tag" "${assets[@]}" --repo "$repo" --draft --verify-tag \
  --title "ide $tag" --notes "Download **ide.dmg** for Apple silicon and drag **ide.app** to Applications. This build is ad hoc signed and has not been notarized. The ZIP is for in-app updates.

[Changelog](https://github.com/$repo/blob/$tag/CHANGELOG.md)"
digests=$(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[] | [.name, .digest] | @tsv')
for asset in "${assets[@]}"; do
  sum=$(shasum -a 256 "$asset")
  grep -Fxq "$asset"$'\t'"sha256:${sum%% *}" <<<"$digests" ||
    fail "Could not verify $asset. Inspect the draft before publishing."
done
gh release edit "$tag" --repo "$repo" --draft=false --latest
