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
    /// Stone brick obelisk.
    #[serde(alias = "andesite")]
    StoneBrick,
    /// Overgrown mossy ruins obelisk.
    Mossy,
    /// Deep slate obelisk.
    Deepslate,
    /// Trial chambers tuff obelisk.
    Tuff,
    /// Waxed copper obelisk.
    Copper,
    /// Waxed oxidized copper obelisk.
    OxidizedCopper,
    /// Desert sandstone obelisk.
    Sandstone,
    /// Badlands red sandstone obelisk.
    RedSandstone,
    /// Pale Garden resin obelisk.
    Resin,
    /// Ocean monument prismarine obelisk.
    Prismarine,
    /// Mangrove/adobe mud brick obelisk.
    MudBrick,
    /// Ice Caves frost obelisk.
    Frost,
    /// Ice Caves / geode calcite obelisk.
    Calcite,
    /// Sulfur Caves cinnabar obelisk.
    Cinnabar,
    /// Sulfur Caves sulfur obelisk.
    Sulfur,
    /// Nether quartz obelisk.
    Quartz,
    /// Bastion blackstone obelisk.
    Blackstone,
    /// Nether fortress obelisk.
    NetherBrick,
    /// Soul Sand Valley soulshale obelisk.
    Soulshale,
    /// End city obelisk.
    End,
}

impl WaystoneVariant {
    /// All supported variants in deterministic display order.
    pub const ALL: [Self; 20] = [
        Self::StoneBrick,
        Self::Mossy,
        Self::Deepslate,
        Self::Tuff,
        Self::Copper,
        Self::OxidizedCopper,
        Self::Sandstone,
        Self::RedSandstone,
        Self::Resin,
        Self::Prismarine,
        Self::MudBrick,
        Self::Frost,
        Self::Calcite,
        Self::Cinnabar,
        Self::Sulfur,
        Self::Quartz,
        Self::Blackstone,
        Self::NetherBrick,
        Self::Soulshale,
        Self::End,
    ];

