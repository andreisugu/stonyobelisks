# Cutting a release

Every versioned release carries **full release notes**, and the notes have one
canonical home: **the git tag annotation**. Both the GitHub release and the
Pumpkin Market publish workflow read it, so writing the notes once makes them
appear everywhere.

## The one command

```bash
scripts/tag-release.sh vX.Y.Z path/to/notes.md
```

The script refuses to cut a release unless:

1. the tag name is `vMAJOR.MINOR.PATCH` and does not exist locally or on origin,
2. the notes file passes the notes bar (below),
3. the working tree is clean (dirty trees would build `-dirty` versions).

It then tags HEAD with the notes as the annotation, asserts the derived version
matches the tag, pushes the tag (CI re-validates everything), builds the release
wasm, and creates the GitHub release with the same notes and the wasm attached
as `stonyobelisks_pumpkin-<version>.wasm` (the build output keeps cargo's plain
name). The installed filename is free — the plugin names itself from its
component metadata — but upgraders must delete the previous version's file
because Pumpkin loads every file in `plugins/`; the notes template's Install
section says so.
`--dry-run` prints the plan without side effects.

Prerequisites on the machine cutting the release: cargo with the `wasm32-wasip3`
target and an authenticated `gh` CLI.

## Writing the notes

1. Copy [release-notes-template.md](release-notes-template.md) to a working
   path (for example `/tmp/release-notes-vX.Y.Z.md`).
2. Fill every section. First release of a line: a complete feature tour.
   Later releases: what changed since the previous tag, written for players
   and server owners — never a raw commit log, never AI/tool attribution.
3. Refresh the wasm SHA-256 in the Checksums section.

## The notes bar (enforced by CI on every tag push)

`scripts/check-release-notes.sh` runs in the CI `version` job on tag pushes and
fails the build when the annotation is:

- empty or missing (lightweight tag),
- under 600 characters,
- missing level-2 (`## `) sections (fewer than 2),
- containing placeholder markers (TODO / TBD / placeholder / lorem).

You can run it locally any time:

```bash
scripts/check-release-notes.sh v0.1.0                 # lint an existing tag
scripts/check-release-notes.sh --file /tmp/notes.md   # lint before tagging
```

## Fixing a rejected tag

Re-tag with the full notes and force-push (the commit does not change, only the
annotation). `--cleanup=verbatim` is required — git's default cleanup strips
lines starting with `#`, which would delete every `## ` section heading:

```bash
git tag -a vX.Y.Z -f --cleanup=verbatim -F /tmp/release-notes-vX.Y.Z.md <commit>
git push -f origin vX.Y.Z
```

Use the released commit explicitly — omitting it tags HEAD, which may be ahead
of the release. The wasm asset is unaffected: the version derives from the tag
name, not the annotation.

## After the release

- GitHub release: created automatically by `tag-release.sh`.
- Pumpkin Market: optional manual dispatch of the *Pumpkin Market* workflow —
  see [storefront/SUBMITTING.md](storefront/SUBMITTING.md). It reads the same
  tag annotation as the version's release notes.
