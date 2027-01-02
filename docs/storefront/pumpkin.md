**StonyObelisks** brings survival-friendly, craftable fast travel to **[PumpkinMC](https://pumpkinmc.org/)**. Carve solid 2-block full-block Obelisk monuments, rename them in an Anvil or Sign Editor, step onto Link Plates, and travel anywhere with **no resource pack** and **no dependency plugin** — same-dimension warps are instant (no loading screen), and cross-dimension warps are supported with a configurable XP cost.

## Highlights

- **20 Craftable Themed Obelisk Styles:** Stone Brick, Mossy Ruins, Deepslate, Tuff, Copper, Oxidized Copper, Sandstone, Red Sandstone, Resin, Ocean, Mud Brick, Frost, Calcite, Cinnabar, Sulfur, Quartz, Blackstone, Nether Brick, Soulshale, and End — all full-block monuments with unique chiseled/pillar top icons, stacked into one vanilla-style Recipe Book group.
- **17 Craftable Link Plate Styles:** every vanilla pressure plate — Stone, Blackstone, Iron, Gold, Oak, Spruce, Birch, Jungle, Acacia, Dark Oak, Mangrove, Cherry, Pale Oak, Poplar, Bamboo, Crimson, and Warped — teleports anyone who steps on it to a linked Obelisk.
- **Survival Travel Items:** Craft a reusable **Lodestar** (`compass`, native item cooldown), single-use **Gilded Eye** (`ender_eye`, 0 XP list opener), **Recall Shard** (`amethyst_shard`, returns to last-used Obelisk, yields 2), or **Bound Pearl** (`ender_pearl`, sneak + right-click an Obelisk to bind, yields 2).
- **In-Game Recipe Guide & Discovery:** Picking up key ingredients (Lodestone, Amethyst Shard, Eye of Ender, Ender Pearl, or Obsidian) notifies players once, and `/obelisks recipes` (`/so recipes`) opens an interactive visual crafting viewer — Chest GUI on Java, native Form on Bedrock.
- **Native Java & Bedrock UI:** Item-safe paginated 4-row Chest GUI on Java (left-click to warp, right-click to pin, drag any inventory item onto a slot to change its icon, native Sign Editor for renaming and sharing). On Bedrock, `/obelisks menu` and `/obelisks recipes` open native Forms (destination picker with pin mode, distance and XP labels, recipe browser) — see the platform notes below for current Bedrock interaction limits.
- **Pedestal Icons & Toggleable Holograms:** Place an Obelisk on any decorative block to pick up its GUI icon automatically, and toggle floating `TextDisplay` nameplates globally in `config.toml` or per-Obelisk and per-Link-Plate right from the GUI.
- **Placement-Side Arrival:** Looking north when placing lands you on the south side of the Obelisk — you always arrive on the side you stood on, facing the monument.
- **Privacy, Protection & Survival Balance:** `Discoverable` (visit first), `Public`, or `Private` (with player sharing), break and Creeper/TNT explosion protection, configurable XP costs, cooldowns, stand-still warmups, combat/monster checks, placement limits, dimension blacklists, and same-dimension mount travel (horses, boats, camels).

## Crafting Recipes

| Obelisk recipes (20 variants) | Link Plate recipes (17 variants) |
| --- | --- |
| ![20 Obelisk Variants](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/recipes/obelisks-variants.gif) | ![17 Link Plate Variants](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/recipes/link-plates-variants.gif) |

![Lodestar, Gilded Eye, Recall Shard, and Bound Pearl](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/recipes/activators.png)

## In-game Screenshots

![An Obelisk monument beside a player build](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/obelisk-in-build.png)

![Obelisk variant monuments](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/obelisk-variants-1.png)

![More Obelisk variant monuments](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/obelisk-variants-2.png)

![Link Plate variants](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/link-plates-1.png)

| Warp screen | Recipe viewer |
| --- | --- |
| ![Destination GUI with warp tooltip](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/warp-screen.png) | ![Recipe viewer: Obelisks](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/recipes-obelisks.png) |

| Recipe viewer | Recipe viewer |
| --- | --- |
| ![Recipe viewer: Lodestar](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/recipes-lodestar.png) | ![Recipe viewer: Gilded Eye](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/recipes-gilded-eye.png) |

| Recipe viewer | Recipe viewer |
| --- | --- |
| ![Recipe viewer: Recall Shard](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/recipes-recall-shard.png) | ![Recipe viewer: Bound Pearl](https://raw.githubusercontent.com/andreisugu/stonyobelisks/main/docs/storefront/screenshots/recipes-bound-pearl.png) |

## How It Works

1. **Discover & Craft:** Run `/obelisks recipes` (or `/so recipes`) any time to inspect all 41 crafting patterns in-game, or craft directly from the vanilla Crafting Table Recipe Book (Building, Redstone, and Misc tabs).
2. **Place & Activate:** Place an Obelisk on any block (optionally rename the item in an Anvil first, or place it atop a decorative block to set its GUI icon). Right-click either block to discover it and open the travel menu.
3. **Customize Your Obelisk:** Use the bottom toolbar in the Java Chest GUI to swap icons by dragging an item onto a slot, cycle visibility, toggle break protection, rename or share via the native Sign Editor, and toggle the floating hologram. On Bedrock, use the `/obelisks icon`, `/obelisks visibility`, and `/obelisks hologram` commands.
4. **Link Plates:** Place any Link Plate and **sneak + right-click** it to pick a destination Obelisk or toggle its hologram. Anyone with access to the destination can step on the plate to warp.

## Quick Start

1. Requires **PumpkinMC `0.3.1+26.4.1-26.70` or newer** (Plugin API `0.2.0`, `wasm32-wasip3`). Download `stonyobelisks_pumpkin-<version>.wasm` from the **Download / Versions** tab and place it in your server's `plugins/` folder. When upgrading, delete the previous version's file first — Pumpkin loads every file in `plugins/` (the installed filename itself is free; the plugin identifies itself from its component metadata).
2. *(Recommended for headless servers)* Pre-approve its two sandboxed data-folder permissions in `pumpkin.toml`:

```toml
[plugins.overrides."stonyobelisks"]
allowed_permissions = ["fs.read.data", "fs.write.data"]
```

3. Start Pumpkin once to generate `plugins/data/stonyobelisks/config.toml`. Edit settings any time and run `/obelisks reload` (or `/so reload`) to apply changes live (only recipe toggles require a restart).

## Commands

Root command: **`/obelisks`** (aliases: **`/so`**, **`/obelisk`**, **`/stonyobelisks`**, all with full Brigadier tab-completion). Wrap multi-word names in quotes when followed by another argument (for example, `"Spawn Plaza"`).

### Player Commands

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/obelisks` | `stonyobelisks:use` | Show command help (Page 1) |
| `/obelisks help [1/2]` | `stonyobelisks:use` | View paginated player and owner/admin help |
| `/obelisks recipes` | `stonyobelisks:use` | Open the interactive in-game crafting recipe viewer |
| `/obelisks info` | `stonyobelisks:use` | Show plugin version, Obelisk/Link Plate counts, and active settings |
| `/obelisks list [page]` | `stonyobelisks:use` | List all Obelisks visible to you with coordinates |
| `/obelisks pin <obelisk>` | `stonyobelisks:use` | Pin or unpin an Obelisk to the top of your list |
| `/obelisks hide <obelisk>` | `stonyobelisks:use` | Hide an Obelisk from your GUI without forgetting it |
| `/obelisks unhide <obelisk>` | `stonyobelisks:use` | Restore a hidden Obelisk to your GUI |
| `/obelisks forget <obelisk>` | `stonyobelisks:use` | Forget a discovered Obelisk |
| `/obelisks reorder "<obelisk>" <up/down/top>` | `stonyobelisks:use` | Reorder an Obelisk in your personal list |
| `/obelisks menu` | `stonyobelisks:command.menu` | Open the Obelisks Chest GUI or Bedrock Form anywhere |
| `/obelisks warp <obelisk>` | `stonyobelisks:command.warp` | Teleport directly to a visible Obelisk |

### Owner Management

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/obelisks rename "<obelisk>" <new-name>` | `stonyobelisks:use` *(owner/manager)* | Rename an Obelisk you own and update its hologram |
| `/obelisks icon "<obelisk>" [hand/reset/<item>]` | `stonyobelisks:use` *(owner/manager)* | Change or reset an Obelisk's GUI icon |
| `/obelisks visibility "<obelisk>" <discoverable/public/private>` | `stonyobelisks:edit.visibility` *(+ `visibility.public` for `public`)* | Change who can see and warp to your Obelisk |
| `/obelisks protect "<obelisk>" <on/off>` | `stonyobelisks:edit.protection` | Toggle break and explosion protection |
| `/obelisks hologram "<name>" <on/off>` | `stonyobelisks:use` *(owner/manager)* | Show or hide an Obelisk or Link Plate floating hologram |
| `/obelisks share "<obelisk>" <add/remove/list> [player]` | `stonyobelisks:edit.share` | Manage who can access a `Private` Obelisk |
| `/obelisks remove <obelisk>` | `stonyobelisks:use` *(owner/manager)* | Dismantle an owned Obelisk cleanly |

### Staff & Admin

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/obelisks give <player> <item> [variant] [amount]` | `stonyobelisks:manage` | Give Obelisks, Link Plates, Lodestars, Gilded Eyes, Recall Shards, or Bound Pearls |
| `/obelisks place "<name>" [variant]` | `stonyobelisks:manage` | Place an Obelisk monument directly at your feet |
| `/obelisks rebuild` | `stonyobelisks:admin` | Rebuild all Obelisk monuments, Link Plates, and holograms |
| `/obelisks reload` | `stonyobelisks:admin` | Hot-reload `config.toml` and sync holograms live |

## Permissions & Standalone Config

**No permissions plugin required:** Out of the box, `[policy]` in `config.toml` controls whether non-OP players can use `/obelisks warp`, `/obelisks menu`, `Public` visibility, or edit visibility/protection/sharing, and lets you list non-OP `managers = ["YourName"]`.

If you run a permissions plugin (such as StonyPerms), all **28** static nodes register automatically (plus one per configured role tier) with defaults seeded from `[policy]`:

- **Player defaults (`allow`):** `stonyobelisks:use`, `stonyobelisks:place` *(placing crafted Obelisks & Link Plates)*, `stonyobelisks:edit.visibility`, `stonyobelisks:edit.protection`, `stonyobelisks:edit.share`, and per-item `stonyobelisks:use.lodestar` / `use.gilded_eye` / `use.recall_shard` / `use.bound_pearl` / `use.obelisks` / `use.link_plates` *(deny one to remove just that item from a role)*
- **Staff & VIP toggles (`op 2`):** `stonyobelisks:visibility.public`, `stonyobelisks:command.warp`, `stonyobelisks:command.menu`, `stonyobelisks:bypass.cost` *(free XP)*, `stonyobelisks:bypass.cooldown` *(skip warp & Lodestar cooldowns)*, `stonyobelisks:bypass.warmup` *(skip stand-still warmup)*, `stonyobelisks:bypass.dimension` *(alias for the two below)*, `stonyobelisks:bypass.cross_dimension`, `stonyobelisks:bypass.blacklist`, `stonyobelisks:bypass.combat` *(combat tag)*, `stonyobelisks:bypass.monsters` *(nearby mobs)*, `stonyobelisks:bypass.limit` *(alias for the three below)*, `stonyobelisks:bypass.place_limit`, `stonyobelisks:bypass.plate_limit`, `stonyobelisks:bypass.share_limit`
- **Admin hierarchy (`op 3`):** `stonyobelisks:manage` *(implies all 26 nodes above + full management)*, `stonyobelisks:admin` *(implies `manage` + `rebuild` and `reload`)*
- **Role tiers (rank benefits):** `[tiers.<name>]` sections in `config.toml` override numeric benefits (cooldowns, warmup, XP cost multiplier, caps, spacing) for players holding `stonyobelisks:tier.<name>` — e.g. a VIP rank with half XP costs and a 2s cooldown. Tier nodes are denied by default; grant them per group/rank. The Link Plate anti-bounce delay is a safety mechanism and is never bypassed by permissions or tiers.

## Privacy, Sandbox & Good to Know

- **Zero network access & zero telemetry:** Licensed under [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) and compiled to `wasm32-wasip3`. Requests **only** `fs.read.data` and `fs.write.data` (strictly inside `plugins/data/stonyobelisks/` for `config.toml` and `obelisks.json`), with no outbound HTTP requests, no analytics, and no external downloads.
- **Current PumpkinMC platform notes:**
  - Ridden mounts travel with you on same-dimension warps; on cross-dimension warps, mounts stay safely behind in the previous dimension because PumpkinMC does not support cross-world non-player entity teleports yet.
  - Bedrock today: real Bedrock clients cannot join Pumpkin servers yet (upstream Pumpkin issue #3738 — NetherNet signaling requires TLS), so Bedrock behavior is verified with a protocol-level bot. In this Pumpkin version, block interactions do not reach plugins on Bedrock: physical Obelisk taps, the manage form, Link Plate sneak-linking, and Bound Pearl binding are unavailable. What works on Bedrock: `/obelisks menu`, `/obelisks recipes`, the travel items' air-use, and pre-linked Link Plates (step-on warps work).
  - Because PumpkinMC's dynamic recipe registry stores base item IDs without custom components, vanilla Recipe Book previews show the base block name until crafted (full custom names, lore, glint, and variant tags apply automatically on craft). Use `/obelisks recipes` in-game to browse every recipe with full custom names and tooltips.

## Community & Support

- **Source & Issues:** [github.com/andreisugu/stonyobelisks](https://github.com/andreisugu/stonyobelisks)
- **Discord:** [discord.gg/hMpK3QpXKn](https://discord.gg/hMpK3QpXKn)

*Unofficial Apache-2.0 plugin; not affiliated with PumpkinMC or Mojang.*