    /// Stable machine key used in recipes, PDC tags, and commands.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::StoneBrick => "stone_brick",
            Self::Mossy => "mossy",
            Self::Deepslate => "deepslate",
            Self::Tuff => "tuff",
            Self::Copper => "copper",
            Self::OxidizedCopper => "oxidized_copper",
            Self::Sandstone => "sandstone",
            Self::RedSandstone => "red_sandstone",
            Self::Resin => "resin",
            Self::Prismarine => "prismarine",
            Self::MudBrick => "mud_brick",
            Self::Frost => "frost",
            Self::Calcite => "calcite",
            Self::Cinnabar => "cinnabar",
            Self::Sulfur => "sulfur",
            Self::Quartz => "quartz",
            Self::Blackstone => "blackstone",
            Self::NetherBrick => "nether_brick",
            Self::Soulshale => "soulshale",
            Self::End => "end",
        }
    }

    /// Human-friendly display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::StoneBrick => "Stone Brick Obelisk",
            Self::Mossy => "Mossy Ruins Obelisk",
            Self::Deepslate => "Deepslate Obelisk",
            Self::Tuff => "Tuff Obelisk",
            Self::Copper => "Copper Obelisk",
            Self::OxidizedCopper => "Oxidized Copper Obelisk",
            Self::Sandstone => "Sandstone Obelisk",
            Self::RedSandstone => "Red Sandstone Obelisk",
            Self::Resin => "Resin Obelisk",
            Self::Prismarine => "Ocean Obelisk",
            Self::MudBrick => "Mud Brick Obelisk",
            Self::Frost => "Frost Obelisk",
            Self::Calcite => "Calcite Obelisk",
            Self::Cinnabar => "Cinnabar Obelisk",
            Self::Sulfur => "Sulfur Obelisk",
            Self::Quartz => "Quartz Obelisk",
            Self::Blackstone => "Blackstone Obelisk",
            Self::NetherBrick => "Nether Brick Obelisk",
            Self::Soulshale => "Soulshale Obelisk",
            Self::End => "End Obelisk",
        }
    }

    /// Vanilla block placed for the lower half of the 2-block full-block obelisk.
    #[must_use]
    pub const fn base_block(self) -> &'static str {
        match self {
            Self::StoneBrick => "minecraft:stone_bricks",
            Self::Mossy => "minecraft:mossy_cobblestone",
            Self::Deepslate => "minecraft:deepslate_bricks",
            Self::Tuff => "minecraft:tuff_bricks",
            Self::Copper => "minecraft:waxed_cut_copper",
            Self::OxidizedCopper => "minecraft:waxed_oxidized_cut_copper",
            Self::Sandstone => "minecraft:cut_sandstone",
            Self::RedSandstone => "minecraft:cut_red_sandstone",
            Self::Resin => "minecraft:resin_bricks",
            Self::Prismarine => "minecraft:prismarine_bricks",
            Self::MudBrick => "minecraft:packed_mud",
            Self::Frost => "minecraft:packed_ice_bricks",
            Self::Calcite => "minecraft:polished_calcite_bricks",
            Self::Cinnabar => "minecraft:cinnabar_bricks",
            Self::Sulfur => "minecraft:sulfur_bricks",
            Self::Quartz => "minecraft:quartz_pillar",
            Self::Blackstone => "minecraft:polished_blackstone_bricks",
            Self::NetherBrick => "minecraft:nether_bricks",
            Self::Soulshale => "minecraft:polished_basalt",
            Self::End => "minecraft:end_stone_bricks",
        }
    }

    /// Vanilla full-block cap placed on top of the obelisk (also its inventory icon).
    #[must_use]
    pub const fn top_block(self) -> &'static str {
        match self {
            Self::StoneBrick => "minecraft:chiseled_stone_bricks",
            Self::Mossy => "minecraft:mossy_stone_bricks",
            Self::Deepslate => "minecraft:chiseled_deepslate",
            Self::Tuff => "minecraft:chiseled_tuff_bricks",
            Self::Copper => "minecraft:waxed_chiseled_copper",
            Self::OxidizedCopper => "minecraft:waxed_oxidized_chiseled_copper",
            Self::Sandstone => "minecraft:chiseled_sandstone",
            Self::RedSandstone => "minecraft:chiseled_red_sandstone",
            Self::Resin => "minecraft:chiseled_resin_bricks",
            Self::Prismarine => "minecraft:dark_prismarine",
            Self::MudBrick => "minecraft:mud_bricks",
            Self::Frost => "minecraft:chiseled_packed_ice",
            Self::Calcite => "minecraft:calcite_pillar",
            Self::Cinnabar => "minecraft:chiseled_cinnabar",
            Self::Sulfur => "minecraft:chiseled_sulfur",
            Self::Quartz => "minecraft:chiseled_quartz_block",
            Self::Blackstone => "minecraft:chiseled_polished_blackstone",
            Self::NetherBrick => "minecraft:chiseled_nether_bricks",
            Self::Soulshale => "minecraft:chiseled_soulshale",
            Self::End => "minecraft:purpur_pillar",
        }
    }

    /// Item registry key used for the craftable obelisk item itself (shows the carved top face).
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
            "stone" | "stone_brick" | "stone_bricks" | "andesite" => Ok(Self::StoneBrick),
            "mossy" | "mossy_stone" | "mossy_ruins" => Ok(Self::Mossy),
            "deepslate" => Ok(Self::Deepslate),
            "tuff" => Ok(Self::Tuff),
            "copper" => Ok(Self::Copper),
            "oxidized" | "oxidized_copper" => Ok(Self::OxidizedCopper),
            "sand" | "sandstone" => Ok(Self::Sandstone),
            "red_sand" | "red_sandstone" => Ok(Self::RedSandstone),
            "resin" => Ok(Self::Resin),
            "prismarine" | "ocean" => Ok(Self::Prismarine),
            "mud" | "mud_brick" | "mud_bricks" => Ok(Self::MudBrick),
            "frost" | "packed_ice" | "ice" => Ok(Self::Frost),
            "calcite" => Ok(Self::Calcite),
            "cinnabar" => Ok(Self::Cinnabar),
            "sulfur" => Ok(Self::Sulfur),
            "quartz" => Ok(Self::Quartz),
            "blackstone" => Ok(Self::Blackstone),
            "nether" | "nether_brick" | "nether_bricks" => Ok(Self::NetherBrick),
            "soulshale" | "soul_shale" => Ok(Self::Soulshale),
            "end" | "end_stone" | "end_stone_brick" => Ok(Self::End),
            _ => Err(Error::UnknownIdentifier {
                kind: "variant",
                value: s.to_owned(),
            }),
        }
    }
}

