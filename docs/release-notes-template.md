# Release notes template

Copy this file, fill every section, and pass it to `scripts/tag-release.sh`.
Delete sections that genuinely do not apply, but keep at least the "What's new"
(or "Fixes") and "Install" sections — CI enforces a minimum of two `##`
sections and 600 characters (scripts/check-release-notes.sh).

Rules for the content:

- First release of a line: a complete feature tour, not a changelog.
- Later releases: what changed since the previous tag, written for players and
  server owners — not a raw commit log.
- No AI/tool attribution, no internal ticket IDs (repo hard rule).
- Always refresh the wasm SHA-256 in the Checksums section
  (`sha256sum target/wasm32-wasip3/release/stonyobelisks_pumpkin.wasm`) and name
  the versioned release asset (`stonyobelisks_pumpkin-<version>.wasm`) in it.

---

StonyObelisks vX.Y.Z — one-line summary of what this release is about.

Optional intro paragraph: context, platform versions tested
(Pumpkin host + plugin API), license.

## What's new

- Feature or change, phrased for players and server owners.
- Another one, with the config key or command that controls it where relevant.

## Fixes

- Bug fixed, with the user-visible symptom it resolves.

## Permissions & configuration

- New or changed permission nodes, config keys, or tier fields.
- (Omit when nothing changed.)

## Install

Drop `stonyobelisks_pumpkin-<version>.wasm` into your Pumpkin server's
`plugins/` folder and restart (delete the previous version's file first —
Pumpkin loads every file in `plugins/`; the installed filename itself is free).
`config.toml` generates on first boot; `/so reload` applies changes live.
Upgrading from vA.B.C: notes on data/config migration if any.

## Known limitations

- Honest notes on upstream platform limitations that affect this release.
- (Omit when none.)

## Checksums

SHA-256 (`stonyobelisks_pumpkin-<version>.wasm`):

```
<fill in>
```
