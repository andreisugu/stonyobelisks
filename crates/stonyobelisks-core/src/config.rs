//! TOML configuration loading, validation, and self-documenting defaults.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::Visibility;

/// Top-level StonyObelisks plugin configuration (`config.toml`).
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
    /// Optional role-benefit tiers unlocked by permission nodes.
    pub tiers: BTreeMap<String, TierConfig>,
}

/// Numeric benefit overrides unlocked by a permission node.
///
/// Omitted fields inherit the global config value. Multiple matching tiers are applied in
/// ascending priority order (higher priority overrides lower priority per field).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TierConfig {
    /// Permission node that unlocks this tier (defaults to `stonyobelisks:tier.<name>`).
    pub permission: String,
    /// Higher-priority tiers override lower-priority tiers when several match.
    pub priority: i32,
    /// Override per-player warp cooldown in seconds.
    pub cooldown_seconds: Option<u64>,
    /// Override stand-still warmup delay in seconds.
    pub warmup_seconds: Option<u64>,
    /// Multiplier applied to computed XP level costs (`0.0` = free, `0.5` = 50% off).
    pub xp_cost_multiplier: Option<f64>,
    /// Override Lodestar reuse cooldown in seconds.
    pub lodestar_cooldown_seconds: Option<u64>,
    /// Override per-player Obelisk placement cap (`0` = unlimited).
    pub max_per_player: Option<usize>,
    /// Override per-player Link Plate placement cap (`0` = unlimited).
    pub max_link_plates_per_player: Option<usize>,
    /// Override per-Obelisk shared-player list cap (`0` = unlimited).
    pub max_shared_per_obelisk: Option<usize>,
    /// Override minimum horizontal spacing between Obelisks in blocks.
    pub min_distance_blocks: Option<u32>,
}

/// Effective numeric values after applying baseline config and matching role tiers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveBenefits {
    /// Per-player warp cooldown in seconds.
    pub cooldown_seconds: u64,
    /// Stand-still warmup delay in seconds.
    pub warmup_seconds: u64,
    /// Multiplier applied to computed XP costs (`1.0` = full price, `0.0` = free).
    pub xp_cost_multiplier: f64,
    /// Lodestar reuse cooldown in seconds.
    pub lodestar_cooldown_seconds: u64,
    /// Maximum Obelisks owned per player (`0` = unlimited).
    pub max_per_player: usize,
    /// Maximum Link Plates owned per player (`0` = unlimited).
    pub max_link_plates_per_player: usize,
    /// Maximum shared players per Obelisk (`0` = unlimited).
    pub max_shared_per_obelisk: usize,
    /// Minimum horizontal spacing between Obelisks in blocks.
    pub min_distance_blocks: u32,
}

impl TierConfig {
    /// Applies this tier's configured overrides to `benefits`, leaving unset fields untouched.
    pub fn apply_to(&self, benefits: &mut EffectiveBenefits) {
        if let Some(value) = self.cooldown_seconds {
            benefits.cooldown_seconds = value;
        }
        if let Some(value) = self.warmup_seconds {
            benefits.warmup_seconds = value;
        }
        if let Some(value) = self.xp_cost_multiplier {
            benefits.xp_cost_multiplier = value;
        }
        if let Some(value) = self.lodestar_cooldown_seconds {
            benefits.lodestar_cooldown_seconds = value;
        }
        if let Some(value) = self.max_per_player {
            benefits.max_per_player = value;
        }
        if let Some(value) = self.max_link_plates_per_player {
            benefits.max_link_plates_per_player = value;
        }
        if let Some(value) = self.max_shared_per_obelisk {
            benefits.max_shared_per_obelisk = value;
        }
        if let Some(value) = self.min_distance_blocks {
            benefits.min_distance_blocks = value;
        }
    }
}

