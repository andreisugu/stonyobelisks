//! Core data structures for Waystones, Warp Plates, Travel Items, and Player Profiles.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, Result};

/// Current JSON storage schema version.
pub const SCHEMA_VERSION: u32 = 1;

const fn default_true() -> bool {
    true
}

/// Maximum length of a waystone or warp plate name.
pub const MAX_NAME_LEN: usize = 36;

/// Architectural monument material styles crafted by players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaystoneVariant {
    /// Carved stone brick obelisk.
    StoneBrick,
    /// Polished andesite obelisk.
    Andesite,
    /// Desert sandstone obelisk.
    Sandstone,
    /// Badlands red sandstone obelisk.
    RedSandstone,
    /// Overgrown mossy stone brick obelisk.
    Mossy,
    /// Deep slate obelisk.
    Deepslate,
    /// Crimson nether brick obelisk.
    NetherBrick,
    /// Polished blackstone obelisk.
    Blackstone,
    /// Ocean prismarine obelisk.
    Prismarine,
    /// Pillar quartz obelisk.
    Quartz,
    /// Waxed copper obelisk (never oxidizes).
    Copper,
    /// Carved tuff obelisk.
    Tuff,
}

impl WaystoneVariant {
    /// All supported variants in deterministic display order.
    pub const ALL: [Self; 12] = [
        Self::StoneBrick,
        Self::Andesite,
        Self::Sandstone,
        Self::RedSandstone,
        Self::Mossy,
        Self::Deepslate,
        Self::NetherBrick,
        Self::Blackstone,
        Self::Prismarine,
        Self::Quartz,
        Self::Copper,
        Self::Tuff,
    ];

    /// Stable machine key used in recipes, PDC tags, and commands.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::StoneBrick => "stone_brick",
            Self::Andesite => "andesite",
            Self::Sandstone => "sandstone",
            Self::RedSandstone => "red_sandstone",
            Self::Mossy => "mossy",
            Self::Deepslate => "deepslate",
            Self::NetherBrick => "nether_brick",
            Self::Blackstone => "blackstone",
            Self::Prismarine => "prismarine",
            Self::Quartz => "quartz",
            Self::Copper => "copper",
            Self::Tuff => "tuff",
        }
    }

    /// Human-friendly display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::StoneBrick => "Stone Brick Waystone",
            Self::Andesite => "Andesite Waystone",
            Self::Sandstone => "Sandstone Waystone",
            Self::RedSandstone => "Red Sandstone Waystone",
            Self::Mossy => "Mossy Waystone",
            Self::Deepslate => "Deepslate Waystone",
            Self::NetherBrick => "Nether Brick Waystone",
            Self::Blackstone => "Blackstone Waystone",
            Self::Prismarine => "Prismarine Waystone",
            Self::Quartz => "Quartz Waystone",
            Self::Copper => "Copper Waystone",
            Self::Tuff => "Tuff Waystone",
        }
    }

    /// Crafting base ingredient registry key (3x across the bottom row).
    #[must_use]
    pub const fn craft_ingredient(self) -> &'static str {
        match self {
            Self::StoneBrick => "minecraft:stone_bricks",
            Self::Andesite => "minecraft:andesite",
            Self::Sandstone => "minecraft:sandstone",
            Self::RedSandstone => "minecraft:red_sandstone",
            Self::Mossy => "minecraft:mossy_stone_bricks",
            Self::Deepslate => "minecraft:cobbled_deepslate",
            Self::NetherBrick => "minecraft:nether_bricks",
            Self::Blackstone => "minecraft:polished_blackstone_bricks",
            Self::Prismarine => "minecraft:prismarine_bricks",
            Self::Quartz => "minecraft:quartz_block",
            Self::Copper => "minecraft:copper_block",
            Self::Tuff => "minecraft:tuff",
        }
    }

    /// Vanilla block placed for the lower half of the 2-block carved monolith.
    #[must_use]
    pub const fn base_block(self) -> &'static str {
        match self {
            Self::StoneBrick => "minecraft:stone_bricks",
            Self::Andesite => "minecraft:polished_andesite",
            Self::Sandstone => "minecraft:cut_sandstone",
            Self::RedSandstone => "minecraft:cut_red_sandstone",
            Self::Mossy => "minecraft:mossy_cobblestone",
            Self::Deepslate => "minecraft:deepslate_bricks",
            Self::NetherBrick => "minecraft:nether_bricks",
            Self::Blackstone => "minecraft:polished_blackstone_bricks",
            Self::Prismarine => "minecraft:prismarine_bricks",
            Self::Quartz => "minecraft:quartz_pillar",
            Self::Copper => "minecraft:waxed_cut_copper",
            Self::Tuff => "minecraft:tuff_bricks",
        }
    }

    /// Vanilla chiseled/carved block placed for the upper crown of the 2-block monolith.
    #[must_use]
    pub const fn top_block(self) -> &'static str {
        match self {
            Self::StoneBrick => "minecraft:chiseled_stone_bricks",
            Self::Andesite => "minecraft:lodestone",
            Self::Sandstone => "minecraft:chiseled_sandstone",
            Self::RedSandstone => "minecraft:chiseled_red_sandstone",
            Self::Mossy => "minecraft:mossy_stone_bricks",
            Self::Deepslate => "minecraft:chiseled_deepslate",
            Self::NetherBrick => "minecraft:chiseled_nether_bricks",
            Self::Blackstone => "minecraft:chiseled_polished_blackstone",
            Self::Prismarine => "minecraft:dark_prismarine",
            Self::Quartz => "minecraft:chiseled_quartz_block",
            Self::Copper => "minecraft:waxed_chiseled_copper",
            Self::Tuff => "minecraft:chiseled_tuff_bricks",
        }
    }

    /// Item registry key used for the craftable Waystone item itself (shows the carved crown face).
    #[must_use]
    pub const fn item_material(self) -> &'static str {
        self.top_block()
    }
}

