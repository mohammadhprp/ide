#!/bin/bash
# Embedded by the editor. All paths are passed as arguments, never shell text.
set -eu
parent=$1
app=$2
stage=$3
candidate="$stage/unpacked/ide.app"
[[ $parent =~ ^[0-9]+$ && $app == /*/ide.app && $stage == "${app%/*}"/.ide-update-* ]]
[[ ${stage##*/} =~ ^\.ide-update-[a-zA-Z0-9]+$ && ! -L $stage && -d $candidate ]]
[[ "$(dirname "$stage")" == "$(dirname "$app")" ]]
for ((i=0; i<300; i++)); do
    if ! kill -0 "$parent" 2>/dev/null; then break; fi
    sleep 0.1
done
if kill -0 "$parent" 2>/dev/null; then exit 1; fi

launch() {
    if [[ -n ${1:-} ]]; then
        /usr/bin/open -n "$app" --args "$1"
    else
        /usr/bin/open -n "$app"
    fi
}

# One filesystem exchange keeps the original bundle in place on swap failure.
if ! "$stage/swap" "$app" "$candidate"; then
    launch "${4:-}"
    exit 1
fi
if ! launch "${4:-}"; then
    "$stage/swap" "$app" "$candidate"
    launch "${4:-}"
    exit 1
fi
/bin/rm -rf "$stage"
