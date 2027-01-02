# Pumpkin Market submission guide

Status: **listing created as a draft, not submitted for review.** The Market
listing exists (id `347`, public_id `jJ0AlF17`, status `draft`, created
2027-01-02 via `POST /api/plugins/draft`). No publish call has been made;
the API reports `canPublish: false` with two missing requirements: the store
icon and the .wasm binary. Note: anonymous public search lists a draft as a bare
record (name/category/developer, `version: null`) and the public API serves it,
but the pretty page URL 404s while status is draft — the storefront page
renders only once a version is published.

Everything the Market API needs from this repository is in place; the
remaining steps are metadata/media fills (no review trigger) and, only on an
explicit owner decision, the binary upload that submits for review.

## What is already prepared

| Piece | Location | Notes |
| :--- | :--- | :--- |
| Listing copy (description) | `docs/storefront/pumpkin.md` | Fed to the metadata generator as the README input |
| Canonical listing metadata | `.github/plugin-info.json` | Name, summary, 23 commands with permissions; validated with the action's own generator |
| Icon | `docs/storefront/icon.png` | Uploaded as `icon-file` on publish |
| Recipe graphics | `docs/storefront/recipes/` | Referenced from the listing copy via raw.githubusercontent URLs |
| Publish workflow | `.github/workflows/market.yml` | Manual dispatch only, `dry-run` defaults to true, pinned action SHA |
| Release artifact | GitHub release `v0.1.0` | `stonyobelisks_pumpkin-0.1.0.wasm` (versioned asset name), version derived from the git tag |

The publish workflow uses `damienmillet/pumpkinmc-market-action` (pinned to the
`v1` commit) and its `generate-market-metadata` companion. It asserts the tag
matches the derived version (`scripts/git-version.sh --tag`), builds the WASM,
generates listing metadata, and uploads version + metadata + icon + screenshots.

## Remaining steps

1. ~~**Create the listing**~~ — DONE 2027-01-02: draft id `347`, public_id
   `jJ0AlF17`, via `POST /api/plugins/draft` (required the account MasterKey;
   the release key lacks `plugins:create` and was refused with a clean 403).
2. **GitHub Actions secret** (only needed for the workflow path): add secret
   `PUMPKIN_MARKET_TOKEN` = the release key from
   `~/.config/chaonius/pumpkin-market-release.token` (scopes: `plugins:read`,
   `plugins:download`, `plugins:update`, `plugins:versions:upload`,
   `plugins:media:upload`, `plugins:publish`). Local API work reads the token
   files directly and needs no repo secret.
3. **Configure the repository variable**: `PUMPKIN_MARKET_PLUGIN_ID` = `347`
   (the action also accepts the public_id `jJ0AlF17`).
4. ~~**Capture showcase screenshots**~~ — DONE 2027-01-02: 12 in-game captures
   (owner's Horizon screenshots, oldest four excluded) curated into
   `docs/storefront/screenshots/`; lineup shots cropped to remove overlapping
   nameplate text, the two full-HD shots downscaled to 1600px. 8 uploaded to
   the Market gallery, all referenced from `README.md` and `pumpkin.md`.
   The Market API is add-only for screenshots, so curate before any future
   upload.
5. **Test with a dry run**: dispatch the *Pumpkin Market* workflow
   (Actions tab) with the tag (e.g. `v0.1.0`) and `dry-run = true`. It
   validates inputs and resolves the listing without any write.
6. **Publish**: dispatch again with `dry-run = false`. Uploads are idempotent —
   re-running with the same version skips the upload. Leave
   `upload-screenshots` off unless you deliberately want to add
   `docs/storefront/screenshots/*` to the gallery (add-only API; the gallery
   is curated manually).

Until steps 1–3 are done, workflow runs skip with a warning (`warn: true`)
instead of failing.

## Notes

- The workflow is **manual-dispatch only**. Tag pushes do not publish anything;
  wiring tag-push publishing later is a deliberate one-line change.
- Release notes sent to the Market come from the git tag annotation, so keep
  tag messages reader-friendly.
- Optional later: Ed25519 plugin signing (`sign-pumpkin-plugin` /
  `verify-pumpkin-plugin` companion actions) and the `test-pumpkin-plugin`
  smoke-test action before publish.