/// Standalone policy defaults and non-OP manager list.
///
/// Works out of the box without a permissions plugin, and also seeds default permission levels
/// when StonyPerms or Pumpkin permissions are used.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PolicyConfig {
    /// Allow non-OP players to warp anywhere via `/so warp <name>`.
    pub allow_command_warp: bool,
    /// Allow non-OP players to open the Obelisks GUI anywhere via `/so menu`.
    pub allow_command_menu: bool,
    /// Allow non-OP owners to set their Obelisks to `Public`.
    pub allow_public_visibility: bool,
    /// Allow owners to toggle their Obelisks between `Discoverable` and `Private`.
    pub allow_edit_visibility: bool,
    /// Allow owners to toggle break and explosion protection on their Obelisks.
    pub allow_edit_protection: bool,
    /// Allow owners to manage the `Shared With` list on their Obelisks.
    pub allow_edit_share: bool,
    /// Case-insensitive usernames granted Obelisk Manager access without `/op` or a permissions plugin.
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
    /// Visibility assigned to newly placed obelisks (`discoverable`, `public`, `private`).
    pub default_visibility: Visibility,
    /// Whether newly placed obelisks start protected from other players and explosions.
    pub default_protected: bool,
    /// Spawn a floating `TextDisplay` nameplate above each placed obelisk.
    pub display_nameplates: bool,
    /// Spawn a floating `TextDisplay` nameplate above each placed link plate.
    pub display_link_plate_nameplates: bool,
    /// Show destination block coordinates in the obelisk GUI and list output.
    pub show_coordinates_in_gui: bool,
    /// Sort global/public obelisks ahead of discovered/private ones in the GUI.
    pub public_first_in_gui: bool,
    /// Automatically discover a obelisk for its placer.
    pub auto_discover_on_place: bool,
    /// Preserve Anvil custom names when placing a renamed obelisk item.
    pub allow_anvil_rename: bool,
    /// Allow players to pick up a obelisk's icon automatically from the block beneath it.
    pub pedestal_block_icon: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_visibility: Visibility::Discoverable,
            default_protected: true,
            display_nameplates: true,
            display_link_plate_nameplates: true,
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
    /// Maximum obelisks a single player may own (`0` = unlimited).
    pub max_per_player: usize,
    /// Maximum obelisks across the entire server (`0` = unlimited).
    pub max_server_total: usize,
    /// Maximum Link Plates a single player may own (`0` = unlimited).
    pub max_link_plates_per_player: usize,
    /// Maximum players in a single obelisk's `Shared With` list (`0` = unlimited).
    pub max_shared_per_obelisk: usize,
    /// Minimum Euclidean horizontal distance in blocks between two obelisks in the same world.
    pub min_distance_blocks: u32,
    /// Dimensions where placing or warping to/from obelisks is blocked (e.g. `minecraft:the_end`).
    pub blacklisted_dimensions: Vec<String>,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            max_per_player: 10,
            max_server_total: 0,
            max_link_plates_per_player: 10,
            max_shared_per_obelisk: 25,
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
    /// Per-player cooldown in seconds between obelisk warps.
    pub cooldown_seconds: u64,
    /// Cooldown in seconds after using a reusable Lodestar item.
    pub lodestar_cooldown_seconds: u64,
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
    /// Prevent bounce-looping between warp destination and Link Plate triggers in seconds.
    /// This is a safety delay: it is intentionally never bypassed by permissions or role tiers.
    pub link_plate_cooldown_seconds: u64,
    /// Whether Gilded Eye, Recall Shard, and Bound Pearl waive XP level warp costs.
    pub activators_waive_xp: bool,
    /// Whether stepping on a linked Link Plate charges XP levels (`false` = free hub pads).
    pub link_plates_cost_xp: bool,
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
            lodestar_cooldown_seconds: 60,
            warmup_seconds: 0,
            allow_cross_dimension: true,
            allow_in_combat: false,
            combat_tag_seconds: 10,
            block_when_monsters_nearby: true,
            monster_check_radius: 8.0,
            teleport_ridden_vehicle: true,
            link_plate_cooldown_seconds: 4,
            activators_waive_xp: true,
            link_plates_cost_xp: false,
            enable_particles: true,
            enable_sounds: true,
        }
    }
}

/// Recipe registration toggles.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RecipesConfig {
    /// Register crafting recipes for all 20 Obelisk monument variants.
    pub enable_obelisk_recipes: bool,
    /// Register the reusable Lodestar recipe.
    pub enable_lodestar: bool,
    /// Register Gilded Eye, Recall Shard, and Bound Pearl recipes.
    pub enable_activators: bool,
    /// Register the step-on Link Plate recipe.
    pub enable_link_plates: bool,
}

impl Default for RecipesConfig {
    fn default() -> Self {
        Self {
            enable_obelisk_recipes: true,
            enable_lodestar: true,
            enable_activators: true,
            enable_link_plates: true,
        }
    }
}

