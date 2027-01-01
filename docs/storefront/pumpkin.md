**StonyWaystones** brings survival-friendly, craftable fast travel to **[PumpkinMC](https://pumpkinmc.org/)**. Carve solid 2-block full-block Obelisk monuments, rename them in an Anvil or Sign Editor, step onto linked Link Plates, and hop across your world with **no resource pack**, **no dependency plugin**, and **instant same-dimension warps** (no loading screen).

## Highlights

- **20 Craftable Themed Obelisk Styles:** Stone Brick, Mossy Ruins, Deepslate, Tuff, Copper, Oxidized Copper, Sandstone, Red Sandstone, Resin, Ocean, Mud Brick, Frost, Calcite, Cinnabar, Sulfur, Quartz, Blackstone, Nether Brick, Soulshale, and End — all full-block monuments with unique chiseled/pillar top icons, stacked into one vanilla-style Recipe Book group.
- **17 Craftable Link Plate Styles:** every vanilla pressure plate — Stone, Blackstone, Iron, Gold, Oak, Spruce, Birch, Jungle, Acacia, Dark Oak, Mangrove, Cherry, Pale Oak, Poplar, Bamboo, Crimson, and Warped — teleports anyone who steps on it to a linked Obelisk.
- **Survival Travel Items:** Craft a reusable **Lodestar** (`compass`, native item cooldown), single-use **Gilded Eye** (`ender_eye`, 0 XP list opener), **Recall Shard** (`amethyst_shard`, returns to last-used Obelisk, yields 2), or **Bound Pearl** (`ender_pearl`, sneak + right-click an Obelisk to bind, yields 2).
- **In-Game Recipe Guide & Discovery:** Picking up key ingredients (Lodestone, Amethyst Shard, Eye of Ender, Ender Pearl, or Obsidian) notifies players once, and `/waystones recipes` (`/sws recipes`) opens an interactive visual crafting viewer on both Java and Bedrock.
- **Native Java & Bedrock UI:** Steal-proof 4-row Chest GUI on Java (left-click to warp, right-click to pin, drag any inventory item onto a slot to change its icon, native Sign Editor for renaming and sharing) and native Forms on Bedrock (including Obelisk management, custom icons, and Link Plate hologram toggles).
- **Pedestal Icons & Toggleable Holograms:** Place an Obelisk on any decorative block to pick up its GUI icon automatically, and toggle floating `TextDisplay` nameplates globally in `config.toml` or per-Obelisk and per-Link-Plate right from the GUI.
- **Placement-Side Arrival:** Looking north when placing lands you on the south side of the Obelisk — you always arrive on the side you stood on, facing the monument.
- **Privacy, Protection & Survival Balance:** `Discoverable` (visit first), `Public`, or `Private` (with player sharing), break and Creeper/TNT explosion protection, configurable XP costs, cooldowns, stand-still warmups, combat/monster checks, placement limits, dimension blacklists, and same-dimension mount travel (horses, boats, camels).

## Crafting Recipes

![20 Obelisk Variants](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/waystones-variants.gif)
![17 Link Plate Variants](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/warp-plates-variants.gif)

![Lodestar, Gilded Eye, Recall Shard, and Bound Pearl](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/travel-items.png)

## How It Works

1. **Discover & Craft:** Run `/waystones recipes` (or `/sws recipes`) any time to inspect all 41 crafting patterns in-game, or craft directly from the vanilla Crafting Table Recipe Book (Building, Redstone, and Misc tabs).
2. **Place & Activate:** Place an Obelisk on any block (optionally rename the item in an Anvil first, or place it atop a decorative block to set its GUI icon). Right-click either block to discover it and open the travel menu.
3. **Customize Your Obelisk:** Use the bottom toolbar in the Chest GUI (or the Bedrock Manage Form) to swap icons by dragging an item onto a slot, cycle visibility, toggle break protection, rename or share via the native Sign Editor, and toggle the floating hologram.
4. **Link Plates:** Place any Link Plate and **sneak + right-click** it to pick a destination Obelisk or toggle its hologram. Anyone with access to the destination can step on the plate to warp.

## Quick Start

1. Requires **PumpkinMC `0.3.1+26.4.1-26.70` or newer** (Plugin API `0.2.0`, `wasm32-wasip3`). Download `stonywaystones_pumpkin.wasm` from the **Download / Versions** tab and place it in your server's `plugins/` folder.
2. *(Recommended for headless servers)* Pre-approve its two sandboxed data-folder permissions in `pumpkin.toml`:

```toml
[plugins.overrides."stonywaystones"]
allowed_permissions = ["fs.read.data", "fs.write.data"]
```

3. Start Pumpkin once to generate `plugins/data/stonywaystones/config.toml`. Edit settings any time and run `/waystones reload` (or `/sws reload`) to apply changes live (only recipe toggles require a restart).

## Commands

Root command: **`/waystones`** (aliases: **`/sws`**, **`/waystone`**, **`/stonywaystones`**, all with full Brigadier tab-completion). Wrap multi-word names in quotes when followed by another argument (for example, `"Spawn Plaza"`).

### Player Commands

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/waystones` | `stonywaystones:use` | Show command help (Page 1) |
| `/waystones help [1/2]` | `stonywaystones:use` | View paginated player and owner/admin help |
| `/waystones recipes` | `stonywaystones:use` | Open the interactive in-game crafting recipe viewer |
| `/waystones info` | `stonywaystones:use` | Show plugin version, Obelisk/Link Plate counts, and active settings |
| `/waystones list [page]` | `stonywaystones:use` | List all Obelisks visible to you with coordinates |
| `/waystones pin <obelisk>` | `stonywaystones:use` | Pin or unpin an Obelisk to the top of your list |
| `/waystones hide <obelisk>` | `stonywaystones:use` | Hide an Obelisk from your GUI without forgetting it |
| `/waystones unhide <obelisk>` | `stonywaystones:use` | Restore a hidden Obelisk to your GUI |
| `/waystones forget <obelisk>` | `stonywaystones:use` | Forget a discovered Obelisk |
| `/waystones reorder "<obelisk>" <up/down/top>` | `stonywaystones:use` | Reorder an Obelisk in your personal list |
| `/waystones menu` | `stonywaystones:command.menu` | Open the Obelisks Chest GUI or Bedrock Form anywhere |
| `/waystones warp <obelisk>` | `stonywaystones:command.warp` | Teleport directly to a visible Obelisk |

### Owner Management

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/waystones rename "<obelisk>" <new-name>` | `stonywaystones:use` *(owner/manager)* | Rename an Obelisk you own and update its hologram |
| `/waystones icon "<obelisk>" [hand/reset/<item>]` | `stonywaystones:use` *(owner/manager)* | Change or reset an Obelisk's GUI icon |
| `/waystones visibility "<obelisk>" <discoverable/public/private>` | `stonywaystones:edit.visibility` *(+ `visibility.public` for `public`)* | Change who can see and warp to your Obelisk |
| `/waystones protect "<obelisk>" <on/off>` | `stonywaystones:edit.protection` | Toggle break and explosion protection |
| `/waystones hologram "<name>" <on/off>` | `stonywaystones:use` *(owner/manager)* | Show or hide an Obelisk or Link Plate floating hologram |
| `/waystones share "<obelisk>" <add/remove/list> [player]` | `stonywaystones:edit.share` | Manage who can access a `Private` Obelisk |
| `/waystones remove <obelisk>` | `stonywaystones:use` *(owner/manager)* | Dismantle an owned Obelisk cleanly |

### Staff & Admin

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/waystones give <player> <item> [variant] [amount]` | `stonywaystones:manage` | Give Obelisks, Link Plates, Lodestars, Gilded Eyes, Recall Shards, or Bound Pearls |
| `/waystones place "<name>" [variant]` | `stonywaystones:manage` | Place an Obelisk monument directly at your feet |
| `/waystones rebuild` | `stonywaystones:admin` | Rebuild all Obelisk monuments, Link Plates, and holograms |
| `/waystones reload` | `stonywaystones:admin` | Hot-reload `config.toml` and sync holograms live |

## Permissions & Standalone Config

**No permissions plugin required:** Out of the box, `[policy]` in `config.toml` controls whether non-OP players can use `/waystones warp`, `/waystones menu`, `Public` visibility, or edit visibility/protection/sharing, and lets you list non-OP `managers = ["YourName"]`.

If you run a permissions plugin (such as StonyPerms), all **15** nodes register automatically with defaults seeded from `[policy]`:

- **Player defaults (`allow`):** `stonywaystones:use`, `stonywaystones:place` *(placing crafted Obelisks & Link Plates)*, `stonywaystones:edit.visibility`, `stonywaystones:edit.protection`, `stonywaystones:edit.share`
- **Staff & VIP toggles (`op 2`):** `stonywaystones:visibility.public`, `stonywaystones:command.warp`, `stonywaystones:command.menu`, `stonywaystones:bypass.cost` *(free XP)*, `stonywaystones:bypass.cooldown` *(skip cooldowns/warmups)*, `stonywaystones:bypass.dimension` *(skip cross-dim & blacklists)*, `stonywaystones:bypass.combat` *(skip combat/mob checks)*, `stonywaystones:bypass.limit` *(skip placement caps)*
- **Admin hierarchy (`op 3`):** `stonywaystones:manage` *(implies all 13 nodes above + full management)*, `stonywaystones:admin` *(implies `manage` + `rebuild` and `reload`)*

## Privacy, Sandbox & Good to Know

- **Zero network access & zero telemetry:** Licensed under [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) and compiled to `wasm32-wasip3`. Requests **only** `fs.read.data` and `fs.write.data` (strictly inside `plugins/data/stonywaystones/` for `config.toml` and `waystones.json`), with no outbound HTTP requests, no analytics, and no external downloads.
- **Current PumpkinMC platform notes:**
  - Ridden mounts travel with you on same-dimension warps; on cross-dimension warps, mounts stay safely behind in the previous dimension because PumpkinMC does not support cross-world non-player entity teleports yet.
  - Because PumpkinMC's dynamic recipe registry stores base item IDs without custom components, vanilla Recipe Book previews show the base block name until crafted (full custom names, lore, glint, and variant tags apply automatically on craft). Use `/waystones recipes` in-game to browse every recipe with full custom names and tooltips.

## Community & Support

- **Source & Issues:** [github.com/andreisugu/stonywaystones](https://github.com/andreisugu/stonywaystones)
- **Discord:** [discord.gg/hMpK3QpXKn](https://discord.gg/hMpK3QpXKn)

*Unofficial Apache-2.0 plugin; not affiliated with PumpkinMC or Mojang.*