impl fmt::Display for WaystoneVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

impl FromStr for WaystoneVariant {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let norm = s.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "stone" | "stone_brick" | "stone_bricks" => Ok(Self::StoneBrick),
            "andesite" => Ok(Self::Andesite),
            "sand" | "sandstone" => Ok(Self::Sandstone),
            "red_sand" | "red_sandstone" => Ok(Self::RedSandstone),
            "mossy" | "mossy_stone" => Ok(Self::Mossy),
            "deepslate" => Ok(Self::Deepslate),
            "nether" | "nether_brick" | "nether_bricks" => Ok(Self::NetherBrick),
            "blackstone" => Ok(Self::Blackstone),
            "prismarine" => Ok(Self::Prismarine),
            "quartz" => Ok(Self::Quartz),
            "copper" => Ok(Self::Copper),
            "tuff" => Ok(Self::Tuff),
            _ => Err(Error::UnknownIdentifier {
                kind: "variant",
                value: s.to_owned(),
            }),
        }
    }
}

/// Pressure-plate material styles for craftable Warp Plates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpPlateVariant {
    /// Polished blackstone pressure plate.
    #[default]
    Blackstone,
    /// Stone pressure plate.
    Stone,
    /// Light weighted (gold) pressure plate.
    Gold,
    /// Heavy weighted (iron) pressure plate.
    Iron,
    /// Oak wooden pressure plate.
    Oak,
    /// Spruce wooden pressure plate.
    Spruce,
    /// Crimson wooden pressure plate.
    Crimson,
    /// Warped wooden pressure plate.
    Warped,
}

impl WarpPlateVariant {
    /// All supported Warp Plate variants in deterministic display order.
    pub const ALL: [Self; 8] = [
        Self::Blackstone,
        Self::Stone,
        Self::Gold,
        Self::Iron,
        Self::Oak,
        Self::Spruce,
        Self::Crimson,
        Self::Warped,
    ];

    /// Stable machine key used in recipes, PDC tags, and commands.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Blackstone => "blackstone",
            Self::Stone => "stone",
            Self::Gold => "gold",
            Self::Iron => "iron",
            Self::Oak => "oak",
            Self::Spruce => "spruce",
            Self::Crimson => "crimson",
            Self::Warped => "warped",
        }
    }

    /// Human-friendly display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Blackstone => "Blackstone Warp Plate",
            Self::Stone => "Stone Warp Plate",
            Self::Gold => "Gold Warp Plate",
            Self::Iron => "Iron Warp Plate",
            Self::Oak => "Oak Warp Plate",
            Self::Spruce => "Spruce Warp Plate",
            Self::Crimson => "Crimson Warp Plate",
            Self::Warped => "Warped Warp Plate",
        }
    }

    /// Vanilla pressure plate block and item registry key.
    #[must_use]
    pub const fn block_id(self) -> &'static str {
        match self {
            Self::Blackstone => "minecraft:polished_blackstone_pressure_plate",
            Self::Stone => "minecraft:stone_pressure_plate",
            Self::Gold => "minecraft:light_weighted_pressure_plate",
            Self::Iron => "minecraft:heavy_weighted_pressure_plate",
            Self::Oak => "minecraft:oak_pressure_plate",
            Self::Spruce => "minecraft:spruce_pressure_plate",
            Self::Crimson => "minecraft:crimson_pressure_plate",
            Self::Warped => "minecraft:warped_pressure_plate",
        }
    }

    /// Item registry key used for the craftable Warp Plate item itself.
    #[must_use]
    pub const fn item_material(self) -> &'static str {
        self.block_id()
    }

    /// Crafting base ingredient registry key (5x in the `" A " / "BEB" / "BBB"` pattern).
    #[must_use]
    pub const fn craft_ingredient(self) -> &'static str {
        match self {
            Self::Blackstone => "minecraft:polished_blackstone",
            Self::Stone => "minecraft:stone",
            Self::Gold => "minecraft:gold_ingot",
            Self::Iron => "minecraft:iron_ingot",
            Self::Oak => "minecraft:oak_planks",
            Self::Spruce => "minecraft:spruce_planks",
            Self::Crimson => "minecraft:crimson_planks",
            Self::Warped => "minecraft:warped_planks",
        }
    }
}

