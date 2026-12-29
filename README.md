# StonyWaystones

**Clean-room craftable Waystones, Warp Stones, Travel Scrolls, and Warp Plates for [PumpkinMC](https://pumpkinmc.org/).**

Built as a pure-Rust `wasm32-wasip3` WASM component with zero external dependencies, zero resource pack requirement, steal-proof Chest GUIs for Java Edition, native Forms for Bedrock Edition, floating `TextDisplay` nameplates, and seamless StonyPerms / Pumpkin permission integration.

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
  - **Warp Plate** — placeable pressure plate linked (sneak + right-click) to any Waystone; step on it to warp automatically.
- **Dual Native UI:**
  - **Java Edition:** Paginated steal-proof 4-row Chest GUI (left-click to warp, right-click to pin, bottom toolbar for visibility, protection, private chat rename, and private chat player sharing).
  - **Bedrock Edition:** Native `SimpleForm` destination picker and `CustomForm` Waystone editor.
- **Cross-Dimension Travel & Survival Balance:** Configurable distance-scaled and cross-dimension XP costs, cooldowns, stand-still warmup (cancelled on move/damage), combat-tag checks, nearby hostile mob checks, per-player & server placement caps, minimum spacing, dimension blacklists, and **ridden vehicle teleportation** (horses, boats, camels).

## Commands (`/waystones`, `/ws`, `/stonywaystones`)

| Command | Description |
| :--- | :--- |
| `/ws help [1\|2]` | Show paginated command help |
| `/ws menu` | Open the Waystones Chest GUI / Bedrock Form |
| `/ws list [page]` | List visible Waystones in chat |
| `/ws warp <name>` | Teleport to a visible Waystone |
| `/ws pin <name>` | Pin/unpin a Waystone to the top of your list |
| `/ws hide\|unhide <name>` | Hide or restore a Waystone in your GUI |
| `/ws forget <name>` | Forget a discovered Waystone |
| `/ws reorder <name> <up\|down\|top>` | Customize your personal Waystone order |
| `/ws rename "<waystone>" "<new-name>"` | Rename a Waystone you own |
| `/ws visibility "<waystone>" <discoverable\|public\|private>` | Change Waystone visibility |
| `/ws protect "<waystone>" <on\|off>` | Toggle break & explosion protection |
| `/ws share "<waystone>" <add\|remove\|list> [player]` | Manage private share list |
| `/ws remove <name>` | Dismantle a Waystone cleanly |
| `/ws info` | Display version, storage counts, and active settings |
| `/ws give <player> <item> [variant] [amount]` | Give Waystones, Warp Stones, Scrolls, or Warp Plates (`stonywaystones:manage`) |
| `/ws place "<name>" [variant]` | Place a Waystone at your feet (`stonywaystones:manage`) |
| `/ws rebuild` | Recreate all Waystone monuments & nameplates from storage (`stonywaystones:admin`) |
| `/ws reload` | Hot-reload `config.toml` and sync nameplates (`stonywaystones:admin`) |

## Permissions

Works with Pumpkin's built-in permissions and auto-discovers in **StonyPerms**:

- `stonywaystones:use` *(default: allow)* — use Waystones, travel items, and `/ws` travel commands
- `stonywaystones:place` *(default: allow)* — place Waystones and Warp Plates
- `stonywaystones:manage` *(default: op 3)* — manager override (see/edit/break all Waystones, `/ws give`, `/ws place`, implies all bypasses)
- `stonywaystones:admin` *(default: op 3)* — full admin (`/ws reload`, `/ws rebuild`, implies `manage`)
- `stonywaystones:bypass.cost` | `bypass.cooldown` | `bypass.dimension` | `bypass.combat` | `bypass.limit` *(default: op 2)*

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
