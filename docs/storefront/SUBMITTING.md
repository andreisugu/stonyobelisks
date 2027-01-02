# Pumpkin Market submission guide

Status: **listing created as a draft, binary uploaded, readiness green — not submitted for review.** The Market listing exists (id `347`, public_id `jJ0AlF17`, status `draft`). Icon, description, commands, keywords, gallery (8 screenshots), and the v0.1.0 binary are all in place; the API reports `canPublish: true` with no missing requirements. The review submission has NOT been pressed — that is the owner's explicit decision. While the status is draft, the pretty page URL 404s and the public API serves only a bare projection; the storefront page renders once a version is published.

## What is already prepared

| Piece | Location | Notes |
| :--- | :--- | :--- |
| Listing copy (description) | `docs/storefront/pumpkin.md` | Fed to the metadata generator as the README input |
| Canonical listing metadata | `.github/plugin-info.json` | Name, summary, 23 commands with permissions; validated with the action's own generator |
| Listing state summary | `docs/storefront/pumpkin-market.json` | Pure listing metadata (ids, sources, gallery order) |
| Icon | `docs/storefront/icon.png` | Uploaded |
| Recipe graphics | `docs/storefront/recipes/` | Referenced from the listing copy via raw.githubusercontent URLs |
| Publish workflow | `.github/workflows/market.yml` | Manual dispatch only, `dry-run` defaults to true, pinned action SHA |
| Release artifact | GitHub release `v0.1.0` | `stonyobelisks_pumpkin-0.1.0.wasm` (versioned asset name), version derived from the git tag |

The publish workflow uses `damienmillet/pumpkinmc-market-action` (pinned) and its `generate-market-metadata` companion. It asserts the tag matches the derived version (`scripts/git-version.sh --tag`), builds the WASM, generates listing metadata, and uploads version + metadata + icon. The repository secret `PUMPKIN_MARKET_TOKEN` (a Market API token stored outside the repo) and the variable `PUMPKIN_MARKET_PLUGIN_ID` = `347` are already configured.

## Remaining steps

1. ~~**Create the listing**~~ — DONE: draft id `347`, public_id `jJ0AlF17`.
2. ~~**Configure credentials**~~ — DONE: repo secret and variable set.
3. ~~**Fill metadata, icon, gallery, binary**~~ — DONE: readiness reports `canPublish: true`, no missing requirements.
4. **Test with a dry run** (optional): dispatch the *Pumpkin Market* workflow (Actions tab) with the tag (e.g. `v0.1.0`) and `dry-run = true`. It validates inputs and resolves the listing without any write.
5. **Submit for review** (owner decision): the version binary is already uploaded, so submission is the separate review-publish call (`POST /api/plugins/{id}/publish`) or the dashboard button — not the workflow. Leave `upload-screenshots` off on any workflow run unless you deliberately want to add `docs/storefront/screenshots/*` to the gallery (add-only API; the gallery is curated manually).

## Notes

- The workflow is **manual-dispatch only**. Tag pushes do not publish anything; wiring tag-push publishing later is a deliberate one-line change.
- Release notes sent to the Market come from the **git tag annotation** (see `docs/RELEASING.md`) — the annotation is the canonical notes source, so keep it in sync with the GitHub release body.
- The Market signs every download with a per-request `wasm_signature` section, so download hashes are unstable; the GitHub release asset hash is the stable reference.
- Optional later: Ed25519 plugin signing (`sign-pumpkin-plugin` / `verify-pumpkin-plugin` companion actions) and the `test-pumpkin-plugin` smoke-test action before publish.
