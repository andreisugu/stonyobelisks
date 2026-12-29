//! TOML configuration loading, validation, and self-documenting defaults.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::Visibility;

/// Top-level StonyWaystones plugin configuration (`config.toml`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// General monument, nameplate, and GUI presentation settings.
    pub general: GeneralConfig,
    /// Standalone policy defaults and non-OP manager usernames.
    pub policy: PolicyConfig,
    /// Placement caps, minimum spacing, and dimension restrictions.
    pub limits: LimitsConfig,
    /// XP costs, cooldowns, warmup, combat, monster, and vehicle rules.
    pub travel: TravelConfig,
    /// Toggleable crafting recipes for survival balance.
    pub recipes: RecipesConfig,
}

/// Standalone policy defaults and non-OP manager list.
///
/// Works out of the box without a permissions plugin, and also seeds default permission levels
/// when StonyPerms or Pumpkin permissions are used.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PolicyConfig {
    /// Allow non-OP players to warp anywhere via `/sws warp <name>`.
    pub allow_command_warp: bool,
    /// Allow non-OP players to open the Waystones GUI anywhere via `/sws menu`.
    pub allow_command_menu: bool,
    /// Allow non-OP owners to set their Waystones to `Public`.
    pub allow_public_visibility: bool,
    /// Allow owners to toggle their Waystones between `Discoverable` and `Private`.
    pub allow_edit_visibility: bool,
    /// Allow owners to toggle break and explosion protection on their Waystones.
    pub allow_edit_protection: bool,
    /// Allow owners to manage the `Shared With` list on their Waystones.
    pub allow_edit_share: bool,
    /// Case-insensitive usernames granted Waystone Manager access without `/op` or a permissions plugin.
    pub managers: Vec<String>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            allow_command_warp: false,
            allow_command_menu: false,
            allow_public_visibility: false,
            allow_edit_visibility: true,
            allow_edit_protection: true,
            allow_edit_share: true,
            managers: Vec::new(),
        }
    }
}

impl PolicyConfig {
    /// Returns `true` if `username` appears in `managers` (case-insensitive, trimmed).
    #[must_use]
    pub fn is_manager(&self, username: &str) -> bool {
        let needle = username.trim();
        if needle.is_empty() {
            return false;
        }
        self.managers
            .iter()
            .any(|m| m.trim().eq_ignore_ascii_case(needle))
    }
}

/// General behavior and UI settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GeneralConfig {
    /// Visibility assigned to newly placed waystones (`discoverable`, `public`, `private`).
    pub default_visibility: Visibility,
    /// Whether newly placed waystones start protected from other players and explosions.
    pub default_protected: bool,
    /// Spawn a floating `TextDisplay` nameplate above each placed waystone.
    pub display_nameplates: bool,
    /// Spawn a floating `TextDisplay` nameplate above each placed warp plate.
    pub display_warp_plate_nameplates: bool,
    /// Show destination block coordinates in the waystone GUI and list output.
    pub show_coordinates_in_gui: bool,
    /// Sort global/public waystones ahead of discovered/private ones in the GUI.
    pub public_first_in_gui: bool,
    /// Automatically discover a waystone for its placer.
    pub auto_discover_on_place: bool,
    /// Preserve Anvil custom names when placing a renamed waystone item.
    pub allow_anvil_rename: bool,
    /// Allow players to pick up a waystone's icon automatically from the block beneath it.
    pub pedestal_block_icon: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_visibility: Visibility::Discoverable,
            default_protected: true,
            display_nameplates: true,
            display_warp_plate_nameplates: true,
            show_coordinates_in_gui: true,
            public_first_in_gui: true,
            auto_discover_on_place: true,
            allow_anvil_rename: true,
            pedestal_block_icon: true,
        }
    }
}

/// Placement limits and dimension rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LimitsConfig {
    /// Maximum waystones a single player may own (`0` = unlimited).
    pub max_per_player: usize,
    /// Maximum waystones across the entire server (`0` = unlimited).
    pub max_server_total: usize,
    /// Maximum Warp Plates a single player may own (`0` = unlimited).
    pub max_warp_plates_per_player: usize,
    /// Maximum players in a single waystone's `Shared With` list (`0` = unlimited).
    pub max_shared_per_waystone: usize,
    /// Minimum Euclidean horizontal distance in blocks between two waystones in the same world.
    pub min_distance_blocks: u32,
    /// Dimensions where placing or warping to/from waystones is blocked (e.g. `minecraft:the_end`).
    pub blacklisted_dimensions: Vec<String>,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            max_per_player: 10,
            max_server_total: 0,
            max_warp_plates_per_player: 10,
            max_shared_per_waystone: 25,
            min_distance_blocks: 32,
            blacklisted_dimensions: Vec::new(),
        }
    }
}

