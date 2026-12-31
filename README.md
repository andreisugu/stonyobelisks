<p align="center">
  <img src="docs/storefront/icon.png" alt="StonyWaystones" width="128" />
</p>

# StonyWaystones

**Clean-room craftable Waystones, Warp Stones, Travel Scrolls, and Warp Plates for [PumpkinMC](https://pumpkinmc.org/).**

Built as a pure-Rust `wasm32-wasip3` WASM component with zero external dependencies, zero network access, zero resource pack requirement, instant same-dimension warps, steal-proof Chest GUIs for Java Edition, native Forms for Bedrock Edition, floating `TextDisplay` nameplates, and seamless StonyPerms / Pumpkin permission integration.

## Crafting Recipes

<p align="center">
  <img src="docs/storefront/recipes/waystones-variants.gif" alt="12 Waystone Variants Crafting Recipes" width="48%" />
  <img src="docs/storefront/recipes/warp-plates-variants.gif" alt="8 Warp Plate Variants Crafting Recipes" width="48%" />
</p>

<p align="center">
  <img src="docs/storefront/recipes/travel-items.png" alt="Warp Stone and Travel Scrolls Crafting Recipes" width="96%" />
</p>

![Recipe Book Variants](docs/storefront/screenshots/02-recipe-book-variants.png)

## Features

- **12 Craftable Architectural Waystone Variants:** Stone Brick, Andesite, Sandstone, Red Sandstone, Mossy, Deepslate, Nether Brick, Blackstone, Prismarine, Quartz, Copper, and Tuff — each forming a 2-block-tall monument with an optional floating `TextDisplay` nameplate.
- **Anvil Renaming & Pedestal Icons:** Rename a Waystone item in an Anvil before placing to name it immediately, and place it atop any decorative block to automatically use that block as its GUI icon.
- **Discovery, Visibility & Private Sharing:**
  - `Discoverable` (default) — players must visit and interact with a Waystone once before it appears in their list.
  - `Public` — globally visible to everyone.
  - `Private` — visible only to the owner, explicitly shared players, and managers.
- **Break & Explosion Protection:** Protected Waystones and Warp Plates resist non-owner breaking and Creeper/TNT/Wither explosions.
- **Survival Travel Items:**
  - **Warp Stone** — reusable amethyst stone that opens your Waystones anywhere on a native item cooldown.
  - **Warp Scroll** — single-use scroll to warp anywhere at zero XP cost.
  - **Return Scroll** — single-use scroll back to your last used Waystone.
  - **Bound Scroll** — sneak + right-click a Waystone to bind; right-click anywhere later to warp directly.
  - **Warp Plate (8 variants)** — placeable pressure plate (`blackstone`, `stone`, `gold`, `iron`, `oak`, `spruce`, `crimson`, `warped`) with a floating `TextDisplay` hologram (`→ <Waystone>` or `Unlinked`). Sneak + right-click to link to any Waystone; step on it to warp automatically.
- **Toggleable Floating Holograms:** Toggle Waystone and Warp Plate holograms globally (`general.display_nameplates` / `general.display_warp_plate_nameplates` in `config.toml`), per-monument/per-plate in the Chest GUI (`glow_ink_sac` / `ink_sac` in slot `34`), in the Bedrock `CustomForm`, or via `/sws hologram "<name>" <on|off>`.
- **Dual Native UI:**
  - **Java Edition:** Paginated steal-proof 4-row Chest GUI (left-click to warp, right-click to pin, drag any inventory item onto a slot/icon button to customize the icon, bottom toolbar for visibility, protection, native Sign Editor rename/sharing, and hologram toggle), plus `/sws recipes` interactive 3×3 recipe viewer.
  - **Bedrock Edition:** Native `SimpleForm` destination picker (with Warp Plate hologram toggle), `CustomForm` Waystone editor (including custom GUI icon), `SimpleForm` recipe viewer, and automatic crafting component reconciliation.
- **One-Time Recipe Discovery:** Picking up core crafting ingredients (`lodestone`, `amethyst_shard`, `ender_eye`, `ender_pearl`) triggers a one-time chime and message pointing players to `/sws recipes`, and all shaped recipes enable `show_notification(true)` in the recipe book.
- **Cross-Dimension Travel & Survival Balance:** Configurable distance-scaled and cross-dimension XP costs, cooldowns, stand-still warmup (cancelled on move/damage), combat-tag checks, nearby hostile mob checks, per-player & server placement caps, minimum spacing, dimension blacklists, and **ridden vehicle teleportation** (horses, boats, camels).

## Commands (`/waystones`, `/sws`, `/waystone`, `/stonywaystones`)

| Command | Description |
| :--- | :--- |
| `/sws help [1\|2]` | Show paginated command help |
| `/sws recipes` | Browse all 24 crafting recipes in an interactive Chest GUI / Bedrock Form |
| `/sws menu` | Open the Waystones Chest GUI / Bedrock Form |
| `/sws list [page]` | List visible Waystones in chat |
| `/sws warp <name>` | Teleport to a visible Waystone |
| `/sws pin <name>` | Pin/unpin a Waystone to the top of your list |
| `/sws hide\|unhide <name>` | Hide or restore a Waystone in your GUI |
| `/sws forget <name>` | Forget a discovered Waystone |
| `/sws reorder <name> <up\|down\|top>` | Customize your personal Waystone order |
| `/sws rename "<waystone>" "<new-name>"` | Rename a Waystone you own |
| `/sws icon "<waystone>" [item\|reset]` | Set or reset a Waystone's GUI icon (or drag any item onto it in the GUI!) |
| `/sws visibility "<waystone>" <discoverable\|public\|private>` | Change Waystone visibility |
| `/sws protect "<waystone>" <on\|off>` | Toggle break & explosion protection |
| `/sws hologram "<name>" <on\|off>` | Show or hide a Waystone or Warp Plate floating hologram |
| `/sws share "<waystone>" <add\|remove\|list> [player]` | Manage private share list |
| `/sws remove <name>` | Dismantle a Waystone cleanly |
| `/sws info` | Display version, storage counts, and active settings |
| `/sws give <player> <item> [variant] [amount]` | Give Waystones, Warp Stones, Scrolls, or Warp Plates (`stonywaystones:manage`) |
| `/sws place "<name>" [variant]` | Place a Waystone at your feet (`stonywaystones:manage`) |
| `/sws rebuild` | Recreate all Waystone monuments & nameplates from storage (`stonywaystones:admin`) |
| `/sws reload` | Hot-reload `config.toml` and sync nameplates (`stonywaystones:admin`) |

## Permissions & Standalone `[policy]`

On **standalone PumpkinMC servers** (without a permissions plugin), configure defaults and non-OP managers directly under `[policy]` in `config.toml` and run `/sws reload`:

- `allow_command_warp = false`, `allow_command_menu = false`, `allow_public_visibility = false`
- `allow_edit_visibility = true`, `allow_edit_protection = true`, `allow_edit_share = true`
- `managers = ["YourAdminName"]` (case-insensitive usernames granted Manager privileges without `/op`)

With **StonyPerms** (or Pumpkin's built-in permissions), all **15** nodes auto-discover and take their initial defaults from `[policy]`:

| Node | Default | Description |
| :--- | :--- | :--- |
| `stonywaystones:use` | `allow` | Physical Waystones, Warp Stones, Scrolls, Warp Plates, and personal `/sws` commands (`help`, `info`, `list`, `pin`, `hide`, `unhide`, `forget`, `reorder`, `rename`, `remove`) |
| `stonywaystones:place` | `allow` | Place craftable Waystones and Warp Plates |
| `stonywaystones:edit.visibility` | `allow` | Change owned Waystone visibility (`Discoverable` ↔ `Private`) |
| `stonywaystones:edit.protection` | `allow` | Toggle break & explosion protection on owned Waystones |
| `stonywaystones:edit.share` | `allow` | Manage the private share list on owned Waystones |
| `stonywaystones:visibility.public` | `op 2` | Set a Waystone to `Public` (global visibility) |
| `stonywaystones:command.warp` | `op 2` | Warp anywhere via `/sws warp <name>` |
| `stonywaystones:command.menu` | `op 2` | Open the Waystones GUI anywhere via `/sws menu` |
| `stonywaystones:bypass.cost` | `op 2` | Bypass XP level warp costs |
| `stonywaystones:bypass.cooldown` | `op 2` | Bypass warp cooldowns and warmups |
| `stonywaystones:bypass.dimension` | `op 2` | Bypass cross-dimension rules and dimension blacklists |
| `stonywaystones:bypass.combat` | `op 2` | Bypass combat-tag and nearby-monster checks |
| `stonywaystones:bypass.limit` | `op 2` | Bypass per-player and server-wide placement limits |
| `stonywaystones:manage` | `op 3` | Implies all 13 nodes above + `/sws give`, `/sws place`, manage/break any Waystone |
| `stonywaystones:admin` | `op 3` | Implies `manage` + `/sws reload`, `/sws rebuild` |

By default, survival players travel via physical Waystones, Warp Stones, Scrolls, and Warp Plates rather than `/sws warp` / `/sws menu`, and cycle owned Waystones between `Discoverable` and `Private`. Grant `stonywaystones:command.warp`, `stonywaystones:command.menu`, or `stonywaystones:visibility.public` to relax those defaults.

## Known limitations

- **Bedrock argument suggestions:** Bedrock clients complete `/sws` subcommands, but waystone-name arguments (e.g. `/sws warp <name>`) get no name completions — Pumpkin's plugin API cannot supply per-player suggestion lists to Bedrock's available-commands packet. Bedrock players use the native Forms (`/sws menu`) or type names directly.

## Building & Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --target wasm32-wasip3 -p stonywaystones-pumpkin
./scripts/smoke-test.sh
```

## License

Clean-room original implementation licensed under **Apache-2.0**. See [LICENSE](LICENSE).
