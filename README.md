<p align="center">
  <img src="docs/storefront/icon.png" alt="StonyObelisks" width="128" />
</p>

# StonyObelisks

**Clean-room craftable Obelisk monuments, Lodestar/Gilded Eye/Recall Shard/Bound Pearl, and Link Plates for [PumpkinMC](https://pumpkinmc.org/).**

Built as a pure-Rust `wasm32-wasip3` WASM component with no dependency plugin or external runtime services, zero network access, no resource pack requirement, instant same-dimension warps (no loading screen) and configurable cross-dimension travel, item-safe Chest GUIs for Java Edition, command-driven native Forms on Bedrock (see Known limitations), floating `TextDisplay` nameplates, and StonyPerms / Pumpkin permission integration.

## Crafting Recipes

<p align="center">
  <img src="docs/storefront/recipes/obelisks-variants.gif" alt="20 Obelisk Variants Crafting Recipes" width="48%" />
  <img src="docs/storefront/recipes/link-plates-variants.gif" alt="17 Link Plate Variants Crafting Recipes" width="48%" />
</p>

<p align="center">
  <img src="docs/storefront/recipes/activators.png" alt="Lodestar, Gilded Eye, Recall Shard, and Bound Pearl Crafting Recipes" width="96%" />
</p>

## In-game Screenshots

<p align="center">
  <img src="docs/storefront/screenshots/obelisk-in-build.png" alt="An Obelisk monument beside a player build, with its nameplate" width="96%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/obelisk-variants-1.png" alt="Obelisk variant monuments, lineup 1" width="96%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/obelisk-variants-2.png" alt="Obelisk variant monuments, lineup 2" width="96%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/link-plates-1.png" alt="Link Plate variants" width="96%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/warp-screen.png" alt="Destination GUI with warp tooltip" width="48%" />
  <img src="docs/storefront/screenshots/recipes-obelisks.png" alt="Recipe viewer: Obelisks" width="48%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/recipes-lodestar.png" alt="Recipe viewer: Lodestar" width="48%" />
  <img src="docs/storefront/screenshots/recipes-gilded-eye.png" alt="Recipe viewer: Gilded Eye" width="48%" />
</p>

<p align="center">
  <img src="docs/storefront/screenshots/recipes-recall-shard.png" alt="Recipe viewer: Recall Shard" width="48%" />
  <img src="docs/storefront/screenshots/recipes-bound-pearl.png" alt="Recipe viewer: Bound Pearl" width="48%" />
</p>

## Features

- **20 Craftable Themed Obelisk Variants:** Stone Brick, Mossy Ruins, Deepslate, Tuff, Copper, Oxidized Copper, Sandstone, Red Sandstone, Resin, Ocean, Mud Brick, Frost, Calcite, Cinnabar, Sulfur, Quartz, Blackstone, Nether Brick, Soulshale, and End — each forms a 2-block-tall full-block monument with a unique chiseled/pillar top item icon and an optional floating `TextDisplay` nameplate.
- **Placement-Side Arrival:** Placing an Obelisk records your look direction; warping to it lands you on the side you stood on when placing it, facing the Obelisk.
- **Anvil Renaming & Pedestal Icons:** Rename an Obelisk item in an Anvil before placing to name it immediately, and place it atop any decorative block to automatically use that block as its GUI icon.
- **Discovery, Visibility & Private Sharing:**
  - `Discoverable` (default) — players must visit and interact with an Obelisk once before it appears in their list.
  - `Public` — globally visible to everyone.
  - `Private` — visible only to the owner, explicitly shared players, and managers.
- **Break & Explosion Protection:** Protected Obelisks and Link Plates resist non-owner breaking and Creeper/TNT/Wither explosions.
- **Survival Travel Items:**
  - **Lodestar** (`compass`, glinting) — reusable item that opens your Obelisks anywhere on a native item cooldown.
  - **Gilded Eye** (`ender_eye`, glinting) — single-use item that opens your Obelisk list anywhere at zero XP cost.
  - **Recall Shard** (`amethyst_shard`, glinting) — single-use item that warps back to your last-used Obelisk (yields 2).
  - **Bound Pearl** (`ender_pearl`, glinting) — sneak + right-click an Obelisk to bind; right-click anywhere later to warp directly (yields 2).
  - **Link Plate (17 variants)** — all 17 real vanilla pressure plates (stone, blackstone, iron, gold, oak, spruce, birch, jungle, acacia, dark oak, mangrove, cherry, pale oak, poplar, bamboo, crimson, warped) with a floating `TextDisplay` hologram (`→ <Obelisk>` or `Unlinked`). Sneak + right-click to link to any Obelisk; step on it to warp automatically.
- **Toggleable Floating Holograms:** Toggle Obelisk and Link Plate holograms globally (`general.display_nameplates` / `general.display_link_plate_nameplates` in `config.toml`), per-monument/per-plate in the Chest GUI (`glow_ink_sac` / `ink_sac` in slot `34`), in the Bedrock `CustomForm`, or via `/so hologram "<name>" <on|off>`.
- **Dual Native UI:**
  - **Java Edition:** Paginated item-safe 4-row Chest GUI (left-click to warp, right-click to pin, drag any inventory item onto a slot/icon button to customize the icon, bottom toolbar for visibility, protection, native Sign Editor rename/sharing, and hologram toggle), plus `/so recipes` interactive 3×3 recipe viewer.
  - **Bedrock Edition:** Command-driven native Forms — `/so menu` destination picker (same pin/`reorder` order as Java, distance and XP cost, a **Pin / Unpin** mode) and `/so recipes` recipe viewer. Physical block interactions (Obelisk taps, the manage form, Link Plate sneak-linking, Bound Pearl binding) do not reach plugins on Bedrock in this Pumpkin version — see Known limitations.
- **One-Time Recipe Discovery:** Picking up core crafting ingredients (`lodestone`, `amethyst_shard`, `ender_eye`, `ender_pearl`, `obsidian`) triggers a one-time chime and message pointing players to `/so recipes`, and all shaped recipes enable `show_notification(true)` in the recipe book.
- **Cross-Dimension Travel & Survival Balance:** Configurable distance-scaled and cross-dimension XP costs, cooldowns, stand-still warmup (cancelled on move/damage), combat-tag checks, nearby hostile mob checks, per-player & server placement caps, minimum spacing, dimension blacklists, and **ridden vehicle teleportation** (horses, boats, camels — same-dimension only; mounts stay behind on cross-dimension warps).

## Commands (`/obelisks`, `/so`, `/obelisk`, `/stonyobelisks`)

| Command | Description |
| :--- | :--- |
| `/so help [1\|2]` | Show paginated command help |
| `/so recipes` | Browse all 41 crafting recipes in an interactive Chest GUI / Bedrock Form |
| `/so menu` | Open the Obelisks Chest GUI / Bedrock Form |
| `/so list [page]` | List visible Obelisks in chat |
| `/so warp <name>` | Teleport to a visible Obelisk |
| `/so pin <name>` | Pin/unpin an Obelisk to the top of your list |
| `/so hide\|unhide <name>` | Hide or restore an Obelisk in your GUI |
| `/so forget <name>` | Forget a discovered Obelisk |
| `/so reorder <name> <up\|down\|top>` | Customize your personal Obelisk order |
| `/so rename "<obelisk>" "<new-name>"` | Rename an Obelisk you own |
| `/so icon "<obelisk>" [item\|reset]` | Set or reset an Obelisk's GUI icon (or drag any item onto it in the GUI!) |
| `/so visibility "<obelisk>" <discoverable\|public\|private>` | Change Obelisk visibility |
| `/so protect "<obelisk>" <on\|off>` | Toggle break & explosion protection |
| `/so hologram "<name>" <on\|off>` | Show or hide an Obelisk or Link Plate floating hologram |
| `/so share "<obelisk>" <add\|remove\|list> [player]` | Manage private share list |
| `/so remove <name>` | Dismantle an Obelisk cleanly |
| `/so info` | Display version, storage counts, and active settings |
| `/so give <player> <item> [variant] [amount]` | Give Obelisks, Link Plates, Lodestars, Gilded Eyes, Recall Shards, or Bound Pearls (`stonyobelisks:manage`) |
| `/so place "<name>" [variant]` | Place an Obelisk at your feet (`stonyobelisks:manage`) |
| `/so rebuild` | Recreate all Obelisk monuments, Link Plates & nameplates from storage (`stonyobelisks:admin`) |
| `/so reload` | Hot-reload `config.toml` and sync nameplates (`stonyobelisks:admin`) |

## Permissions & Standalone `[policy]`

On **standalone PumpkinMC servers** (without a permissions plugin), configure defaults and non-OP managers directly under `[policy]` in `config.toml` and run `/so reload`:

- `allow_command_warp = false`, `allow_command_menu = false`, `allow_public_visibility = false`
- `allow_edit_visibility = true`, `allow_edit_protection = true`, `allow_edit_share = true`
- `managers = ["YourAdminName"]` (case-insensitive usernames granted Manager privileges without `/op`)

With **StonyPerms** (or Pumpkin's built-in permissions), all **28** static nodes auto-discover (plus one node per configured role tier) and take their initial defaults from `[policy]`:

| Node | Default | Description |
| :--- | :--- | :--- |
| `stonyobelisks:use` | `allow` | Physical Obelisks, Lodestars, Gilded Eyes, Recall Shards, Bound Pearls, Link Plates, and personal `/so` commands (`help`, `info`, `list`, `pin`, `hide`, `unhide`, `forget`, `reorder`, `rename`, `remove`) |
| `stonyobelisks:place` | `allow` | Place craftable Obelisks and Link Plates |
| `stonyobelisks:edit.visibility` | `allow` | Change owned Obelisk visibility (`Discoverable` ↔ `Private`) |
| `stonyobelisks:edit.protection` | `allow` | Toggle break & explosion protection on owned Obelisks |
| `stonyobelisks:edit.share` | `allow` | Manage the private share list on owned Obelisks |
| `stonyobelisks:visibility.public` | `op 2` | Set an Obelisk to `Public` (global visibility) |
| `stonyobelisks:command.warp` | `op 2` | Warp anywhere via `/so warp <name>` |
| `stonyobelisks:command.menu` | `op 2` | Open the Obelisks GUI anywhere via `/so menu` |
| `stonyobelisks:bypass.cost` | `op 2` | Bypass XP level warp costs |
| `stonyobelisks:bypass.cooldown` | `op 2` | Bypass warp cooldown and Lodestar recharge cooldown (never the Link Plate anti-bounce delay) |
| `stonyobelisks:bypass.warmup` | `op 2` | Skip the stand-still warp warmup |
| `stonyobelisks:bypass.dimension` | `op 2` | Parent alias implying `bypass.cross_dimension` + `bypass.blacklist` |
| `stonyobelisks:bypass.cross_dimension` | `op 2` | Allow cross-dimension warps when disabled server-wide |
| `stonyobelisks:bypass.blacklist` | `op 2` | Ignore the dimension blacklist for warps and placement |
| `stonyobelisks:bypass.combat` | `op 2` | Bypass the combat-tag warp restriction |
| `stonyobelisks:bypass.monsters` | `op 2` | Bypass the nearby-hostile-mob warp restriction |
| `stonyobelisks:bypass.limit` | `op 2` | Parent alias implying `bypass.place_limit` + `bypass.plate_limit` + `bypass.share_limit` |
| `stonyobelisks:bypass.place_limit` | `op 2` | Bypass per-player and server-wide Obelisk caps |
| `stonyobelisks:bypass.plate_limit` | `op 2` | Bypass the per-player Link Plate cap |
| `stonyobelisks:bypass.share_limit` | `op 2` | Bypass the per-Obelisk share-list cap |
| `stonyobelisks:use.lodestar` | `allow` | Use Lodestars (checked together with `stonyobelisks:use`) |
| `stonyobelisks:use.gilded_eye` | `allow` | Use Gilded Eyes (checked together with `stonyobelisks:use`) |
| `stonyobelisks:use.recall_shard` | `allow` | Use Recall Shards (checked together with `stonyobelisks:use`) |
| `stonyobelisks:use.bound_pearl` | `allow` | Use Bound Pearls (checked together with `stonyobelisks:use`) |
| `stonyobelisks:use.obelisks` | `allow` | Open and travel via physical Obelisks (checked together with `stonyobelisks:use`) |
| `stonyobelisks:use.link_plates` | `allow` | Trigger Link Plates (checked together with `stonyobelisks:use`) |
| `stonyobelisks:manage` | `op 3` | Implies all 26 nodes above + `/so give`, `/so place`, manage/break any Obelisk |
| `stonyobelisks:admin` | `op 3` | Implies `manage` + `/so reload`, `/so rebuild` |

By default, survival players travel via physical Obelisks, Lodestars, Gilded Eyes, Recall Shards, Bound Pearls, and Link Plates rather than `/so warp` / `/so menu`, and cycle owned Obelisks between `Discoverable` and `Private`. Grant `stonyobelisks:command.warp`, `stonyobelisks:command.menu`, or `stonyobelisks:visibility.public` to relax those defaults. Deny a specific `stonyobelisks:use.*` node to remove just that item/block from a role while keeping the rest.

### Role tiers (rank benefits)

Numeric benefits — warp cooldown, warmup, XP cost multiplier, Lodestar cooldown, placement/share caps, and minimum spacing — can be overridden per role via `[tiers.<name>]` in `config.toml`. Each tier is unlocked by its permission node (`stonyobelisks:tier.<name>` by default, denied unless granted), and all matching tiers apply in ascending `priority` order: higher priority wins per field, and unset fields inherit the global values.

```toml
[tiers.vip]
priority = 10
cooldown_seconds = 2
xp_cost_multiplier = 0.5
lodestar_cooldown_seconds = 30
max_per_player = 25

[tiers.mvp]
priority = 20
cooldown_seconds = 0
xp_cost_multiplier = 0.0
max_per_player = 50
```

Grant `stonyobelisks:tier.vip` to a StonyPerms group or rank to activate it. Tier nodes register at boot, so restart after adding a brand-new tier name (`/so reload` hot-updates their numbers). The Link Plate anti-bounce delay (`link_plate_cooldown_seconds`) is a safety mechanism against ping-pong loops and is intentionally never bypassed by permissions or tiers.

## Known limitations

- **Bedrock client joins (upstream):** real Bedrock clients currently cannot join Pumpkin servers (upstream Pumpkin issue #3738 — NetherNet signaling requires TLS). Bedrock behavior is verified with a protocol-level bot and form renders.
- **Bedrock block interactions (upstream):** in this Pumpkin version, block interactions do not reach plugins on Bedrock — physical Obelisk taps, the manage form, Link Plate sneak-linking, and Bound Pearl binding are unavailable. What works on Bedrock: `/so menu`, `/so recipes`, the travel items' air-use, and pre-linked Link Plates (step-on warps work).
- **Bedrock argument suggestions:** Bedrock clients complete `/so` subcommands, but obelisk-name arguments (e.g. `/so warp <name>`) get no name completions — Pumpkin's plugin API cannot supply per-player suggestion lists to Bedrock's available-commands packet. Bedrock players use the native Forms (`/so menu`) or type names directly.

## Building & Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --target wasm32-wasip3 -p stonyobelisks-pumpkin
./scripts/smoke-test.sh
```

## License

Clean-room original implementation licensed under **Apache-2.0**. See [LICENSE](LICENSE).

*Unofficial Apache-2.0 plugin; not affiliated with PumpkinMC or Mojang.*

*Author: RestlessStone (ChaoniusMC fleet) — [github.com/andreisugu](https://github.com/andreisugu); Market developer name: RestlessStone.*