impl fmt::Display for WarpPlateVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

impl FromStr for WarpPlateVariant {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let norm = s.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "blackstone" | "polished_blackstone" => Ok(Self::Blackstone),
            "stone" => Ok(Self::Stone),
            "gold" | "light_weighted" => Ok(Self::Gold),
            "iron" | "heavy_weighted" => Ok(Self::Iron),
            "oak" => Ok(Self::Oak),
            "spruce" => Ok(Self::Spruce),
            "crimson" => Ok(Self::Crimson),
            "warped" => Ok(Self::Warped),
            _ => Err(Error::UnknownIdentifier {
                kind: "warp_plate_variant",
                value: s.to_owned(),
            }),
        }
    }
}

/// Who can see and warp to a Waystone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Visible only to players who have interacted with this waystone (plus owner & managers).
    #[default]
    Discoverable,
    /// Globally visible to every player on the server.
    Public,
    /// Visible only to the owner, explicitly shared players, and managers.
    Private,
}

impl Visibility {
    /// Cycles through the three visibility modes in UI toolbars.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Discoverable => Self::Public,
            Self::Public => Self::Private,
            Self::Private => Self::Discoverable,
        }
    }

    /// Lowercase key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discoverable => "discoverable",
            Self::Public => "public",
            Self::Private => "private",
        }
    }

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Discoverable => "Discoverable",
            Self::Public => "Public",
            Self::Private => "Private",
        }
    }
}

impl fmt::Display for Visibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Visibility {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "discoverable" | "discover" => Ok(Self::Discoverable),
            "public" | "global" => Ok(Self::Public),
            "private" => Ok(Self::Private),
            _ => Err(Error::UnknownIdentifier {
                kind: "visibility",
                value: s.to_owned(),
            }),
        }
    }
}

/// Integer block coordinate in a named world/dimension.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BlockCoord {
    /// World or dimension key (e.g. `world`, `minecraft:overworld`, `minecraft:the_nether`).
    pub world: String,
    /// Block X coordinate.
    pub x: i32,
    /// Block Y coordinate.
    pub y: i32,
    /// Block Z coordinate.
    pub z: i32,
}

impl BlockCoord {
    /// Constructs a normalized block coordinate.
    #[must_use]
    pub fn new(world: impl Into<String>, x: i32, y: i32, z: i32) -> Self {
        Self {
            world: world.into(),
            x,
            y,
            z,
        }
    }

    /// Coordinate one block directly above this block.
    #[must_use]
    pub fn above(&self) -> Self {
        Self {
            world: self.world.clone(),
            x: self.x,
            y: self.y + 1,
            z: self.z,
        }
    }

    /// Coordinate one block directly below this block.
    #[must_use]
    pub fn below(&self) -> Self {
        Self {
            world: self.world.clone(),
            x: self.x,
            y: self.y - 1,
            z: self.z,
        }
    }

    /// Horizontal Euclidean distance to another coordinate (same world only).
    #[must_use]
    pub fn horizontal_distance(&self, other: &Self) -> Option<f64> {
        if !self.world.eq_ignore_ascii_case(&other.world) {
            return None;
        }
        let dx = f64::from(self.x - other.x);
        let dz = f64::from(self.z - other.z);
        Some((dx * dx + dz * dz).sqrt())
    }
}