impl Config {
    /// Returns baseline numeric benefits from the global `[travel]` and `[limits]` sections.
    #[must_use]
    pub fn base_benefits(&self) -> EffectiveBenefits {
        EffectiveBenefits {
            cooldown_seconds: self.travel.cooldown_seconds,
            warmup_seconds: self.travel.warmup_seconds,
            xp_cost_multiplier: 1.0,
            lodestar_cooldown_seconds: self.travel.lodestar_cooldown_seconds,
            max_per_player: self.limits.max_per_player,
            max_link_plates_per_player: self.limits.max_link_plates_per_player,
            max_shared_per_obelisk: self.limits.max_shared_per_obelisk,
            min_distance_blocks: self.limits.min_distance_blocks,
        }
    }

    /// Returns configured tiers sorted in ascending priority order (name breaks ties).
    #[must_use]
    pub fn tiers_sorted(&self) -> Vec<(String, TierConfig)> {
        let mut tiers: Vec<(String, TierConfig)> = self
            .tiers
            .iter()
            .map(|(name, tier)| (name.clone(), tier.clone()))
            .collect();
        tiers.sort_by(|a, b| a.1.priority.cmp(&b.1.priority).then_with(|| a.0.cmp(&b.0)));
        tiers
    }

    /// Validates numeric ranges, normalizes dimension names, and validates role tiers.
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

        let mut permissions = BTreeSet::new();
        for (name, tier) in &mut self.tiers {
            if name.trim().is_empty() {
                return Err(Error::Config("tier names must not be empty".to_owned()));
            }
            let permission = tier.permission.trim().to_owned();
            tier.permission = if permission.is_empty() {
                let safe: String = name
                    .trim()
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                            c.to_ascii_lowercase()
                        } else {
                            '_'
                        }
                    })
                    .collect();
                format!("stonyobelisks:tier.{safe}")
            } else {
                permission
            };
            if tier.permission.is_empty()
                || tier
                    .permission
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control())
                || !tier.permission.contains(':')
            {
                return Err(Error::Config(format!(
                    "tier '{name}' has invalid permission node '{}'",
                    tier.permission
                )));
            }
            if !permissions.insert(tier.permission.clone()) {
                return Err(Error::Config(format!(
                    "duplicate tier permission node '{}'",
                    tier.permission
                )));
            }
            if let Some(multiplier) = tier.xp_cost_multiplier
                && (!multiplier.is_finite() || multiplier < 0.0)
            {
                return Err(Error::Config(format!(
                    "tier '{name}' xp_cost_multiplier must be a non-negative finite number"
                )));
            }
        }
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
pub const DEFAULT_CONFIG_TOML: &str = r#"# StonyObelisks configuration (clean-room Obelisks for PumpkinMC)
# Run `/so reload` after editing to hot-reload settings.

[general]
# Default visibility for newly placed obelisks: "discoverable", "public", or "private".
default_visibility = "discoverable"
# Protect newly placed obelisks from non-owners and explosions by default.
default_protected = true
# Display floating TextDisplay nameplates above placed obelisks.
display_nameplates = true
# Display floating TextDisplay nameplates above placed link plates.
display_link_plate_nameplates = true
# Show X/Y/Z coordinates in GUI tooltips and `/so list`.
show_coordinates_in_gui = true
# List global/public obelisks ahead of discovered/private ones.
public_first_in_gui = true
# Automatically discover a obelisk when you place it.
auto_discover_on_place = true
# Preserve Anvil custom names when placing a renamed obelisk item.
allow_anvil_rename = true
# Use the block underneath the obelisk as its GUI icon automatically.
pedestal_block_icon = true

[policy]
# Standalone server defaults (also used as initial defaults when StonyPerms is installed).
# Allow non-OP players to warp anywhere via `/so warp <name>`.
allow_command_warp = false
# Allow non-OP players to open the Obelisks GUI anywhere via `/so menu`.
allow_command_menu = false
# Allow non-OP owners to set an Obelisk to "public" (global visibility).
allow_public_visibility = false
# Allow owners to toggle their Obelisks between "discoverable" and "private".
allow_edit_visibility = true
# Allow owners to toggle break and explosion protection on their Obelisks.
allow_edit_protection = true
# Allow owners to manage the `Shared With` list on their Obelisks.
allow_edit_share = true
# Case-insensitive usernames granted Obelisk Manager access without /op or a permissions plugin.
managers = []