/// Teleportation cost, cooldown, safety, and vehicle settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TravelConfig {
    /// Base XP levels consumed per warp (`0` = free within short distances).
    pub xp_cost_levels_base: u32,
    /// Additional XP levels per 1,000 blocks traveled in the same dimension (`0` = flat).
    pub xp_cost_levels_per_1000_blocks: u32,
    /// XP levels charged for cross-dimension travel.
    pub xp_cost_levels_cross_dimension: u32,
    /// Hard cap on XP levels charged for a single warp (`0` = uncapped).
    pub xp_cost_levels_max: u32,
    /// Per-player cooldown in seconds between waystone warps.
    pub cooldown_seconds: u64,
    /// Cooldown in seconds after using a reusable Warp Stone item.
    pub warp_stone_cooldown_seconds: u64,
    /// Stand-still warmup delay in seconds before teleporting (`0` = instant).
    pub warmup_seconds: u64,
    /// Whether players can warp across different dimensions/worlds.
    pub allow_cross_dimension: bool,
    /// Whether players may warp while recently damaged in combat.
    pub allow_in_combat: bool,
    /// Seconds after taking damage during which a player counts as in combat.
    pub combat_tag_seconds: u64,
    /// Block warping when hostile mobs are within `monster_check_radius` blocks.
    pub block_when_monsters_nearby: bool,
    /// Radius in blocks for the nearby hostile mob check.
    pub monster_check_radius: f64,
    /// Bring the player's currently ridden vehicle (horse, boat, camel, etc.) along on same-dimension warps.
    pub teleport_ridden_vehicle: bool,
    /// Cooldown in seconds before a player can trigger a Warp Plate again (prevents ping-pong).
    pub warp_plate_cooldown_seconds: u64,
    /// Whether Warp/Return/Bound Scrolls waive XP level warp costs.
    pub scrolls_waive_xp: bool,
    /// Whether stepping on a linked Warp Plate charges XP levels (`false` = free hub pads).
    pub warp_plates_cost_xp: bool,
    /// Play particle bursts on activation, binding, and warping.
    pub enable_particles: bool,
    /// Play sound effects on activation, binding, and warping.
    pub enable_sounds: bool,
}

impl Default for TravelConfig {
    fn default() -> Self {
        Self {
            xp_cost_levels_base: 0,
            xp_cost_levels_per_1000_blocks: 1,
            xp_cost_levels_cross_dimension: 3,
            xp_cost_levels_max: 5,
            cooldown_seconds: 5,
            warp_stone_cooldown_seconds: 60,
            warmup_seconds: 0,
            allow_cross_dimension: true,
            allow_in_combat: false,
            combat_tag_seconds: 10,
            block_when_monsters_nearby: true,
            monster_check_radius: 8.0,
            teleport_ridden_vehicle: true,
            warp_plate_cooldown_seconds: 4,
            scrolls_waive_xp: true,
            warp_plates_cost_xp: false,
            enable_particles: true,
            enable_sounds: true,
        }
    }
}

/// Recipe registration toggles.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RecipesConfig {
    /// Register crafting recipes for all 12 Waystone monument variants.
    pub enable_waystone_recipes: bool,
    /// Register the reusable Warp Stone recipe.
    pub enable_warp_stone: bool,
    /// Register Warp Scroll, Return Scroll, and Bound Scroll recipes.
    pub enable_scrolls: bool,
    /// Register the step-on Warp Plate recipe.
    pub enable_warp_plates: bool,
}

impl Default for RecipesConfig {
    fn default() -> Self {
        Self {
            enable_waystone_recipes: true,
            enable_warp_stone: true,
            enable_scrolls: true,
            enable_warp_plates: true,
        }
    }
}

impl Config {
    /// Validates numeric ranges and normalizes dimension names.
    pub fn validate(&mut self) -> Result<()> {
        if !self.travel.monster_check_radius.is_finite() || self.travel.monster_check_radius < 0.0 {
            return Err(Error::Config(
                "travel.monster_check_radius must be a non-negative finite number".to_owned(),
            ));
        }
        for dim in &mut self.limits.blacklisted_dimensions {
            *dim = dim.trim().to_ascii_lowercase();
        }
        self.limits.blacklisted_dimensions.retain(|d| !d.is_empty());
        for mgr in &mut self.policy.managers {
            *mgr = mgr.trim().to_owned();
        }
        self.policy.managers.retain(|m| !m.is_empty());
        Ok(())
    }