/// Pressure-plate material styles for craftable Link Plates.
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
    /// Birch wooden pressure plate.
    Birch,
    /// Jungle wooden pressure plate.
    Jungle,
    /// Acacia wooden pressure plate.
    Acacia,
    /// Dark oak wooden pressure plate.
    DarkOak,
    /// Mangrove wooden pressure plate.
    Mangrove,
    /// Cherry wooden pressure plate.
    Cherry,
    /// Pale oak wooden pressure plate.
    PaleOak,
    /// Poplar wooden pressure plate.
    Poplar,
    /// Bamboo mosaic pressure plate.
    Bamboo,
    /// Crimson wooden pressure plate.
    Crimson,
    /// Warped wooden pressure plate.
    Warped,
}

impl WarpPlateVariant {
    /// All supported Link Plate variants in deterministic display order.
    pub const ALL: [Self; 17] = [
        Self::Stone,
        Self::Blackstone,
        Self::Iron,
        Self::Gold,
        Self::Oak,
        Self::Spruce,
        Self::Birch,
        Self::Jungle,
        Self::Acacia,
        Self::DarkOak,
        Self::Mangrove,
        Self::Cherry,
        Self::PaleOak,
        Self::Poplar,
        Self::Bamboo,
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
            Self::Birch => "birch",
            Self::Jungle => "jungle",
            Self::Acacia => "acacia",
            Self::DarkOak => "dark_oak",
            Self::Mangrove => "mangrove",
            Self::Cherry => "cherry",
            Self::PaleOak => "pale_oak",
            Self::Poplar => "poplar",
            Self::Bamboo => "bamboo",
            Self::Crimson => "crimson",
            Self::Warped => "warped",
        }
    }

    /// Human-friendly display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Blackstone => "Blackstone Link Plate",
            Self::Stone => "Stone Link Plate",
            Self::Gold => "Gold Link Plate",
            Self::Iron => "Iron Link Plate",
            Self::Oak => "Oak Link Plate",
            Self::Spruce => "Spruce Link Plate",
            Self::Birch => "Birch Link Plate",
            Self::Jungle => "Jungle Link Plate",
            Self::Acacia => "Acacia Link Plate",
            Self::DarkOak => "Dark Oak Link Plate",
            Self::Mangrove => "Mangrove Link Plate",
            Self::Cherry => "Cherry Link Plate",
            Self::PaleOak => "Pale Oak Link Plate",
            Self::Poplar => "Poplar Link Plate",
            Self::Bamboo => "Bamboo Link Plate",
            Self::Crimson => "Crimson Link Plate",
            Self::Warped => "Warped Link Plate",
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
            Self::Birch => "minecraft:birch_pressure_plate",
            Self::Jungle => "minecraft:jungle_pressure_plate",
            Self::Acacia => "minecraft:acacia_pressure_plate",
            Self::DarkOak => "minecraft:dark_oak_pressure_plate",
            Self::Mangrove => "minecraft:mangrove_pressure_plate",
            Self::Cherry => "minecraft:cherry_pressure_plate",
            Self::PaleOak => "minecraft:pale_oak_pressure_plate",
            Self::Poplar => "minecraft:poplar_pressure_plate",
            Self::Bamboo => "minecraft:bamboo_pressure_plate",
            Self::Crimson => "minecraft:crimson_pressure_plate",
            Self::Warped => "minecraft:warped_pressure_plate",
        }
    }

    /// Item registry key used for the craftable Link Plate item itself.
    #[must_use]
    pub const fn item_material(self) -> &'static str {
        self.block_id()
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
            "birch" => Ok(Self::Birch),
            "jungle" => Ok(Self::Jungle),
            "acacia" => Ok(Self::Acacia),
            "dark_oak" | "darkoak" => Ok(Self::DarkOak),
            "mangrove" => Ok(Self::Mangrove),
            "cherry" => Ok(Self::Cherry),
            "pale_oak" | "paleoak" => Ok(Self::PaleOak),
            "poplar" => Ok(Self::Poplar),
            "bamboo" => Ok(Self::Bamboo),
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
    /// Placement or arrival yaw in degrees. Waystones use the placer's look yaw to pick the arrival side.
    pub yaw: f32,
}