[limits]
# Max obelisks per player (0 = unlimited).
max_per_player = 10
# Max obelisks server-wide (0 = unlimited).
max_server_total = 0
# Max Link Plates per player (0 = unlimited).
max_link_plates_per_player = 10
# Max shared players per Obelisk (0 = unlimited).
max_shared_per_obelisk = 25
# Minimum horizontal distance in blocks between two obelisks in the same world.
min_distance_blocks = 32
# World/dimension keys where obelisks cannot be placed or warped to/from.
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
# Cooldown in seconds for the reusable Lodestar item.
lodestar_cooldown_seconds = 60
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
# Anti-bounce safety delay in seconds between Link Plate triggers (never bypassed by permissions/tiers).
link_plate_cooldown_seconds = 4
# Whether Gilded Eye, Recall Shard, and Bound Pearl waive XP level warp costs.
activators_waive_xp = true
# Whether stepping on a linked Link Plate charges XP levels (false = free hub pads).
link_plates_cost_xp = false
# Play particle bursts on activation, binding, and warping.
enable_particles = true
# Play sound effects on activation, binding, and warping.
enable_sounds = true

[recipes]
# Recipe toggles take effect on server restart (Pumpkin registers recipes at plugin load).
enable_obelisk_recipes = true
enable_lodestar = true
enable_activators = true
enable_link_plates = true

# Optional role-benefit tiers unlocked by permission nodes. Omitted fields inherit the globals above.
# Multiple matching tiers apply in ascending priority order; higher priority wins per field.
# Grant the tier permission (e.g. stonyobelisks:tier.vip) through StonyPerms or another permission plugin.
# New tier permission nodes are registered at boot, so restart after adding a brand-new tier name.
#
# [tiers.vip]
# permission = "stonyobelisks:tier.vip"
# priority = 10
# cooldown_seconds = 2
# warmup_seconds = 0
# xp_cost_multiplier = 0.5
# lodestar_cooldown_seconds = 30
# max_per_player = 25
# max_link_plates_per_player = 20
# max_shared_per_obelisk = 50
# min_distance_blocks = 16
#
# [tiers.mvp]
# permission = "stonyobelisks:tier.mvp"
# priority = 20
# cooldown_seconds = 0
# warmup_seconds = 0
# xp_cost_multiplier = 0.0
# max_per_player = 50
# max_link_plates_per_player = 40
"#;

#[cfg(test)]
mod tests {
    use super::{Config, TierConfig};

    #[test]
    fn tiers_parse_validate_and_apply_in_priority_order() {
        let mut cfg: Config = toml::from_str(
            r#"
[tiers.vip]
priority = 10
cooldown_seconds = 2
xp_cost_multiplier = 0.5
max_per_player = 25

[tiers.mvp]
priority = 20
cooldown_seconds = 0
max_per_player = 50
"#,
        )
        .expect("tiers parse");
        cfg.validate().expect("valid tiers");
        assert_eq!(cfg.tiers["vip"].permission, "stonyobelisks:tier.vip");
        assert_eq!(cfg.tiers["mvp"].permission, "stonyobelisks:tier.mvp");

        let mut benefits = cfg.base_benefits();
        for (_, tier) in cfg.tiers_sorted() {
            tier.apply_to(&mut benefits);
        }
        assert_eq!(benefits.cooldown_seconds, 0);
        assert_eq!(benefits.max_per_player, 50);
        assert_eq!(benefits.xp_cost_multiplier, 0.5);
        assert_eq!(benefits.warmup_seconds, cfg.travel.warmup_seconds);
    }

    #[test]
    fn tier_validation_rejects_bad_multiplier_and_duplicates() {
        let mut cfg = Config::default();
        cfg.tiers.insert(
            "bad".to_owned(),
            TierConfig {
                permission: "stonyobelisks:tier.bad".to_owned(),
                xp_cost_multiplier: Some(-1.0),
                ..TierConfig::default()
            },
        );
        assert!(cfg.validate().is_err());

        let mut cfg = Config::default();
        cfg.tiers.insert(
            "a".to_owned(),
            TierConfig {
                permission: "stonyobelisks:tier.same".to_owned(),
                ..TierConfig::default()
            },
        );
        cfg.tiers.insert(
            "b".to_owned(),
            TierConfig {
                permission: "stonyobelisks:tier.same".to_owned(),
                ..TierConfig::default()
            },
        );
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn effective_benefits_baseline_matches_global_config() {
        let cfg = Config::default();
        let benefits = cfg.base_benefits();
        assert_eq!(benefits.cooldown_seconds, cfg.travel.cooldown_seconds);
        assert_eq!(benefits.warmup_seconds, cfg.travel.warmup_seconds);
        assert_eq!(benefits.xp_cost_multiplier, 1.0);
        assert_eq!(
            benefits.lodestar_cooldown_seconds,
            cfg.travel.lodestar_cooldown_seconds
        );
        assert_eq!(
            benefits.max_link_plates_per_player,
            cfg.limits.max_link_plates_per_player
        );
    }
}
