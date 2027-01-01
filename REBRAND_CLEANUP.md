# StonyWaystones — Future Rename / Rebrand Cleanup

Local working notes for the later full renaming & rebranding pass (plugin identity, commands, permission nodes,
internal identifiers, storage/PDC compatibility, docs/storefront/assets). Do not treat this as product documentation.

## Current state after the 20 Obelisks / 17 Link Plates / 4 activators pass

- Item display names are now:
  - **Obelisks** (20 themed full-block variants; top block is the item icon)
  - **Link Plates** (all 17 vanilla pressure plates)
  - **Lodestar** (`compass`), **Gilded Eye** (`ender_eye`), **Recall Shard** (`amethyst_shard`, yields 2),
    **Bound Pearl** (`ender_pearl`, yields 2)
- Recipes are 41 shaped recipes. Recipe-book components still rely on the original PDC/stripped-component workaround.
- The old `andesite` variant/PDC value is accepted as a legacy alias and maps to **Stone Brick Obelisk**
  (old placed Andesite monuments still have old blocks in the world until broken/rebuilt).
- The landing-side fix (`landing_offsets_for_yaw`) is also in this change.
- Full rebranding was intentionally deferred; many internal/command/plugin identifiers still say `waystones`,
  `warp_*`, `stw`, `StonyWaystones`.

## Plugin / package / repository identity

- Plugin metadata name `stonywaystones` (`PluginMetadata.name`, data folder `plugins/data/stonywaystones/`).
- Plugin display name / brand: `StonyWaystones` in:
  - `README.md` title/hero/labels/images and links
  - `AGENTS.md`
  - `docs/storefront/pumpkin.md` / `docs/storefront/pumpkin-market.json` listing name/keywords/description
  - `docs/storefront/icon.png` (old Waystone pixel-art icon)
  - `crates/stonywaystones-pumpkin/Cargo.toml` description; `Cargo.toml` repository URL
  - `crates/stonywaystones-pumpkin/src/lib.rs` metadata description, `StonyWaystones loaded/unloaded` logs,
    permission descriptions, `/sws help` header/footer
  - command help / info / chat responses (some may still say `StonyWaystones` intentionally as brand prefix)
  - `scripts/smoke-test.sh` echo/cache dir (`$HOME/.cache/stonyperms-live-smoke`) and log patterns
  - `scripts/git-version.sh` comments still reference StonyPerms/stonyperms repos and nonexistent
    `docs/versioning.md` (borrowed scaffold)
  - `.github/workflows/ci.yml` package/repo names, job names
- Crate/package names: `stonywaystones-core`, `stonywaystones-pumpkin`, `stonywaystones` workspace.
- Repository URL `https://github.com/andreisugu/stonywaystones` in README/storefront/Cargo metadata/CI notes.
- `docs/storefront/pumpkin.md`, `docs/storefront/pumpkin-market.json` filenames and storefront raw URLs.
- `pumpkin-market.json` keywords still include `waystones`; listing is not yet published, so update before submission.

## Commands / help / docs

- Root aliases in `crates/stonywaystones-pumpkin/src/lib.rs`:
  `COMMAND_NAMES = ["waystones", "sws", "waystone", "stonywaystones"]`.
- All `/sws ...` / `/waystones ...` help text, usage/error strings, README command table,
  `docs/storefront/pumpkin.md` command table, `pumpkin-market.json` command entries/aliases,
  smoke-test invocations and tab-completion docs.
- Command argument key `"waystone"` and many internal identifiers:
  `WaystoneSuggest`, `WaystoneSuggestMode`, `WaystoneService`, `Waystone`, `WaystoneVariant`,
  `resolve_visible_waystone`, `cmd_*` names, `waystone` subcommand arg keys.
- Subcommand literals that could be renamed in a rebrand: `warp`, `place`, `pin`, `hide`, `unhide`,
  `forget`, `reorder`, `rename`, `icon`, `visibility`, `protect`, `hologram`, `share`, `remove`,
  `give`, `rebuild`, `reload`, `info`, `menu`, `recipes`, `list`, `help`.
