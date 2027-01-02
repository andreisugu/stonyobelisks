#!/usr/bin/env bash
#
# check-release-notes.sh — enforce the release-notes bar for version tags.
#
# usage:
#   scripts/check-release-notes.sh <tag>          lint the tag's annotation
#   scripts/check-release-notes.sh --file <path>  lint a notes file before tagging
#
# The bar (deliberately modest; full notes are expected, one-liners are not):
#   - a non-empty annotation
#   - at least MIN_CHARS characters
#   - at least MIN_SECTIONS level-2 ('## ') sections
#   - no placeholder markers (TODO / TBD / placeholder / lorem)
#
# The tag annotation is the canonical release notes: the GitHub release and the
# Pumpkin Market publish workflow both read it (see docs/RELEASING.md).
#
# Exit status: 0 pass; 1 bar not met (hint printed); 2 usage error.

set -euo pipefail

MIN_CHARS=600
MIN_SECTIONS=2

fail() {
    printf 'release-notes: %s\n' "$*" >&2
    exit 1
}

if [[ $# -eq 2 && $1 == "--file" ]]; then
    mode="file"
    target=$2
elif [[ $# -eq 1 && $1 != --* ]]; then
    mode="tag"
    target=$1
else
    printf 'usage: %s <tag> | %s --file <notes-file>\n' "$0" "$0" >&2
    exit 2
fi

if [[ $mode == tag ]]; then
    git rev-parse --git-dir >/dev/null 2>&1 || fail "not a git checkout"
    if ! git rev-parse -q --verify "refs/tags/$target" >/dev/null 2>&1; then
        fail "no such tag: $target"
    fi
    contents=$(git tag -l --format='%(contents)' "$target")
    [[ -n ${contents//[[:space:]]/} ]] \
        || fail "tag $target has no annotation; releases require full notes (see docs/RELEASING.md)"
else
    [[ -f $target ]] || fail "no such file: $target"
    contents=$(cat "$target")
fi

chars=${#contents}
if (( chars < MIN_CHARS )); then
    if [[ $mode == "tag" ]]; then
        fail "notes are $chars chars; the bar is $MIN_CHARS. Write full notes (structure: docs/RELEASING.md) and re-tag with: git tag -a $target --cleanup=verbatim -F <notes-file> -f && git push -f origin $target"
    else
        fail "notes are $chars chars; the bar is $MIN_CHARS. Write full notes (structure: docs/RELEASING.md), then pass the file to scripts/tag-release.sh"
    fi
fi

sections=$(grep -c '^## ' <<<"$contents" || true)
if (( sections < MIN_SECTIONS )); then
    fail "notes have $sections level-2 ('## ') sections; the bar is $MIN_SECTIONS (structure: docs/RELEASING.md)"
fi

if grep -qiE '\b(TODO|TBD|placeholder|lorem)\b' <<<"$contents"; then
    fail "notes contain a placeholder marker (TODO/TBD/placeholder/lorem); finish them before tagging"
fi

printf 'release-notes: OK (%s chars, %s sections)\n' "$chars" "$sections"
