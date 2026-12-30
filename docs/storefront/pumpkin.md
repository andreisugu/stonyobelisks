**StonyWaystones** brings survival-friendly, craftable fast travel to **[PumpkinMC](https://pumpkinmc.org/)**. Carve solid 2-block stone monuments, rename them in an Anvil or Sign Editor, step onto linked Warp Plates, and hop across your world with **no resource pack**, **no dependency plugin**, and **instant same-dimension warps** (no loading screen).

## Highlights

- **12 Craftable Waystone Styles:** Stone Brick, Andesite, Sandstone, Red Sandstone, Mossy, Deepslate, Nether Brick, Blackstone, Prismarine, Quartz, Waxed Copper, and Tuff, all stacked into one vanilla-style Recipe Book group.
- **8 Craftable Warp Plate Styles:** Blackstone, Stone, Gold, Iron, Oak, Spruce, Crimson, and Warped pressure plates that teleport anyone who steps on them to a linked Waystone.
- **Survival Travel Items:** Craft a reusable **Warp Stone** (native item cooldown), single-use **Warp Scrolls** and **Return Scrolls**, or **Bound Scrolls** (sneak + right-click a Waystone to bind).
- **In-Game Recipe Guide & Discovery:** Picking up key ingredients (Lodestone, Amethyst Shard, Eye of Ender, or Ender Pearl) notifies players once, and `/waystones recipes` (`/sws recipes`) opens an interactive visual crafting viewer on both Java and Bedrock.
- **Native Java & Bedrock UI:** Steal-proof 4-row Chest GUI on Java (left-click to warp, right-click to pin, drag any inventory item onto a slot to change its icon, native Sign Editor for renaming and sharing) and native Forms on Bedrock (including Waystone management, custom icons, and Warp Plate hologram toggles).
- **Pedestal Icons & Toggleable Holograms:** Place a Waystone on any decorative block to pick up its GUI icon automatically, and toggle floating `TextDisplay` nameplates globally in `config.toml` or per-Waystone and per-Warp-Plate right from the GUI.
- **Privacy, Protection & Survival Balance:** `Discoverable` (visit first), `Public`, or `Private` (with player sharing), break and Creeper/TNT explosion protection, configurable XP costs, cooldowns, stand-still warmups, combat/monster checks, placement limits, dimension blacklists, and same-dimension mount travel (horses, boats, camels).

## Crafting Recipes

![12 Waystone Variants](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/waystones-variants.gif)
![8 Warp Plate Variants](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/warp-plates-variants.gif)

![Warp Stone and Travel Scrolls](https://raw.githubusercontent.com/andreisugu/stonywaystones/main/docs/storefront/recipes/travel-items.png)

## How It Works

1. **Discover & Craft:** Run `/waystones recipes` (or `/sws recipes`) any time to inspect all 24 crafting patterns in-game, or craft directly from the vanilla Crafting Table Recipe Book (Building, Redstone, and Misc tabs).
2. **Place & Activate:** Place a Waystone on any block (optionally rename the item in an Anvil first, or place it atop a decorative block to set its GUI icon). Right-click either block to discover it and open the travel menu.
3. **Customize Your Waystone:** Use the bottom toolbar in the Chest GUI (or the Bedrock Manage Form) to swap icons by dragging an item onto a slot, cycle visibility, toggle break protection, rename or share via the native Sign Editor, and toggle the floating hologram.
4. **Link Warp Plates:** Place any Warp Plate and **sneak + right-click** it to pick a destination Waystone or toggle its hologram. Anyone with access to the destination can step on the plate to warp.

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
| `/waystones info` | `stonywaystones:use` | Show plugin version, Waystone/Warp Plate counts, and active settings |
| `/waystones list [page]` | `stonywaystones:use` | List all Waystones visible to you with coordinates |
| `/waystones pin <waystone>` | `stonywaystones:use` | Pin or unpin a Waystone to the top of your list |
| `/waystones hide <waystone>` | `stonywaystones:use` | Hide a Waystone from your GUI without forgetting it |
| `/waystones unhide <waystone>` | `stonywaystones:use` | Restore a hidden Waystone to your GUI |
| `/waystones forget <waystone>` | `stonywaystones:use` | Forget a discovered Waystone |
| `/waystones reorder "<waystone>" <up/down/top>` | `stonywaystones:use` | Reorder a Waystone in your personal list |
| `/waystones menu` | `stonywaystones:command.menu` | Open the Waystones Chest GUI or Bedrock Form anywhere |
| `/waystones warp <waystone>` | `stonywaystones:command.warp` | Teleport directly to a visible Waystone |

### Owner Management

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/waystones rename "<waystone>" <new-name>` | `stonywaystones:use` *(owner/manager)* | Rename a Waystone you own and update its hologram |
| `/waystones icon "<waystone>" [hand/reset/<item>]` | `stonywaystones:use` *(owner/manager)* | Change or reset a Waystone's GUI icon |
| `/waystones visibility "<waystone>" <discoverable/public/private>` | `stonywaystones:edit.visibility` *(+ `visibility.public` for `public`)* | Change who can see and warp to your Waystone |
| `/waystones protect "<waystone>" <on/off>` | `stonywaystones:edit.protection` | Toggle break and explosion protection |
| `/waystones hologram "<name>" <on/off>` | `stonywaystones:use` *(owner/manager)* | Show or hide a Waystone or Warp Plate floating hologram |
| `/waystones share "<waystone>" <add/remove/list> [player]` | `stonywaystones:edit.share` | Manage who can access a `Private` Waystone |
| `/waystones remove <waystone>` | `stonywaystones:use` *(owner/manager)* | Dismantle an owned Waystone cleanly |

### Staff & Admin

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/waystones give <player> <item> [variant] [amount]` | `stonywaystones:manage` | Give Waystones, Warp Plates, Warp Stones, or Scrolls |
| `/waystones place "<name>" [variant]` | `stonywaystones:manage` | Place a Waystone monument directly at your feet |
| `/waystones rebuild` | `stonywaystones:admin` | Rebuild all Waystone monuments, Warp Plates, and holograms |
| `/waystones reload` | `stonywaystones:admin` | Hot-reload `config.toml` and sync holograms live |

## Permissions & Standalone Config

**No permissions plugin required:** Out of the box, `[policy]` in `config.toml` controls whether non-OP players can use `/waystones warp`, `/waystones menu`, `Public` visibility, or edit visibility/protection/sharing, and lets you list non-OP `managers = ["YourName"]`.

If you run a permissions plugin (such as StonyPerms), all **15** nodes register automatically with defaults seeded from `[policy]`:

- **Player defaults (`allow`):** `stonywaystones:use`, `stonywaystones:place` *(placing crafted Waystones & Warp Plates)*, `stonywaystones:edit.visibility`, `stonywaystones:edit.protection`, `stonywaystones:edit.share`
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
