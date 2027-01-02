#!/usr/bin/env bash
#
# tag-release.sh — cut a versioned release with full notes, in one command.
#
# usage: scripts/tag-release.sh [--dry-run] <vMAJOR.MINOR.PATCH> <notes-file>
#
# Steps (each refused with a clear error when its precondition is not met):
#   1. validate the tag name and that it does not exist locally or on origin
#   2. lint the notes file against the release-notes bar
#      (scripts/check-release-notes.sh --file)
#   3. require a clean working tree (dirty trees build '-dirty' versions)
#   4. create the annotated tag at HEAD with the notes file as the annotation
#   5. assert the derived version matches the tag (scripts/git-version.sh --tag)
#   6. push the tag (CI validates it, including the notes bar)
#   7. build the release wasm and create the GitHub release with the same
#      notes and the versioned wasm attached
#      (stonyobelisks_pumpkin-<version>.wasm)
#
# The tag annotation is the canonical release notes: the GitHub release and the
# Pumpkin Market publish workflow (.github/workflows/market.yml) both read it.
# Notes structure and the full procedure: docs/RELEASING.md.
# Template to copy: docs/release-notes-template.md.
#
# Requires: git, cargo with the wasm32-wasip3 target, and an authenticated
# `gh` CLI for the GitHub release step.

set -euo pipefail

REPO_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$REPO_ROOT"

fail() {
    printf 'tag-release: %s\n' "$*" >&2
    exit 1
}

DRY_RUN=0
if [[ ${1:-} == "--dry-run" ]]; then
    DRY_RUN=1
    shift
fi

if [[ $# -ne 2 ]]; then
    printf 'usage: %s [--dry-run] <vMAJOR.MINOR.PATCH> <notes-file>\n' "$0" >&2
    exit 2
fi
TAG=$1
NOTES=$2

[[ $TAG =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] \
    || fail "tag must be vMAJOR.MINOR.PATCH, got '$TAG'"
[[ -f $NOTES ]] || fail "notes file not found: $NOTES"
if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null 2>&1; then
    fail "tag $TAG already exists locally"
fi
if git ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null 2>&1; then
    fail "tag $TAG already exists on origin"
fi

"$REPO_ROOT/scripts/check-release-notes.sh" --file "$NOTES"

if [[ -n $(git status --porcelain) ]]; then
    fail "working tree is dirty; commit or stash first (dirty trees build '-dirty' versions)"
fi

VERSION=${TAG#v}
WASM=target/wasm32-wasip3/release/stonyobelisks_pumpkin.wasm
# Release assets carry the version; the build output keeps cargo's plain name.
# The installed filename is free (the plugin names itself from its component
# metadata), but upgraders must delete the previous file: Pumpkin loads every
# file in plugins/.
VERSIONED_WASM="target/wasm32-wasip3/release/stonyobelisks_pumpkin-${VERSION}.wasm"

if (( DRY_RUN )); then
    printf 'dry-run: would tag %s at %s with notes from %s\n' \
        "$TAG" "$(git rev-parse --short HEAD)" "$NOTES"
    printf 'dry-run: would assert the derived version, push the tag, build %s,\n' "$WASM"
    printf 'dry-run: and create the GitHub release "StonyObelisks %s" with the same notes\n' "$VERSION"
    printf 'dry-run: and the versioned asset %s\n' "$VERSIONED_WASM"
    exit 0
fi

# --cleanup=verbatim is required: the default 'strip' cleanup deletes lines
# starting with '#', which would remove every '## ' section heading from the
# notes (and fail the CI notes bar).
git tag -a "$TAG" --cleanup=verbatim -F "$NOTES" HEAD
./scripts/git-version.sh --tag "$TAG"
git push origin "$TAG"

cargo build --release --target wasm32-wasip3 -p stonyobelisks-pumpkin --locked
test -f "$WASM" || fail "expected wasm artifact missing: $WASM"
cp "$WASM" "$VERSIONED_WASM"

gh release create "$TAG" "$VERSIONED_WASM" \
    --title "StonyObelisks $VERSION" \
    --notes-file "$NOTES"

printf 'tag-release: released %s\n' "$TAG"
printf 'next (optional): dispatch the Pumpkin Market workflow — docs/storefront/SUBMITTING.md\n'
