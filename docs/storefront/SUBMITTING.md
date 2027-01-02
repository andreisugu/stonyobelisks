# Pumpkin Market submission guide

Status: **prepared, not submitted.** Everything the Market API needs from this
repository is in place; the remaining steps happen on the Market website and in
repo settings, and the final publish is a manual workflow dispatch.

## What is already prepared

| Piece | Location | Notes |
| :--- | :--- | :--- |
| Listing copy (description) | `docs/storefront/pumpkin.md` | Fed to the metadata generator as the README input |
| Canonical listing metadata | `.github/plugin-info.json` | Name, summary, 23 commands with permissions; validated with the action's own generator |
| Icon | `docs/storefront/icon.png` | Uploaded as `icon-file` on publish |
| Recipe graphics | `docs/storefront/recipes/` | Referenced from the listing copy via raw.githubusercontent URLs |
| Publish workflow | `.github/workflows/market.yml` | Manual dispatch only, `dry-run` defaults to true, pinned action SHA |
| Release artifact | GitHub release `v0.1.0` | `stonyobelisks_pumpkin.wasm`, version derived from the git tag |

The publish workflow uses `damienmillet/pumpkinmc-market-action` (pinned to the
`v1` commit) and its `generate-market-metadata` companion. It asserts the tag
matches the derived version (`scripts/git-version.sh --tag`), builds the WASM,
generates listing metadata, and uploads version + metadata + icon + screenshots.

## Remaining steps (require the Market account)

1. **Create the listing** on [market.pumpkinmc.org](https://market.pumpkinmc.org).
   The API publishes to an existing listing; it cannot create one.
2. **Generate an API token** in the account settings with scopes:
   - `plugins:update` (listing metadata)
   - `plugins:versions:upload` (publish releases)
   - `plugins:media:upload` (icon and screenshots)
3. **Configure the repository**:
   - Secret `PUMPKIN_MARKET_TOKEN` = the token from step 2.
   - Variable `PUMPKIN_MARKET_PLUGIN_ID` = the listing's numeric/public ID.
4. **Capture showcase screenshots** into `docs/storefront/screenshots/`
   (PNG/JPG/WebP). This is the one content gap: the directory does not exist
   yet. Suggested shots: the 4-row Chest GUI destination list, the Bedrock
   SimpleForm destination list, an in-world Obelisk monument with nameplate,
   and the recipe viewer. The Market API is add-only for screenshots, so
   curate before the first real publish.
5. **Test with a dry run**: dispatch the *Pumpkin Market* workflow
   (Actions tab) with the tag (e.g. `v0.1.0`) and `dry-run = true`. It
   validates inputs and resolves the listing without any write.
6. **Publish**: dispatch again with `dry-run = false`. Uploads are idempotent —
   re-running with the same version skips the upload.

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