    /// Ensures `path` exists (writing a commented default `config.toml` if absent) and parses it.
    pub fn ensure_file(path: &Path) -> Result<Self> {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    Error::Config(format!("failed to create config directory: {e}"))
                })?;
            }
            fs::write(path, DEFAULT_CONFIG_TOML)
                .map_err(|e| Error::Config(format!("failed to write default config: {e}")))?;
        }
        Self::load_from_file(path)
    }

    /// Loads and validates a `config.toml` file from disk.
    pub fn load_from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .map_err(|e| Error::Config(format!("failed to read config: {e}")))?;
        let mut parsed: Self = toml::from_str(&raw)
            .map_err(|e| Error::Config(format!("invalid TOML in config.toml: {e}")))?;
        parsed.validate()?;
        Ok(parsed)
    }
}

/// Commented default `config.toml` written on first load.
pub const DEFAULT_CONFIG_TOML: &str = r#"# StonyWaystones configuration (clean-room Waystones for PumpkinMC)
# Run `/sws reload` after editing to hot-reload settings.

[general]
# Default visibility for newly placed waystones: "discoverable", "public", or "private".
default_visibility = "discoverable"
# Protect newly placed waystones from non-owners and explosions by default.
default_protected = true
# Display floating TextDisplay nameplates above placed waystones.
display_nameplates = true
# Display floating TextDisplay nameplates above placed warp plates.
display_warp_plate_nameplates = true
# Show X/Y/Z coordinates in GUI tooltips and `/sws list`.
show_coordinates_in_gui = true
# List global/public waystones ahead of discovered/private ones.
public_first_in_gui = true
# Automatically discover a waystone when you place it.
auto_discover_on_place = true
# Preserve Anvil custom names when placing a renamed waystone item.
allow_anvil_rename = true
# Use the block underneath the waystone as its GUI icon automatically.
pedestal_block_icon = true

[policy]
# Standalone server defaults (also used as initial defaults when StonyPerms is installed).
# Allow non-OP players to warp anywhere via `/sws warp <name>`.
allow_command_warp = false
# Allow non-OP players to open the Waystones GUI anywhere via `/sws menu`.
allow_command_menu = false
# Allow non-OP owners to set a Waystone to "public" (global visibility).
allow_public_visibility = false
# Allow owners to toggle their Waystones between "discoverable" and "private".
allow_edit_visibility = true
# Allow owners to toggle break and explosion protection on their Waystones.
allow_edit_protection = true
# Allow owners to manage the `Shared With` list on their Waystones.
allow_edit_share = true
# Case-insensitive usernames granted Waystone Manager access without /op or a permissions plugin.
managers = []

[limits]
# Max waystones per player (0 = unlimited).
max_per_player = 10
# Max waystones server-wide (0 = unlimited).
max_server_total = 0
# Max Warp Plates per player (0 = unlimited).
max_warp_plates_per_player = 10
# Max shared players per Waystone (0 = unlimited).
max_shared_per_waystone = 25
# Minimum horizontal distance in blocks between two waystones in the same world.
min_distance_blocks = 32
# World/dimension keys where waystones cannot be placed or warped to/from.
blacklisted_dimensions = []

[travel]
# Base XP levels charged per warp (0 = free short hops).
xp_cost_levels_base = 0
# Extra XP levels per 1,000 blocks traveled within the same dimension.
xp_cost_levels_per_1000_blocks = 1
# XP levels charged when warping across dimensions.
xp_cost_levels_cross_dimension = 3
# Maximum XP levels charged for any single warp (0 = uncapped).
xp_cost_levels_max = 5
# Per-player cooldown in seconds between warps.
cooldown_seconds = 5
# Cooldown in seconds for the reusable Warp Stone item.
warp_stone_cooldown_seconds = 60
# Stand-still warmup delay in seconds before teleporting (0 = instant).
warmup_seconds = 0
# Allow warping between different dimensions/worlds.
allow_cross_dimension = true
# Allow warping while tagged in combat.
allow_in_combat = false
# Combat tag duration in seconds after taking damage.
combat_tag_seconds = 10
# Block warping when hostile mobs are nearby.
block_when_monsters_nearby = true
# Radius (blocks) checked for nearby hostile mobs.
monster_check_radius = 8.0
# Same-dimension only (PumpkinMC does not support cross-dimension entity teleports yet).
teleport_ridden_vehicle = true
# Anti-bounce cooldown in seconds between Warp Plate triggers.
warp_plate_cooldown_seconds = 4
# Whether Warp, Return, and Bound Scrolls waive XP level warp costs.
scrolls_waive_xp = true
# Whether stepping on a linked Warp Plate charges XP levels (false = free hub pads).
warp_plates_cost_xp = false
# Play particle bursts on activation, binding, and warping.
enable_particles = true
# Play sound effects on activation, binding, and warping.
enable_sounds = true

[recipes]
# Recipe toggles take effect on server restart (Pumpkin registers recipes at plugin load).
enable_waystone_recipes = true
enable_warp_stone = true
enable_scrolls = true
enable_warp_plates = true
"#;
