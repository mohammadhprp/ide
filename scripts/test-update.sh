#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
base="$work/Apps With Spaces"
mkdir -p "$base"
# Substitute just the platform-specific launch command for this test.
sed 's|/usr/bin/open |"$TEST_OPEN" |g' scripts/install-update.sh > "$work/install"
export TEST_OPEN="$work/open"
cat > "$TEST_OPEN" <<'SH'
#!/bin/bash
set -eu
[[ $1 == -n && $3 == --args && $4 == "/project/a b.rs" ]]
cat "$2/version" >> "$LOG"
[[ $MODE != rollback || $(cat "$2/version") == old ]]
SH
chmod +x "$TEST_OPEN"
for mode in success rollback failedswap; do
    export MODE="$mode" LOG="$work/$mode.log"
    dir="$base/$mode"
    stage="$dir/.ide-update-abc123"
    mkdir -p "$dir/ide.app" "$stage/unpacked/ide.app"
    echo old > "$dir/ide.app/version"
    echo new > "$stage/unpacked/ide.app/version"
    cat > "$stage/swap" <<'SH'
#!/bin/bash
set -eu
[[ $MODE != failedswap ]]
mv "$1" "$1.tmp"
mv "$2" "$1"
mv "$1.tmp" "$2"
SH
    chmod +x "$stage/swap"
    status=0
    bash "$work/install" 99999999 "$dir/ide.app" "$stage" "/project/a b.rs" || status=$?
    if [[ $mode == success ]]; then
        [[ $status == 0 && ! -e $stage && $(cat "$LOG") == new ]]
    else
        [[ $status != 0 && $(tail -1 "$LOG") == old && $(cat "$dir/ide.app/version") == old ]]
        if [[ $mode == rollback ]]; then [[ $(head -1 "$LOG") == new ]]; fi
    fi
    echo "$mode passed"
done