- `/sws give` now accepts BOTH legacy and new literal item tokens:
  `waystone`/`obelisk`, `warp_plate`/`link_plate`, `warp_stone`/`lodestar`, `warp_scroll`/`gilded_eye`,
  `return_scroll`/`recall_shard`, `bound_scroll`/`bound_pearl`. Decide canonical names + legacy aliases later.
- Chat prefix `&6[SW]&r` / plugin short name `SW` (README/titles/UI/messages).

## Permissions

- Namespace `stonywaystones:*` and all 15 nodes:
  `use`, `place`, `edit.visibility`, `edit.protection`, `edit.share`, `visibility.public`,
  `command.warp`, `command.menu`, `bypass.cost`, `bypass.cooldown`, `bypass.dimension`,
  `bypass.combat`, `bypass.limit`, `manage`, `admin`.
- Descriptions in `lib.rs` and README permission table (already updated to Obelisk/Link Plate wording,
  but node identifiers remain `stonywaystones:*`).
- Permission defaults derive from `[policy]` in `config.rs`; renaming the plugin/permission namespace
  requires StonyPerms migration/aliases so existing grants don't silently stop applying.

## Config keys / file paths

- Data file: `plugins/data/stonywaystones/config.toml`; store file: `waystones.json` (atomic `.json.tmp` rename).
- Config sections/keys containing legacy terms:
  - `[general]` `display_nameplates`, `display_warp_plate_nameplates`
  - `[limits]` `max_warp_plates_per_player`
  - `[travel]` `warp_stone_cooldown_seconds`, `warp_plate_cooldown_seconds`, `warp_plates_cost_xp`
  - `[recipes]` `enable_waystone_recipes`, `enable_warp_stone`, `enable_scrolls`, `enable_warp_plates`
  - `[policy]` keys mention command/warp/menu; managers list.
- Comments/templates in `config.rs` were updated to Obelisk/Link Plate wording, but keys/file names are unchanged.
- Renaming keys needs backward-compatible aliases + config migration (with backup) so existing servers keep settings.

## Internal IDs / persistence / item metadata

- PDC namespace `stonywaystones` (`items.rs`), keys `kind`, `variant`, `bound_id`, `bound_name`.
- PDC `kind` values remain legacy: `waystone`, `warp_stone`, `warp_scroll`, `return_scroll`,
  `bound_scroll`, `warp_plate`.
- `TravelItemKind` enum variant names, `Waystone`/`WarpPlate` structs, `WaystoneService`, `StoreSnapshot`
  JSON fields `waystones`, `warp_plates`, `players`; `schema_version = 1`.
- `WaystoneVariant` keys: existing stable keys kept (`stone_brick`, `mossy`, `deepslate`, `tuff`, `copper`,
  `sandstone`, `red_sandstone`, `prismarine` [now Ocean], `quartz`, `blackstone`, `nether_brick`);
  new keys `oxidized_copper`, `resin`, `mud_brick`, `frost`, `calcite`, `cinnabar`, `sulfur`,
  `soulshale`, `end`. Legacy `andesite` maps to `stone_brick` via serde alias + `FromStr`.
- `WarpPlateVariant` keys: all legacy 8 keys kept; new keys `birch`, `jungle`, `acacia`, `dark_oak`,
  `mangrove`, `cherry`, `pale_oak`, `poplar`, `bamboo`. Error kind still `warp_plate_variant`.
- Recipe IDs still legacy (`stonywaystones:waystone_<key>`, `warp_plate_<key>`, `warp_stone`,
  `warp_scroll`, `return_scroll`, `bound_scroll`) and recipe-book groups still
  `stonywaystones:waystones`, `warp_plates`, `scrolls`; renaming IDs/groups should consider existing
  worlds/recipe unlock storage.
- Player profile JSON fields `last_waystone`, `warp_stone_cooldown_until`.
- Internal comments/identifiers/test names across crates still say Waystone/Warp Plate/Scroll/etc.

## Remaining user-facing / docs cleanup from this pass