/// Horizontal offsets around a Waystone in clockwise order, starting due north (`z - 1`).
const LANDING_RING: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// Returns the eight horizontal landing offsets around a Waystone ordered for the placer's yaw.
///
/// Minecraft yaw `0°` looks south, `90°` west, `180°` north, and `-90°`/`270°` east. The placer
/// stood on the side opposite their look direction, so yaw `180°` (looking north) starts with
/// `(0, 1)` — the south side of the Waystone. Remaining offsets fan out toward adjacent sides.
#[must_use]
pub fn landing_offsets_for_yaw(yaw: f32) -> [(i32, i32); 8] {
    let yaw = if yaw.is_finite() { yaw } else { 0.0 };
    let sector = (((yaw.rem_euclid(360.0) + 22.5) / 45.0).floor() as isize).rem_euclid(8) as usize;
    const DELTAS: [isize; 8] = [0, 1, -1, 2, -2, 3, -3, 4];
    let mut offsets = [(0, 0); 8];
    for (slot, delta) in DELTAS.into_iter().enumerate() {
        let index = (sector as isize + delta).rem_euclid(8) as usize;
        offsets[slot] = LANDING_RING[index];
    }
    offsets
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
    /// Craftable obelisk monument item of a specific block variant.
    Waystone(WaystoneVariant),
    /// Reusable Lodestar that opens the Obelisks GUI anywhere (on cooldown).
    WarpStone,
    /// Single-use Gilded Eye that opens the Obelisks GUI anywhere (no XP cost).
    WarpScroll,
    /// Single-use Recall Shard that warps directly to the player's last used Obelisk.
    ReturnScroll,
    /// Single-use Bound Pearl that binds to a specific Obelisk (sneak-right-click) and warps there.
    BoundScroll,
    /// Craftable pressure-plate Link Plate that teleports anyone who steps on it to a linked Obelisk.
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

    /// Human-friendly item label used in player-facing messages and recipe UI.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Waystone(_) => "Obelisk",
            Self::WarpStone => "Lodestar",
            Self::WarpScroll => "Gilded Eye",
            Self::ReturnScroll => "Recall Shard",
            Self::BoundScroll => "Bound Pearl",
            Self::WarpPlate(_) => "Link Plate",
        }
    }

    /// Parses a CLI item type (`waystone`/`obelisk`, `lodestar`/`warp_stone`,
    /// `gilded_eye`/`warp_scroll`, `recall_shard`/`return_scroll`,
    /// `bound_pearl`/`bound_scroll`, `link_plate`/`warp_plate`).
    pub fn parse_cli(item: &str, variant: Option<&str>) -> Result<Self> {
        match item.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "waystone" | "obelisk" | "stone" => {
                let v = match variant {
                    Some(raw) if !raw.trim().is_empty() => raw.parse::<WaystoneVariant>()?,
                    _ => WaystoneVariant::StoneBrick,
                };
                Ok(Self::Waystone(v))
            }
            "warp_stone" | "warpstone" | "lodestar" => Ok(Self::WarpStone),
            "warp_scroll" | "warpscroll" | "gilded_eye" | "gilded" => Ok(Self::WarpScroll),
            "return_scroll" | "returnscroll" | "recall_shard" | "recall" => Ok(Self::ReturnScroll),
            "bound_scroll" | "boundscroll" | "bound_pearl" | "bound" => Ok(Self::BoundScroll),
            "warp_plate" | "warpplate" | "link_plate" | "linkplate" => {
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

#[cfg(test)]
mod tests {
    use super::landing_offsets_for_yaw;

    fn assert_all_offsets_present(offsets: [(i32, i32); 8]) {
        let mut sorted = offsets.to_vec();
        sorted.sort_unstable();
        let mut expected = vec![
            (0, 1),
            (1, 0),
            (0, -1),
            (-1, 0),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ];
        expected.sort_unstable();
        assert_eq!(sorted, expected);
    }

    #[test]
    fn landing_side_is_opposite_the_placer_look_direction() {
        // Looking north (yaw 180) means the placer stood south (+z) of the Waystone.
        assert_eq!(landing_offsets_for_yaw(180.0)[0], (0, 1));
        // Looking south (yaw 0) means the placer stood north (-z).
        assert_eq!(landing_offsets_for_yaw(0.0)[0], (0, -1));
        // Looking west (yaw 90) means the placer stood east (+x).
        assert_eq!(landing_offsets_for_yaw(90.0)[0], (1, 0));
        // Looking east (yaw -90 / 270) means the placer stood west (-x).
        assert_eq!(landing_offsets_for_yaw(-90.0)[0], (-1, 0));
        assert_eq!(landing_offsets_for_yaw(270.0)[0], (-1, 0));
    }

    #[test]
    fn landing_offsets_handle_diagonals_wrapping_and_non_finite_yaw() {
        assert_eq!(landing_offsets_for_yaw(45.0)[0], (1, -1));
        assert_eq!(landing_offsets_for_yaw(135.0)[0], (1, 1));
        assert_eq!(landing_offsets_for_yaw(225.0)[0], (-1, 1));
        assert_eq!(landing_offsets_for_yaw(315.0)[0], (-1, -1));
        // Equivalent angles wrap cleanly.
        assert_eq!(landing_offsets_for_yaw(540.0)[0], (0, 1));
        assert_eq!(landing_offsets_for_yaw(-180.0)[0], (0, 1));
        assert_eq!(landing_offsets_for_yaw(f32::NAN)[0], (0, -1));
        for yaw in [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
            assert_all_offsets_present(landing_offsets_for_yaw(yaw));
        }
    }

    #[test]
    fn obelisk_variants_have_unique_keys_and_vanilla_icons() {
        use super::WaystoneVariant;
        use std::collections::HashSet;

        assert_eq!(WaystoneVariant::ALL.len(), 20);
        let mut keys = HashSet::new();
        let mut base_blocks = HashSet::new();
        let mut top_blocks = HashSet::new();
        for variant in WaystoneVariant::ALL {
            assert!(
                keys.insert(variant.key()),
                "duplicate key {}",
                variant.key()
            );
            assert!(
                base_blocks.insert(variant.base_block()),
                "duplicate base block {}",
                variant.base_block()
            );
            assert!(
                top_blocks.insert(variant.top_block()),
                "duplicate top block {}",
                variant.top_block()
            );
            assert!(variant.display_name().ends_with(" Obelisk"));
        }
    }

    #[test]
    fn link_plate_variants_cover_all_17_vanilla_plates() {
        use super::WarpPlateVariant;
        use std::collections::HashSet;

        assert_eq!(WarpPlateVariant::ALL.len(), 17);
        let mut keys = HashSet::new();
        let plates: HashSet<&str> = WarpPlateVariant::ALL
            .into_iter()
            .map(|variant| {
                assert!(
                    keys.insert(variant.key()),
                    "duplicate key {}",
                    variant.key()
                );
                assert!(variant.display_name().ends_with(" Link Plate"));
                variant.block_id()
            })
            .collect();
        assert_eq!(plates.len(), 17);
    }

    #[test]
    fn legacy_andesite_variant_migrates_to_stone_brick() {
        use super::WaystoneVariant;
        use std::str::FromStr;

        assert_eq!(
            WaystoneVariant::from_str("andesite").expect("legacy parse"),
            WaystoneVariant::StoneBrick
        );
        let parsed: WaystoneVariant =
            serde_json::from_str("\"andesite\"").expect("legacy deserialize");
        assert_eq!(parsed, WaystoneVariant::StoneBrick);
    }
}