/// Block coordinate paired with landing yaw orientation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DimensionPos {
    /// Base block coordinate.
    pub coord: BlockCoord,
    /// Facing yaw in degrees when players arrive.
    pub yaw: f32,
}

impl DimensionPos {
    /// Creates a new `DimensionPos`.
    #[must_use]
    pub fn new(world: impl Into<String>, x: i32, y: i32, z: i32, yaw: f32) -> Self {
        Self {
            coord: BlockCoord::new(world, x, y, z),
            yaw,
        }
    }
}

/// A placed 2-block-tall Waystone monument in the world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Waystone {
    /// Unique stable identifier.
    pub id: Uuid,
    /// Display name shown in GUIs, commands, and floating nameplates.
    pub name: String,
    /// Architectural stone style.
    pub variant: WaystoneVariant,
    /// Base block location (`top` block occupies `coord.above()`).
    pub pos: DimensionPos,
    /// Item registry key rendered as this waystone's GUI icon (e.g. pedestal block underneath).
    pub icon_item: String,
    /// Owner UUID (`None` for console/server-placed public monuments).
    pub owner_uuid: Option<Uuid>,
    /// Cached owner username for tooltips.
    pub owner_name: String,
    /// Access visibility mode.
    pub visibility: Visibility,
    /// Whether non-owners and explosions are blocked from breaking this monument.
    pub protected: bool,
    /// Case-preserving player names allowed to see & use a `Private` waystone.
    #[serde(default)]
    pub shared_with: Vec<String>,
    /// Unix epoch seconds when created.
    pub created_at: i64,
    /// Whether this waystone displays its floating `TextDisplay` hologram (when enabled globally).
    #[serde(default = "default_true")]
    pub show_hologram: bool,
    /// UUID of the spawned `TextDisplay` nameplate entity, if active.
    #[serde(default)]
    pub nameplate_entity_uuid: Option<Uuid>,
    /// Total number of completed teleports to this waystone.
    #[serde(default)]
    pub uses: u64,
}

impl Waystone {
    /// Returns true if `coord` matches either the lower base block or upper crown block.
    #[must_use]
    pub fn occupies(&self, coord: &BlockCoord) -> bool {
        coord == &self.pos.coord || coord == &self.pos.coord.above()
    }
}

/// A step-on Warp Plate linked to a destination Waystone (or another Warp Plate).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpPlate {
    /// Unique identifier.
    pub id: Uuid,
    /// Label for this plate.
    pub name: String,
    /// Pressure plate material variant (defaults to `Blackstone` for legacy stores).
    #[serde(default)]
    pub variant: WarpPlateVariant,
    /// Plate block location.
    pub pos: DimensionPos,
    /// Owner UUID.
    pub owner_uuid: Option<Uuid>,
    /// Owner display name.
    pub owner_name: String,
    /// Linked target Waystone UUID (if paired).
    #[serde(default)]
    pub target_waystone: Option<Uuid>,
    /// Protection flag.
    pub protected: bool,
    /// Whether this plate displays its floating `TextDisplay` hologram (when enabled globally).
    #[serde(default = "default_true")]
    pub show_hologram: bool,
    /// UUID of the spawned `TextDisplay` nameplate entity, if active.
    #[serde(default)]
    pub nameplate_entity_uuid: Option<Uuid>,
    /// Unix epoch seconds when created.
    pub created_at: i64,
}

/// Per-player discovery, preference, and cooldown state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProfile {
    /// Player UUID.
    pub uuid: Uuid,
    /// Last seen username.
    pub username: String,
    /// Waystones discovered by interacting with them.
    #[serde(default)]
    pub discovered: Vec<Uuid>,
    /// Waystones hidden from this player's GUI list (still discovered).
    #[serde(default)]
    pub hidden: Vec<Uuid>,
    /// Waystones pinned to the top of this player's list.
    #[serde(default)]
    pub pinned: Vec<Uuid>,
    /// Optional explicit user ordering (IDs listed here sort in this exact order).
    #[serde(default)]
    pub custom_order: Vec<Uuid>,
    /// Most recently visited or activated waystone (used by Return Scrolls).
    #[serde(default)]
    pub last_waystone: Option<Uuid>,
    /// Unix epoch seconds of last completed warp.
    #[serde(default)]
    pub last_warp_at: i64,
    /// Unix epoch seconds until which the player's Warp Stone is on cooldown.
    #[serde(default)]
    pub warp_stone_cooldown_until: i64,
    /// Whether this player has already seen the one-time StonyWaystones recipe discovery hint.
    #[serde(default)]
    pub recipes_discovered: bool,
}