- `README.md` / `docs/storefront/pumpkin.md` still brand as StonyWaystones and command paths `/waystones` / `/sws`
  (intentional for now), plus images/files named `waystones-variants.gif`, `warp-plates-variants.gif`,
  `travel-items.png` (graphics content already regenerated for 20/17/new items).
- Storefront screenshots `docs/storefront/screenshots/01-all-variants-showcase.png`,
  `02-recipe-book-variants.png`, `03-crafted-item-tooltip.png` still show the old 12/8 lineup and old items —
  retake for Pumpkin Market before publishing. `pumpkin-market.json` captions/checklist already note this.
- `docs/storefront/icon.png` still old icon; consider new brand icon.
- `README.md` known-limitations/help wording updated to obelisk where touched; run a final grep for
  `Waystone|Warp Plate|Warp Stone|Warp Scroll|Return Scroll|Bound Scroll|Scroll` before rebrand release.
- `docs/storefront/pumpkin.md`/`README.md` permissions/paths still `stonywaystones:` and `/sws` by design.
- `AGENTS.md` still references repo/crate name and command aliases; old `/ws`/private-chat input lines were fixed.
- `docs/storefront/pumpkin.md` Quick Start uses `allowed_permissions`; `smoke-test.sh` uses `permissions` key
  under overrides — verify which Pumpkin config key is current during rebrand/docs cleanup.
- `scripts/git-version.sh` stale comments (`StonyPerms`, `stonyperms-*`, `docs/versioning.md`) and
  `scripts/smoke-test.sh` cache dir `stonyperms-live-smoke` are leftover scaffold naming.
- Help/usage strings in `commands.rs` were bulk-updated to Obelisk/Link Plate/Lodestar/Gilded Eye/
  Recall Shard/Bound Pearl, but some grammar/comments/docstrings still say plural "Obelisks GUI" etc — polish later.
- `ui.rs` / `events.rs` comments/docstrings and internal variable names still use old Waystone/Warp terminology.

## Unimplemented/deferred decisions

- **Shapeless re-skinning recipe** (`1x any Obelisk + 1x matching Top Block`) was NOT implemented in this pass:
  current stripped-component matcher only tracks plain registry-key deltas; tagged PDC items are excluded from
  plain snapshots. Needs a dedicated PDC-aware crafting/event handler preserving custom name/lore/PDC.
- **Hard stack caps** from the proposal (`Lodestar` stack 1, activators stack 16) are not enforced; recipe yields
  (1, 1, 2, 2) are implemented. Vanilla materials still stack to 64; verify Pumpkin API support if desired.
- Optional extra block pairs mentioned in the proposal (Cinnabar/Sulfur already included; End/Ocean included;
  quartz/purpur etc all included) — current lineup is exactly the 20 listed.
- Legacy item names/lore on old saved items remain in inventories until re-crafted/migrated; consider a migration
  sweep (old `Warp Stone`/`Warp Scroll`/`Return Scroll`/`Bound Scroll` names + old `Warp Plate` display names)
  when rebranding.
- Proper item/recipe naming pass may also rename:
  - `TravelItemKind` variants and PDC keys
  - `Waystone*` structs/enums/functions/modules/crates
  - recipe IDs, recipe groups, config keys, permission nodes, data file `waystones.json`
  - command roots/aliases and command argument placeholders (`<waystone>` → `<obelisk>` partial in docs/help)
  - storefront filenames/assets and GitHub repository name/topics/description.

## Verification done for this pass

- Model unit tests (20 unique Obelisk keys/base/top; 17 Link Plates; legacy andesite migration; landing side).
- Recipe matcher tests for all 20 Obelisk + all 17 Link Plate + 4 activator recipes, vanilla rejections
  (including vanilla Compass, Eye of Ender, pressure plates, chiseled blocks), self-ingredient Bedrock/Java
  reconciliation/yields.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo test --workspace --locked`, `cargo build --release --target wasm32-wasip3 -p stonywaystones-pumpkin`,
  `shellcheck scripts/*.sh`, `./scripts/smoke-test.sh` on Pumpkin `0.3.1+26.4.1-26.70`.