impl PlayerProfile {
    /// Creates an empty profile for a newly seen player.
    #[must_use]
    pub fn new(uuid: Uuid, username: impl Into<String>) -> Self {
        Self {
            uuid,
            username: username.into(),
            discovered: Vec::new(),
            hidden: Vec::new(),
            pinned: Vec::new(),
            custom_order: Vec::new(),
            last_waystone: None,
            last_warp_at: 0,
            warp_stone_cooldown_until: 0,
            recipes_discovered: false,
        }
    }
}

/// Special travel and monument items managed by StonyWaystones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TravelItemKind {
    /// Craftable Waystone monument item of a specific stone variant.
    Waystone(WaystoneVariant),
    /// Reusable stone that opens the Waystones GUI anywhere (on cooldown).
    WarpStone,
    /// Single-use scroll that opens the Waystones GUI anywhere (no XP cost).
    WarpScroll,
    /// Single-use scroll that warps directly to the player's last used Waystone.
    ReturnScroll,
    /// Single-use scroll that binds to a specific Waystone (sneak-right-click) and warps there.
    BoundScroll,
    /// Craftable pressure-plate warp pad that teleports anyone who steps on it to a linked Waystone.
    WarpPlate(WarpPlateVariant),
}

impl TravelItemKind {
    /// Machine identifier stored in item PDC `stonywaystones:kind`.
    #[must_use]
    pub const fn pdc_kind(self) -> &'static str {
        match self {
            Self::Waystone(_) => "waystone",
            Self::WarpStone => "warp_stone",
            Self::WarpScroll => "warp_scroll",
            Self::ReturnScroll => "return_scroll",
            Self::BoundScroll => "bound_scroll",
            Self::WarpPlate(_) => "warp_plate",
        }
    }

    /// Parses a CLI item type (`waystone`, `warp_stone`, `warp_scroll`, `return_scroll`, `bound_scroll`, `warp_plate`).
    pub fn parse_cli(item: &str, variant: Option<&str>) -> Result<Self> {
        match item.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "waystone" | "stone" => {
                let v = match variant {
                    Some(raw) if !raw.trim().is_empty() => raw.parse::<WaystoneVariant>()?,
                    _ => WaystoneVariant::StoneBrick,
                };
                Ok(Self::Waystone(v))
            }
            "warp_stone" | "warpstone" => Ok(Self::WarpStone),
            "warp_scroll" | "warpscroll" => Ok(Self::WarpScroll),
            "return_scroll" | "returnscroll" => Ok(Self::ReturnScroll),
            "bound_scroll" | "boundscroll" => Ok(Self::BoundScroll),
            "warp_plate" | "warpplate" => {
                let v = match variant {
                    Some(raw) if !raw.trim().is_empty() => raw.parse::<WarpPlateVariant>()?,
                    _ => WarpPlateVariant::Blackstone,
                };
                Ok(Self::WarpPlate(v))
            }
            other => Err(Error::UnknownIdentifier {
                kind: "item",
                value: other.to_owned(),
            }),
        }
    }
}

/// Complete serialized database snapshot written atomically to `waystones.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreSnapshot {
    /// Schema format version (`SCHEMA_VERSION`).
    pub schema_version: u32,
    /// Monotonic revision incremented on every mutation.
    pub revision: u64,
    /// Monotonic counter for auto-generated Waystone names (prevents collisions after breaking).
    #[serde(default)]
    pub next_auto_index: u64,
    /// Placed waystones keyed by UUID string for stable JSON diffs.
    #[serde(default)]
    pub waystones: BTreeMap<Uuid, Waystone>,
    /// Placed warp plates keyed by UUID.
    #[serde(default)]
    pub warp_plates: BTreeMap<Uuid, WarpPlate>,
    /// Player discovery/preference profiles keyed by UUID.
    #[serde(default)]
    pub players: BTreeMap<Uuid, PlayerProfile>,
}

impl Default for StoreSnapshot {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            revision: 0,
            next_auto_index: 0,
            waystones: BTreeMap::new(),
            warp_plates: BTreeMap::new(),
            players: BTreeMap::new(),
        }
    }
}

/// Validates and trims a Waystone or Warp Plate display name.
pub fn sanitize_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidName("name cannot be empty".to_owned()));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(Error::InvalidName(format!(
            "name must be at most {MAX_NAME_LEN} characters"
        )));
    }
    if trimmed.chars().any(|c| c.is_control() || c == '§') {
        return Err(Error::InvalidName(
            "name cannot contain control or section formatting characters".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}
