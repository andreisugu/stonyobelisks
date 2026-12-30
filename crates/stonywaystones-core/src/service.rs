//! Deep domain service encapsulating all StonyWaystones business rules and persistence.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::model::{
    BlockCoord, DimensionPos, PlayerProfile, StoreSnapshot, Visibility, WarpPlate,
    WarpPlateVariant, Waystone, WaystoneVariant, sanitize_name,
};
use crate::storage;

/// Request parameters for placing a new Waystone.
#[derive(Debug, Clone)]
pub struct PlaceCheck {
    /// Proposed name (`None` generates a sequential default name).
    pub name: Option<String>,
    /// Architectural variant.
    pub variant: WaystoneVariant,
    /// Base block position and arrival yaw.
    pub pos: DimensionPos,
    /// GUI icon item key (e.g. from the pedestal block underneath, or variant default).
    pub icon_item: Option<String>,
    /// Owner UUID (`None` for server/console).
    pub owner_uuid: Option<Uuid>,
    /// Owner username.
    pub owner_name: String,
    /// Whether the placer holds manager/admin bypass privileges.
    pub is_manager: bool,
    /// Whether the placer holds the limit bypass permission.
    pub bypass_limit: bool,
    /// Current Unix timestamp in seconds.
    pub now_epoch: i64,
}

/// Permission bypass flags evaluated during a warp request.
#[derive(Debug, Clone, Copy, Default)]
pub struct TravelBypass {
    /// Bypass XP level cost.
    pub cost: bool,
    /// Bypass warp cooldown.
    pub cooldown: bool,
    /// Bypass cross-dimension and dimension blacklist restrictions.
    pub dimension: bool,
    /// Bypass combat-tag and nearby-monster restrictions.
    pub combat: bool,
    /// Manager override (can warp to any waystone regardless of visibility).
    pub manager: bool,
    /// Scroll or special item that waives XP cost.
    pub item_waives_xp: bool,
}

/// Parameters describing a player attempting to warp to a Waystone.
#[derive(Debug, Clone)]
pub struct TravelRequest {
    /// Traveling player's UUID.
    pub player_uuid: Uuid,
    /// Traveling player's username.
    pub player_name: String,
    /// Player's current block coordinate.
    pub origin: BlockCoord,
    /// Destination Waystone UUID.
    pub target_id: Uuid,
    /// Player's current XP level.
    pub player_xp_levels: u32,
    /// Whether hostile mobs are within `monster_check_radius`.
    pub monsters_nearby: bool,
    /// Unix epoch seconds when the player last took combat damage (`0` if never).
    pub last_damaged_at: i64,
    /// Current Unix epoch seconds.
    pub now_epoch: i64,
    /// Active permission bypasses.
    pub bypass: TravelBypass,
}

/// Calculated cost and metadata for an approved warp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TravelCost {
    /// XP levels to deduct (`0` if free or bypassed).
    pub xp_levels: u32,
    /// Whether this warp crosses dimensions.
    pub cross_dimension: bool,
    /// Horizontal distance in blocks (if same dimension).
    pub distance_blocks: Option<u32>,
}

/// One page of paginated items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSlice<T> {
    /// Items on this page.
    pub items: Vec<T>,
    /// 1-indexed current page number.
    pub page: usize,
    /// Total pages (always >= 1).
    pub total_pages: usize,
    /// Total matching items across all pages.
    pub total_items: usize,
}

/// Direction for reordering a waystone in a player's personal list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderAction {
    /// Move one slot closer to the front.
    Up,
    /// Move one slot closer to the back.
    Down,
    /// Move to the very front.
    Top,
}

/// Stateful service managing all Waystones, Warp Plates, Player Profiles, and atomic persistence.
#[derive(Debug)]
pub struct WaystoneService {
    config: Config,
    snapshot: StoreSnapshot,
    store_path: PathBuf,
}

impl WaystoneService {
    /// Loads (or initializes) a service backed by `store_path`.
    pub fn load(store_path: PathBuf, config: Config) -> Result<Self> {
        let snapshot = storage::load_snapshot(&store_path)?;
        Ok(Self {
            config,
            snapshot,
            store_path,
        })
    }

    /// Creates an in-memory service backed by a temporary or caller-chosen path (for tests).
    #[must_use]
    pub fn from_snapshot(store_path: PathBuf, config: Config, snapshot: StoreSnapshot) -> Self {
        Self {
            config,
            snapshot,
            store_path,
        }
    }

    /// Current configuration reference.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// Replaces the active configuration (used by `/sws reload`).
    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    /// Current monotonic store revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.snapshot.revision
    }

    /// Backing JSON file path.
    #[must_use]
    pub fn store_path(&self) -> &Path {
        &self.store_path
    }

    /// Number of placed waystones.
    #[must_use]
    pub fn waystone_count(&self) -> usize {
        self.snapshot.waystones.len()
    }

    /// Number of placed warp plates.
    #[must_use]
    pub fn warp_plate_count(&self) -> usize {
        self.snapshot.warp_plates.len()
    }

    /// Number of tracked player profiles.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.snapshot.players.len()
    }

    /// Iterates over all waystones.
    pub fn all_waystones(&self) -> impl Iterator<Item = &Waystone> {
        self.snapshot.waystones.values()
    }

    /// Iterates over all warp plates.
    pub fn all_warp_plates(&self) -> impl Iterator<Item = &WarpPlate> {
        self.snapshot.warp_plates.values()
    }

    /// Looks up a waystone by UUID.
    #[must_use]
    pub fn get_waystone(&self, id: Uuid) -> Option<&Waystone> {
        self.snapshot.waystones.get(&id)
    }

    /// Looks up a waystone occupying either the base or top block at `coord`.
    #[must_use]
    pub fn waystone_at(&self, coord: &BlockCoord) -> Option<&Waystone> {
        self.snapshot
            .waystones
            .values()
            .find(|ws| ws.occupies(coord))
    }

    /// Looks up a waystone by case-insensitive exact name.
    #[must_use]
    pub fn waystone_by_name(&self, name: &str) -> Option<&Waystone> {
        let needle = name.trim();
        self.snapshot
            .waystones
            .values()
            .find(|ws| ws.name.eq_ignore_ascii_case(needle))
    }

    /// Looks up a warp plate by UUID.
    #[must_use]
    pub fn get_warp_plate(&self, id: Uuid) -> Option<&WarpPlate> {
        self.snapshot.warp_plates.get(&id)
    }

    /// Looks up a warp plate at `coord`.
    #[must_use]
    pub fn warp_plate_at(&self, coord: &BlockCoord) -> Option<&WarpPlate> {
        self.snapshot
            .warp_plates
            .values()
            .find(|p| &p.pos.coord == coord)
    }

    /// Looks up a warp plate by case-insensitive exact name.
    #[must_use]
    pub fn warp_plate_by_name(&self, name: &str) -> Option<&WarpPlate> {
        let needle = name.trim();
        self.snapshot
            .warp_plates
            .values()
            .find(|p| p.name.eq_ignore_ascii_case(needle))
    }

    /// Returns all warp plates currently linked to `waystone_id`.
    #[must_use]
    pub fn warp_plates_targeting(&self, waystone_id: Uuid) -> Vec<WarpPlate> {
        self.snapshot
            .warp_plates
            .values()
            .filter(|p| p.target_waystone == Some(waystone_id))
            .cloned()
            .collect()
    }

    /// Looks up a player profile if present.
    #[must_use]
    pub fn player_profile(&self, uuid: Uuid) -> Option<&PlayerProfile> {
        self.snapshot.players.get(&uuid)
    }

    /// Updates a player's cached username on join.
    pub fn touch_player(&mut self, uuid: Uuid, username: &str) -> Result<()> {
        let changed = match self.snapshot.players.get_mut(&uuid) {
            Some(profile) if profile.username == username => false,
            Some(profile) => {
                profile.username = username.to_owned();
                true
            }
            None => {
                self.snapshot
                    .players
                    .insert(uuid, PlayerProfile::new(uuid, username));
                true
            }
        };
        if changed {
            self.commit()?;
        }
        Ok(())
    }

    /// Marks a player's one-time recipe discovery notification as delivered.
    ///
    /// Returns `Ok(true)` only the very first time for this player.
    pub fn mark_recipes_discovered(&mut self, uuid: Uuid, username: &str) -> Result<bool> {
        let profile = self
            .snapshot
            .players
            .entry(uuid)
            .or_insert_with(|| PlayerProfile::new(uuid, username));
        profile.username = username.to_owned();
        if profile.recipes_discovered {
            return Ok(false);
        }
        profile.recipes_discovered = true;
        self.commit()?;
        Ok(true)
    }

    /// Checks whether `world` is blacklisted in configuration.
    #[must_use]
    pub fn is_dimension_blacklisted(&self, world: &str) -> bool {
        let norm = world.trim().to_ascii_lowercase();
        self.config
            .limits
            .blacklisted_dimensions
            .iter()
            .any(|b| b == &norm)
    }

    /// Places and persists a new Waystone after running all validation checks.
    pub fn place_waystone(&mut self, req: PlaceCheck) -> Result<Waystone> {
        if !req.is_manager && self.is_dimension_blacklisted(&req.pos.coord.world) {
            return Err(Error::PlacementDenied(format!(
                "waystones cannot be placed in dimension '{}'",
                req.pos.coord.world
            )));
        }

        if !req.is_manager
            && !req.bypass_limit
            && self.config.limits.max_server_total > 0
            && self.snapshot.waystones.len() >= self.config.limits.max_server_total
        {
            return Err(Error::PlacementDenied(format!(
                "server waystone limit ({}) has been reached",
                self.config.limits.max_server_total
            )));
        }

        if !req.is_manager
            && !req.bypass_limit
            && self.config.limits.max_per_player > 0
            && let Some(owner) = req.owner_uuid
        {
            let owned = self
                .snapshot
                .waystones
                .values()
                .filter(|ws| ws.owner_uuid == Some(owner))
                .count();
            if owned >= self.config.limits.max_per_player {
                return Err(Error::PlacementDenied(format!(
                    "you have reached your waystone limit ({}/{})",
                    owned, self.config.limits.max_per_player
                )));
            }
        }

        let base = &req.pos.coord;
        let top = base.above();
        if self.waystone_at(base).is_some()
            || self.waystone_at(&top).is_some()
            || self.warp_plate_at(base).is_some()
            || self.warp_plate_at(&top).is_some()
        {
            return Err(Error::PlacementDenied(
                "another waystone or warp plate already occupies this space".to_owned(),
            ));
        }

        if !req.is_manager && self.config.limits.min_distance_blocks > 0 {
            let min_dist = f64::from(self.config.limits.min_distance_blocks);
            for existing in self.snapshot.waystones.values() {
                if let Some(dist) = base.horizontal_distance(&existing.pos.coord)
                    && dist < min_dist
                {
                    return Err(Error::PlacementDenied(format!(
                        "too close to waystone '{}' ({} blocks away; minimum is {})",
                        existing.name,
                        dist.round() as u32,
                        self.config.limits.min_distance_blocks
                    )));
                }
            }
        }

        let name = match req.name {
            Some(raw) if !raw.trim().is_empty() => {
                let clean = sanitize_name(&raw)?;
                if self.waystone_by_name(&clean).is_some() {
                    return Err(Error::DuplicateName(clean));
                }
                clean
            }
            _ => self.generate_unique_name(&req.owner_name),
        };

        let icon_item = req
            .icon_item
            .filter(|s| !s.trim().is_empty() && s != "minecraft:air")
            .unwrap_or_else(|| req.variant.item_material().to_owned());

        let id = Uuid::new_v4();
        let waystone = Waystone {
            id,
            name,
            variant: req.variant,
            pos: req.pos,
            icon_item,
            owner_uuid: req.owner_uuid,
            owner_name: req.owner_name.clone(),
            visibility: self.config.general.default_visibility,
            protected: self.config.general.default_protected,
            shared_with: Vec::new(),
            created_at: req.now_epoch,
            show_hologram: true,
            nameplate_entity_uuid: None,
            uses: 0,
        };

        self.snapshot.waystones.insert(id, waystone.clone());

        if self.config.general.auto_discover_on_place
            && let Some(owner) = req.owner_uuid
        {
            let profile = self
                .snapshot
                .players
                .entry(owner)
                .or_insert_with(|| PlayerProfile::new(owner, &req.owner_name));
            profile.username = req.owner_name;
            if !profile.discovered.contains(&id) {
                profile.discovered.push(id);
            }
            profile.last_waystone = Some(id);
        }

        self.commit()?;
        Ok(waystone)
    }

    /// Records the active floating `TextDisplay` entity UUID for a waystone.
    pub fn set_nameplate_uuid(&mut self, id: Uuid, entity_uuid: Option<Uuid>) -> Result<()> {
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if ws.nameplate_entity_uuid != entity_uuid {
            ws.nameplate_entity_uuid = entity_uuid;
            self.commit()?;
        }
        Ok(())
    }

    /// Records the active floating `TextDisplay` entity UUID for a warp plate.
    pub fn set_warp_plate_nameplate_uuid(
        &mut self,
        id: Uuid,
        entity_uuid: Option<Uuid>,
    ) -> Result<()> {
        let plate = self
            .snapshot
            .warp_plates
            .get_mut(&id)
            .ok_or(Error::WarpPlateNotFound)?;
        if plate.nameplate_entity_uuid != entity_uuid {
            plate.nameplate_entity_uuid = entity_uuid;
            self.commit()?;
        }
        Ok(())
    }

    /// Returns whether `player_uuid` can edit attributes (rename, visibility, protection, sharing, hologram).
    #[must_use]
    pub fn can_edit(&self, ws: &Waystone, player_uuid: Uuid, is_manager: bool) -> bool {
        is_manager || ws.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` can edit/link/toggle a Warp Plate.
    #[must_use]
    pub fn can_edit_plate(&self, plate: &WarpPlate, player_uuid: Uuid, is_manager: bool) -> bool {
        is_manager || plate.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` is allowed to break/remove `ws`.
    #[must_use]
    pub fn can_break(&self, ws: &Waystone, player_uuid: Uuid, is_manager: bool) -> bool {
        !ws.protected || is_manager || ws.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` / `player_name` can see and warp to `ws`.
    #[must_use]
    pub fn can_see(
        &self,
        ws: &Waystone,
        player_uuid: Uuid,
        player_name: &str,
        is_manager: bool,
    ) -> bool {
        if is_manager || ws.owner_uuid == Some(player_uuid) {
            return true;
        }
        match ws.visibility {
            Visibility::Public => true,
            Visibility::Discoverable => self
                .snapshot
                .players
                .get(&player_uuid)
                .is_some_and(|p| p.discovered.contains(&ws.id)),
            Visibility::Private => ws
                .shared_with
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(player_name)),
        }
    }

    /// Marks `waystone_id` as discovered by `player_uuid`. Returns `true` if this is a brand-new discovery.
    pub fn discover(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        waystone_id: Uuid,
    ) -> Result<bool> {
        if !self.snapshot.waystones.contains_key(&waystone_id) {
            return Err(Error::WaystoneNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        profile.last_waystone = Some(waystone_id);
        let newly_discovered = if profile.discovered.contains(&waystone_id) {
            false
        } else {
            profile.discovered.push(waystone_id);
            true
        };
        self.commit()?;
        Ok(newly_discovered)
    }

    /// Returns visible waystones sorted for `player_uuid` (pinned → custom order → public first → name).
    #[must_use]
    pub fn visible_waystones_for(
        &self,
        player_uuid: Uuid,
        player_name: &str,
        is_manager: bool,
        exclude_id: Option<Uuid>,
        include_hidden: bool,
    ) -> Vec<Waystone> {
        let profile = self.snapshot.players.get(&player_uuid);
        let public_first = self.config.general.public_first_in_gui;

        let mut list: Vec<Waystone> = self
            .snapshot
            .waystones
            .values()
            .filter(|ws| {
                if exclude_id == Some(ws.id) {
                    return false;
                }
                if !self.can_see(ws, player_uuid, player_name, is_manager) {
                    return false;
                }
                if !include_hidden && profile.is_some_and(|p| p.hidden.contains(&ws.id)) {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        list.sort_by(|a, b| {
            let a_pin = profile.is_some_and(|p| p.pinned.contains(&a.id));
            let b_pin = profile.is_some_and(|p| p.pinned.contains(&b.id));
            if a_pin != b_pin {
                return b_pin.cmp(&a_pin);
            }

            if let Some(p) = profile {
                let a_idx = p.custom_order.iter().position(|id| id == &a.id);
                let b_idx = p.custom_order.iter().position(|id| id == &b.id);
                match (a_idx, b_idx) {
                    (Some(i), Some(j)) => return i.cmp(&j),
                    (Some(_), None) => return Ordering::Less,
                    (None, Some(_)) => return Ordering::Greater,
                    (None, None) => {}
                }
            }

            if public_first {
                let a_pub = a.visibility == Visibility::Public;
                let b_pub = b.visibility == Visibility::Public;
                if a_pub != b_pub {
                    return b_pub.cmp(&a_pub);
                }
            }

            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });

        list
    }

    /// Slices `items` into 1-indexed pages of `per_page` entries.
    #[must_use]
    pub fn paginate<T: Clone>(items: &[T], page: usize, per_page: usize) -> PageSlice<T> {
        let per_page = per_page.max(1);
        let total_items = items.len();
        let total_pages = total_items.div_ceil(per_page).max(1);
        let page = page.clamp(1, total_pages);
        let start = (page - 1) * per_page;
        let end = (start + per_page).min(total_items);
        PageSlice {
            items: items[start..end].to_vec(),
            page,
            total_pages,
            total_items,
        }
    }

    /// Evaluates whether `req` is allowed to teleport and computes its XP level cost.
    pub fn evaluate_travel(&self, req: &TravelRequest) -> Result<TravelCost> {
        let target = self
            .snapshot
            .waystones
            .get(&req.target_id)
            .ok_or(Error::WaystoneNotFound)?;

        if !self.can_see(
            target,
            req.player_uuid,
            &req.player_name,
            req.bypass.manager,
        ) {
            return Err(Error::TravelDenied(
                "you do not have access to that waystone".to_owned(),
            ));
        }

        if !req.bypass.dimension {
            if self.is_dimension_blacklisted(&req.origin.world) {
                return Err(Error::TravelDenied(format!(
                    "warping out of '{}' is disabled",
                    req.origin.world
                )));
            }
            if self.is_dimension_blacklisted(&target.pos.coord.world) {
                return Err(Error::TravelDenied(format!(
                    "warping into '{}' is disabled",
                    target.pos.coord.world
                )));
            }
        }

        let cross_dimension = !req
            .origin
            .world
            .eq_ignore_ascii_case(&target.pos.coord.world);
        if cross_dimension && !self.config.travel.allow_cross_dimension && !req.bypass.dimension {
            return Err(Error::TravelDenied(
                "cross-dimension travel is disabled on this server".to_owned(),
            ));
        }

        if !self.config.travel.allow_in_combat && !req.bypass.combat && req.last_damaged_at > 0 {
            let elapsed = req.now_epoch.saturating_sub(req.last_damaged_at) as u64;
            if elapsed < self.config.travel.combat_tag_seconds {
                let remaining = self.config.travel.combat_tag_seconds - elapsed;
                return Err(Error::TravelDenied(format!(
                    "you are in combat — wait {remaining}s before warping"
                )));
            }
        }

        if self.config.travel.block_when_monsters_nearby
            && !req.bypass.combat
            && req.monsters_nearby
        {
            return Err(Error::TravelDenied(
                "you cannot warp while hostile monsters are nearby".to_owned(),
            ));
        }

        if !req.bypass.cooldown
            && self.config.travel.cooldown_seconds > 0
            && let Some(profile) = self.snapshot.players.get(&req.player_uuid)
            && profile.last_warp_at > 0
        {
            let elapsed = req.now_epoch.saturating_sub(profile.last_warp_at) as u64;
            if elapsed < self.config.travel.cooldown_seconds {
                let remaining = self.config.travel.cooldown_seconds - elapsed;
                return Err(Error::TravelDenied(format!(
                    "waystone travel is on cooldown ({remaining}s remaining)"
                )));
            }
        }

        let distance_blocks = req
            .origin
            .horizontal_distance(&target.pos.coord)
            .map(|d| d.round() as u32);

        let xp_levels = self.compute_xp_cost(cross_dimension, distance_blocks, &req.bypass);
        if req.player_xp_levels < xp_levels {
            return Err(Error::TravelDenied(format!(
                "you need {xp_levels} XP level(s) to warp to '{}' (you have {})",
                target.name, req.player_xp_levels
            )));
        }

        Ok(TravelCost {
            xp_levels,
            cross_dimension,
            distance_blocks,
        })
    }

    /// Computes the XP level cost for a potential warp (used for GUI tooltips and travel validation).
    #[must_use]
    pub fn compute_xp_cost(
        &self,
        cross_dimension: bool,
        distance_blocks: Option<u32>,
        bypass: &TravelBypass,
    ) -> u32 {
        if bypass.cost || bypass.item_waives_xp {
            return 0;
        }
        let raw = if cross_dimension {
            self.config.travel.xp_cost_levels_cross_dimension
        } else {
            let blocks = distance_blocks.unwrap_or(0);
            let scaled =
                (blocks / 1000).saturating_mul(self.config.travel.xp_cost_levels_per_1000_blocks);
            self.config
                .travel
                .xp_cost_levels_base
                .saturating_add(scaled)
        };
        if self.config.travel.xp_cost_levels_max > 0 {
            raw.min(self.config.travel.xp_cost_levels_max)
        } else {
            raw
        }
    }

    /// Records a completed teleport (updates player's cooldown, last waystone, and waystone usage counter).
    pub fn record_warp(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        target_id: Uuid,
        now_epoch: i64,
        used_warp_stone: bool,
    ) -> Result<()> {
        if let Some(ws) = self.snapshot.waystones.get_mut(&target_id) {
            ws.uses = ws.uses.saturating_add(1);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        profile.last_waystone = Some(target_id);
        profile.last_warp_at = now_epoch;
        if used_warp_stone {
            profile.warp_stone_cooldown_until =
                now_epoch.saturating_add(self.config.travel.warp_stone_cooldown_seconds as i64);
        }
        self.commit()?;
        Ok(())
    }

    /// Checks whether a player's Warp Stone is currently on cooldown, returning remaining seconds if so.
    #[must_use]
    pub fn warp_stone_remaining_cooldown(&self, player_uuid: Uuid, now_epoch: i64) -> u64 {
        self.snapshot.players.get(&player_uuid).map_or(0, |p| {
            p.warp_stone_cooldown_until.saturating_sub(now_epoch).max(0) as u64
        })
    }

    /// Renames a waystone after validating ownership and uniqueness.
    pub fn rename_waystone(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        new_name: &str,
    ) -> Result<Waystone> {
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can rename it".to_owned(),
            ));
        }
        let clean = sanitize_name(new_name)?;
        if let Some(existing) = self.waystone_by_name(&clean)
            && existing.id != id
        {
            return Err(Error::DuplicateName(clean));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        ws.name = clean;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a waystone's visibility.
    pub fn set_visibility(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        visibility: Visibility,
    ) -> Result<Waystone> {
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can change visibility".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        ws.visibility = visibility;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a waystone's GUI icon item registry key (normalizes `minecraft:` prefix).
    pub fn set_icon(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        icon_item: &str,
    ) -> Result<Waystone> {
        let trimmed = icon_item.trim().to_ascii_lowercase();
        if trimmed.is_empty() || trimmed == "air" || trimmed == "minecraft:air" {
            return Err(Error::InvalidName(
                "icon item cannot be empty or air".to_owned(),
            ));
        }
        let normalized = if trimmed.contains(':') {
            trimmed
        } else {
            format!("minecraft:{trimmed}")
        };
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can change its icon".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        ws.icon_item = normalized;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a waystone's protection flag.
    pub fn set_protected(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        protected: bool,
    ) -> Result<Waystone> {
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can change protection".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        ws.protected = protected;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates whether a waystone displays its floating hologram.
    pub fn set_show_hologram(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        show: bool,
    ) -> Result<Waystone> {
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can toggle its hologram".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        ws.show_hologram = show;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates whether a warp plate displays its floating hologram.
    pub fn set_warp_plate_show_hologram(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        show: bool,
    ) -> Result<WarpPlate> {
        let current = self
            .snapshot
            .warp_plates
            .get(&id)
            .ok_or(Error::WarpPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit_plate(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the warp plate owner or a manager can toggle its hologram".to_owned(),
            ));
        }
        let plate = self
            .snapshot
            .warp_plates
            .get_mut(&id)
            .ok_or(Error::WarpPlateNotFound)?;
        plate.show_hologram = show;
        let updated = plate.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Adds a player username to a waystone's `shared_with` list (case-insensitive deduplication).
    pub fn share_add(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        target_player: &str,
    ) -> Result<bool> {
        let clean = sanitize_name(target_player)?;
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can manage sharing".to_owned(),
            ));
        }
        let max_shared = self.config.limits.max_shared_per_waystone;
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if ws
            .shared_with
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&clean))
        {
            return Ok(false);
        }
        if !is_manager && max_shared > 0 && ws.shared_with.len() >= max_shared {
            return Err(Error::AccessDenied(format!(
                "this waystone has reached the shared-player limit ({max_shared})"
            )));
        }
        ws.shared_with.push(clean);
        self.commit()?;
        Ok(true)
    }

    /// Removes a player username from a waystone's `shared_with` list.
    pub fn share_remove(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        target_player: &str,
    ) -> Result<bool> {
        let needle = target_player.trim();
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the waystone owner or a manager can manage sharing".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .waystones
            .get_mut(&id)
            .ok_or(Error::WaystoneNotFound)?;
        let before = ws.shared_with.len();
        ws.shared_with.retain(|p| !p.eq_ignore_ascii_case(needle));
        let removed = ws.shared_with.len() != before;
        if removed {
            self.commit()?;
        }
        Ok(removed)
    }

    /// Removes a waystone via a physical break (`can_break`: allows non-owners if unprotected).
    pub fn remove_waystone(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<Waystone> {
        self.remove_waystone_inner(id, actor_uuid, is_manager, true)
    }

    /// Removes a waystone via a remote command (`/sws remove`), strictly requiring owner or manager
    /// (`can_edit`) even when the waystone is unprotected.
    pub fn remove_waystone_by_command(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<Waystone> {
        self.remove_waystone_inner(id, actor_uuid, is_manager, false)
    }

    fn remove_waystone_inner(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        allow_unprotected_non_owner: bool,
    ) -> Result<Waystone> {
        let current = self
            .snapshot
            .waystones
            .get(&id)
            .ok_or(Error::WaystoneNotFound)?;
        if let Some(actor) = actor_uuid {
            let allowed = if allow_unprotected_non_owner {
                self.can_break(current, actor, is_manager)
            } else {
                self.can_edit(current, actor, is_manager)
            };
            if !allowed {
                let msg = if allow_unprotected_non_owner {
                    "this waystone is protected; only its owner or a manager can remove it"
                } else {
                    "only the waystone owner or a manager can remove it"
                };
                return Err(Error::AccessDenied(msg.to_owned()));
            }
        }
        let removed = self
            .snapshot
            .waystones
            .remove(&id)
            .ok_or(Error::WaystoneNotFound)?;

        for profile in self.snapshot.players.values_mut() {
            profile.discovered.retain(|x| x != &id);
            profile.hidden.retain(|x| x != &id);
            profile.pinned.retain(|x| x != &id);
            profile.custom_order.retain(|x| x != &id);
            if profile.last_waystone == Some(id) {
                profile.last_waystone = None;
            }
        }
        for plate in self.snapshot.warp_plates.values_mut() {
            if plate.target_waystone == Some(id) {
                plate.target_waystone = None;
            }
        }

        self.commit()?;
        Ok(removed)
    }

    /// Hides or unhides a waystone from a player's GUI list.
    pub fn set_hidden(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        waystone_id: Uuid,
        hidden: bool,
    ) -> Result<()> {
        if !self.snapshot.waystones.contains_key(&waystone_id) {
            return Err(Error::WaystoneNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        if hidden {
            if !profile.hidden.contains(&waystone_id) {
                profile.hidden.push(waystone_id);
            }
        } else {
            profile.hidden.retain(|id| id != &waystone_id);
        }
        self.commit()?;
        Ok(())
    }

    /// Removes a waystone from a player's discovered list (and hidden/pinned/order lists).
    pub fn forget_waystone(&mut self, player_uuid: Uuid, waystone_id: Uuid) -> Result<bool> {
        if !self.snapshot.waystones.contains_key(&waystone_id) {
            return Err(Error::WaystoneNotFound);
        }
        let Some(profile) = self.snapshot.players.get_mut(&player_uuid) else {
            return Ok(false);
        };
        let before = profile.discovered.len();
        profile.discovered.retain(|id| id != &waystone_id);
        profile.hidden.retain(|id| id != &waystone_id);
        profile.pinned.retain(|id| id != &waystone_id);
        profile.custom_order.retain(|id| id != &waystone_id);
        if profile.last_waystone == Some(waystone_id) {
            profile.last_waystone = None;
        }
        let removed = profile.discovered.len() != before;
        if removed {
            self.commit()?;
        }
        Ok(removed)
    }

    /// Toggles pin status for a waystone in a player's list. Returns the new pinned state.
    pub fn toggle_pin(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        waystone_id: Uuid,
    ) -> Result<bool> {
        if !self.snapshot.waystones.contains_key(&waystone_id) {
            return Err(Error::WaystoneNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        let now_pinned = if let Some(pos) = profile.pinned.iter().position(|id| id == &waystone_id)
        {
            profile.pinned.remove(pos);
            false
        } else {
            profile.pinned.push(waystone_id);
            true
        };
        self.commit()?;
        Ok(now_pinned)
    }

    /// Moves a waystone within a player's personal sort order.
    pub fn reorder_waystone(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        is_manager: bool,
        waystone_id: Uuid,
        action: ReorderAction,
    ) -> Result<()> {
        let visible_ids: Vec<Uuid> = self
            .visible_waystones_for(player_uuid, username, is_manager, None, true)
            .into_iter()
            .map(|w| w.id)
            .collect();
        if !visible_ids.contains(&waystone_id) {
            return Err(Error::WaystoneNotFound);
        }

        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();

        // Seed custom_order from the currently displayed order so Up/Down feel immediate and intuitive.
        let mut order: Vec<Uuid> = visible_ids;
        if let Some(idx) = order.iter().position(|id| id == &waystone_id) {
            match action {
                ReorderAction::Up if idx > 0 => order.swap(idx, idx - 1),
                ReorderAction::Down if idx + 1 < order.len() => order.swap(idx, idx + 1),
                ReorderAction::Top => {
                    let item = order.remove(idx);
                    order.insert(0, item);
                }
                _ => {}
            }
        }
        profile.custom_order = order;
        self.commit()?;
        Ok(())
    }

    /// Places a step-on Warp Plate at `pos`.
    #[allow(clippy::too_many_arguments)]
    pub fn place_warp_plate(
        &mut self,
        pos: DimensionPos,
        variant: WarpPlateVariant,
        owner_uuid: Option<Uuid>,
        owner_name: String,
        name: Option<String>,
        is_manager: bool,
        bypass_limit: bool,
        now_epoch: i64,
    ) -> Result<WarpPlate> {
        if self.waystone_at(&pos.coord).is_some() || self.warp_plate_at(&pos.coord).is_some() {
            return Err(Error::PlacementDenied(
                "another waystone or warp plate already occupies this block".to_owned(),
            ));
        }
        if !is_manager
            && !bypass_limit
            && self.config.limits.max_warp_plates_per_player > 0
            && let Some(owner) = owner_uuid
        {
            let owned = self
                .snapshot
                .warp_plates
                .values()
                .filter(|p| p.owner_uuid == Some(owner))
                .count();
            if owned >= self.config.limits.max_warp_plates_per_player {
                return Err(Error::PlacementDenied(format!(
                    "you have reached your warp plate limit ({owned}/{})",
                    self.config.limits.max_warp_plates_per_player
                )));
            }
        }
        let clean_name = match name {
            Some(raw) if !raw.trim().is_empty() => sanitize_name(&raw)?,
            _ => format!("Warp Plate #{}", self.snapshot.warp_plates.len() + 1),
        };
        let id = Uuid::new_v4();
        let plate = WarpPlate {
            id,
            name: clean_name,
            variant,
            pos,
            owner_uuid,
            owner_name,
            target_waystone: None,
            protected: self.config.general.default_protected,
            show_hologram: true,
            nameplate_entity_uuid: None,
            created_at: now_epoch,
        };
        self.snapshot.warp_plates.insert(id, plate.clone());
        self.commit()?;
        Ok(plate)
    }

    /// Links a Warp Plate to a destination Waystone.
    pub fn link_warp_plate(
        &mut self,
        plate_id: Uuid,
        target_waystone: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<WarpPlate> {
        if !self.snapshot.waystones.contains_key(&target_waystone) {
            return Err(Error::WaystoneNotFound);
        }
        let plate = self
            .snapshot
            .warp_plates
            .get_mut(&plate_id)
            .ok_or(Error::WarpPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && !is_manager
            && plate.owner_uuid != Some(actor)
        {
            return Err(Error::AccessDenied(
                "only the warp plate owner or a manager can link it".to_owned(),
            ));
        }
        plate.target_waystone = Some(target_waystone);
        let updated = plate.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Removes a Warp Plate.
    pub fn remove_warp_plate(
        &mut self,
        plate_id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<WarpPlate> {
        let plate = self
            .snapshot
            .warp_plates
            .get(&plate_id)
            .ok_or(Error::WarpPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && plate.protected
            && !is_manager
            && plate.owner_uuid != Some(actor)
        {
            return Err(Error::AccessDenied(
                "this warp plate is protected; only its owner or a manager can remove it"
                    .to_owned(),
            ));
        }
        let removed = self
            .snapshot
            .warp_plates
            .remove(&plate_id)
            .ok_or(Error::WarpPlateNotFound)?;
        self.commit()?;
        Ok(removed)
    }

    /// Returns whether `coord` is protected against explosions.
    ///
    /// For Warp Plates, the supporting block directly underneath (`coord.above()` is a protected
    /// plate) is also protected so explosions cannot pop the pressure plate off the ground.
    #[must_use]
    pub fn is_explosion_protected(&self, coord: &BlockCoord) -> bool {
        if let Some(ws) = self.waystone_at(coord) {
            return ws.protected;
        }
        if let Some(plate) = self.warp_plate_at(coord) {
            return plate.protected;
        }
        if let Some(plate) = self.warp_plate_at(&coord.above()) {
            return plate.protected;
        }
        false
    }

    fn generate_unique_name(&mut self, owner_name: &str) -> String {
        let prefix = if owner_name.trim().is_empty() || owner_name.eq_ignore_ascii_case("console") {
            "Waystone"
        } else {
            owner_name.trim()
        };
        for _ in 0..10_000 {
            self.snapshot.next_auto_index = self.snapshot.next_auto_index.saturating_add(1);
            let candidate = format!("{prefix} #{}", self.snapshot.next_auto_index);
            if self.waystone_by_name(&candidate).is_none() {
                return candidate;
            }
        }
        format!("Waystone {}", Uuid::new_v4().simple())
    }

    fn commit(&mut self) -> Result<()> {
        self.snapshot.revision = self.snapshot.revision.saturating_add(1);
        storage::save_snapshot(&self.store_path, &self.snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_service(config: Config) -> (tempfile::TempDir, WaystoneService) {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("waystones.json");
        let svc = WaystoneService::load(path, config).expect("load service");
        (dir, svc)
    }

    fn place_req(name: Option<&str>, x: i32, owner: Uuid, owner_name: &str) -> PlaceCheck {
        PlaceCheck {
            name: name.map(ToOwned::to_owned),
            variant: WaystoneVariant::Andesite,
            pos: DimensionPos::new("minecraft:overworld", x, 64, 0, 0.0),
            icon_item: Some("minecraft:emerald_block".to_owned()),
            owner_uuid: Some(owner),
            owner_name: owner_name.to_owned(),
            is_manager: false,
            bypass_limit: false,
            now_epoch: 1_000,
        }
    }

    #[test]
    fn placement_enforces_distance_limits_and_blacklist() {
        let mut cfg = Config::default();
        cfg.limits.max_per_player = 2;
        cfg.limits.min_distance_blocks = 32;
        cfg.limits.blacklisted_dimensions = vec!["minecraft:the_end".to_owned()];
        let (_dir, mut svc) = test_service(cfg);

        let alice = Uuid::new_v4();
        let ws1 = svc
            .place_waystone(place_req(Some("Spawn"), 0, alice, "Alice"))
            .expect("first placement succeeds");
        assert_eq!(ws1.name, "Spawn");
        assert_eq!(ws1.icon_item, "minecraft:emerald_block");

        // Too close (< 32 blocks)
        let err = svc
            .place_waystone(place_req(Some("TooClose"), 10, alice, "Alice"))
            .expect_err("min distance blocks placement");
        assert!(err.to_string().contains("too close"));

        // Second valid placement
        svc.place_waystone(place_req(Some("Farm"), 100, alice, "Alice"))
            .expect("second placement succeeds");

        // Third exceeds per-player cap
        let err = svc
            .place_waystone(place_req(Some("Mine"), 200, alice, "Alice"))
            .expect_err("limit exceeded");
        assert!(err.to_string().contains("limit"));

        // Blacklisted dimension denied for normal player, allowed for manager
        let mut end_req = place_req(Some("EndHub"), 0, alice, "Alice");
        end_req.pos = DimensionPos::new("minecraft:the_end", 0, 64, 0, 0.0);
        assert!(svc.place_waystone(end_req.clone()).is_err());
        end_req.is_manager = true;
        svc.place_waystone(end_req)
            .expect("manager bypasses blacklist & limit");
    }

    #[test]
    fn visibility_discovery_sharing_and_manager_access() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let carol = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("Citadel"), 0, alice, "Alice"))
            .expect("place");

        // Default is Discoverable: owner sees it, Bob does not until discovery
        assert!(svc.can_see(&ws, alice, "Alice", false));
        assert!(!svc.can_see(&ws, bob, "Bob", false));
        assert!(svc.can_see(&ws, bob, "Bob", true)); // manager sees all

        assert!(svc.discover(bob, "Bob", ws.id).expect("discover"));
        assert!(
            !svc.discover(bob, "Bob", ws.id)
                .expect("second discover is idempotent")
        );
        assert!(svc.can_see(&ws, bob, "Bob", false));

        // Switch to Private: Bob loses access until explicitly shared (case-insensitive)
        let ws = svc
            .set_visibility(ws.id, Some(alice), false, Visibility::Private)
            .expect("set private");
        assert!(!svc.can_see(&ws, bob, "Bob", false));
        svc.share_add(ws.id, Some(alice), false, "bob")
            .expect("share add");
        let ws = svc.get_waystone(ws.id).expect("exists").clone();
        assert!(svc.can_see(&ws, bob, "Bob", false));
        assert!(!svc.can_see(&ws, carol, "Carol", false));

        // Switch to Public: Carol sees it immediately
        let ws = svc
            .set_visibility(ws.id, Some(alice), false, Visibility::Public)
            .expect("set public");
        assert!(svc.can_see(&ws, carol, "Carol", false));

        // Non-owner cannot edit or remove protected waystone
        assert!(
            svc.rename_waystone(ws.id, Some(bob), false, "Stolen")
                .is_err()
        );
        assert!(svc.remove_waystone(ws.id, Some(bob), false).is_err());
        assert!(svc.is_explosion_protected(&ws.pos.coord));
        assert!(svc.is_explosion_protected(&ws.pos.coord.above()));
    }

    #[test]
    fn travel_evaluates_xp_scaling_combat_monsters_cooldown_and_bypasses() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("Outpost"), 2_500, alice, "Alice"))
            .expect("place");

        let base_req = || TravelRequest {
            player_uuid: alice,
            player_name: "Alice".to_owned(),
            origin: BlockCoord::new("minecraft:overworld", 0, 64, 0),
            target_id: ws.id,
            player_xp_levels: 10,
            monsters_nearby: false,
            last_damaged_at: 0,
            now_epoch: 2_000,
            bypass: TravelBypass::default(),
        };

        // 2500 blocks -> floor(2500/1000) * 1 = 2 levels
        let cost = svc.evaluate_travel(&base_req()).expect("travel ok");
        assert_eq!(cost.xp_levels, 2);
        assert!(!cost.cross_dimension);

        // Insufficient XP denied
        let mut low_xp = base_req();
        low_xp.player_xp_levels = 1;
        assert!(svc.evaluate_travel(&low_xp).is_err());

        // Scroll waives XP cost
        low_xp.bypass.item_waives_xp = true;
        assert_eq!(
            svc.evaluate_travel(&low_xp).expect("scroll free").xp_levels,
            0
        );

        // Combat tag blocks travel unless bypassed
        let mut combat = base_req();
        combat.last_damaged_at = 1_995;
        assert!(svc.evaluate_travel(&combat).is_err());
        combat.bypass.combat = true;
        assert!(svc.evaluate_travel(&combat).is_ok());

        // Nearby monsters block travel unless bypassed
        let mut monsters = base_req();
        monsters.monsters_nearby = true;
        assert!(svc.evaluate_travel(&monsters).is_err());

        // Cross-dimension costs 3 levels
        let mut nether = base_req();
        nether.origin = BlockCoord::new("minecraft:the_nether", 0, 64, 0);
        let cost = svc.evaluate_travel(&nether).expect("cross dim ok");
        assert!(cost.cross_dimension);
        assert_eq!(cost.xp_levels, 3);

        // Cooldown applies after recording warp
        svc.record_warp(alice, "Alice", ws.id, 2_000, true)
            .expect("record");
        let mut too_soon = base_req();
        too_soon.now_epoch = 2_002;
        assert!(svc.evaluate_travel(&too_soon).is_err());
        assert_eq!(svc.warp_stone_remaining_cooldown(alice, 2_010), 50);
    }

    #[test]
    fn sorting_pinning_hiding_reordering_warp_plates_and_atomic_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("waystones.json");
        let alice = Uuid::new_v4();

        {
            let mut svc = WaystoneService::load(path.clone(), Config::default()).expect("load");
            let a = svc
                .place_waystone(place_req(Some("Alpha"), 0, alice, "Alice"))
                .expect("a");
            let b = svc
                .place_waystone(place_req(Some("Beta"), 100, alice, "Alice"))
                .expect("b");
            let c = svc
                .place_waystone(place_req(Some("Gamma"), 200, alice, "Alice"))
                .expect("c");

            // Pin Gamma -> appears first
            assert!(svc.toggle_pin(alice, "Alice", c.id).expect("pin"));
            let list = svc.visible_waystones_for(alice, "Alice", false, None, false);
            assert_eq!(list[0].id, c.id);

            // Hide Beta -> omitted unless include_hidden=true
            svc.set_hidden(alice, "Alice", b.id, true).expect("hide");
            let list = svc.visible_waystones_for(alice, "Alice", false, None, false);
            assert_eq!(list.len(), 2);
            assert!(list.iter().all(|w| w.id != b.id));

            // Warp plate linked to Alpha
            let plate = svc
                .place_warp_plate(
                    DimensionPos::new("minecraft:overworld", 50, 64, 50, 90.0),
                    WarpPlateVariant::Gold,
                    Some(alice),
                    "Alice".to_owned(),
                    Some("Hub Pad".to_owned()),
                    false,
                    false,
                    1_000,
                )
                .expect("plate");
            assert_eq!(plate.variant, WarpPlateVariant::Gold);
            assert!(plate.show_hologram);
            svc.link_warp_plate(plate.id, a.id, Some(alice), false)
                .expect("link");
            assert!(svc.is_explosion_protected(&plate.pos.coord));
            assert!(svc.is_explosion_protected(&plate.pos.coord.below()));
        }

        // Reload from disk and verify full fidelity
        let reloaded = WaystoneService::load(path, Config::default()).expect("reload");
        assert_eq!(reloaded.waystone_count(), 3);
        assert_eq!(reloaded.warp_plate_count(), 1);
        assert!(reloaded.revision() >= 6);
    }

    #[test]
    fn policy_managers_are_case_insensitive_and_trimmed() {
        let mut cfg = Config::default();
        cfg.policy.managers = vec!["  Alice ".to_owned(), String::new(), "BOB".to_owned()];
        cfg.validate().expect("validate");
        assert_eq!(cfg.policy.managers, vec!["Alice", "BOB"]);
        assert!(cfg.policy.is_manager("alice"));
        assert!(cfg.policy.is_manager("ALICE"));
        assert!(cfg.policy.is_manager("  bob "));
        assert!(!cfg.policy.is_manager("charlie"));
        assert!(!cfg.policy.is_manager(""));
    }

    #[test]
    fn default_config_toml_roundtrips_policy_and_new_fields() {
        let parsed: Config = toml::from_str(crate::config::DEFAULT_CONFIG_TOML).expect("parse");
        assert_eq!(parsed, Config::default());
        assert!(!parsed.policy.allow_command_warp);
        assert!(!parsed.policy.allow_command_menu);
        assert!(!parsed.policy.allow_public_visibility);
        assert!(parsed.policy.allow_edit_visibility);
        assert!(parsed.policy.allow_edit_protection);
        assert!(parsed.policy.allow_edit_share);
        assert_eq!(parsed.limits.max_warp_plates_per_player, 10);
        assert_eq!(parsed.limits.max_shared_per_waystone, 25);
        assert!(parsed.travel.scrolls_waive_xp);
        assert!(!parsed.travel.warp_plates_cost_xp);
        assert!(parsed.travel.enable_particles);
        assert!(parsed.travel.enable_sounds);
    }

    #[test]
    fn enforces_warp_plate_and_shared_player_limits() {
        let mut cfg = Config::default();
        cfg.limits.max_warp_plates_per_player = 1;
        cfg.limits.max_shared_per_waystone = 1;
        let (_dir, mut svc) = test_service(cfg);
        let alice = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("Citadel"), 0, alice, "Alice"))
            .expect("place");
        assert!(
            svc.share_add(ws.id, Some(alice), false, "Bob")
                .expect("share 1")
        );
        assert!(
            !svc.share_add(ws.id, Some(alice), false, "bob")
                .expect("dedup share")
        );
        let err = svc
            .share_add(ws.id, Some(alice), false, "Charlie")
            .expect_err("over limit");
        assert!(err.to_string().contains("shared-player limit (1)"));
        // Manager bypasses share cap
        assert!(
            svc.share_add(ws.id, Some(alice), true, "Charlie")
                .expect("manager share")
        );

        let _p1 = svc
            .place_warp_plate(
                DimensionPos::new("minecraft:overworld", 10, 64, 10, 0.0),
                WarpPlateVariant::Blackstone,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                false,
                1_000,
            )
            .expect("plate 1");
        let err = svc
            .place_warp_plate(
                DimensionPos::new("minecraft:overworld", 12, 64, 10, 0.0),
                WarpPlateVariant::Oak,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                false,
                1_001,
            )
            .expect_err("over plate limit");
        assert!(err.to_string().contains("warp plate limit (1/1)"));
        // Manager / bypass_limit overrides cap
        assert!(
            svc.place_warp_plate(
                DimensionPos::new("minecraft:overworld", 14, 64, 10, 0.0),
                WarpPlateVariant::Stone,
                Some(alice),
                "Alice".to_owned(),
                None,
                true,
                false,
                1_002,
            )
            .is_ok()
        );
        assert!(
            svc.place_warp_plate(
                DimensionPos::new("minecraft:overworld", 16, 64, 10, 0.0),
                WarpPlateVariant::Warped,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                true,
                1_003,
            )
            .is_ok()
        );
    }

    #[test]
    fn set_icon_normalizes_validates_and_checks_ownership() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("Beacon Hub"), 0, alice, "Alice"))
            .expect("place");

        let updated = svc
            .set_icon(ws.id, Some(alice), false, "beacon")
            .expect("owner icon");
        assert_eq!(updated.icon_item, "minecraft:beacon");

        assert!(svc.set_icon(ws.id, Some(bob), false, "diamond").is_err());

        let updated = svc
            .set_icon(ws.id, Some(bob), true, "minecraft:emerald_block")
            .expect("manager icon");
        assert_eq!(updated.icon_item, "minecraft:emerald_block");

        assert!(svc.set_icon(ws.id, Some(alice), false, "").is_err());
        assert!(svc.set_icon(ws.id, Some(alice), false, "   ").is_err());
        assert!(svc.set_icon(ws.id, Some(alice), false, "air").is_err());
        assert!(
            svc.set_icon(ws.id, Some(alice), false, "minecraft:air")
                .is_err()
        );
    }

    #[test]
    fn auto_generated_names_never_collide_with_recently_broken_waystone() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();

        let ws1 = svc
            .place_waystone(place_req(None, 0, alice, "Alice"))
            .expect("first auto-named");
        assert_eq!(ws1.name, "Alice #1");

        svc.remove_waystone(ws1.id, Some(alice), false)
            .expect("remove ws1");

        // Next unnamed placement advances to #2 instead of colliding with dropped "Alice #1"
        let ws2 = svc
            .place_waystone(place_req(None, 0, alice, "Alice"))
            .expect("second auto-named");
        assert_eq!(ws2.name, "Alice #2");

        // Re-placing the dropped "Alice #1" succeeds without duplicate-name collision
        let ws1_replaced = svc
            .place_waystone(place_req(Some("Alice #1"), 100, alice, "Alice"))
            .expect("re-place dropped Alice #1");
        assert_eq!(ws1_replaced.name, "Alice #1");
    }

    #[test]
    fn remote_command_remove_requires_owner_even_when_unprotected() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let mod_user = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("OpenCamp"), 0, alice, "Alice"))
            .expect("place");
        let ws = svc
            .set_protected(ws.id, Some(alice), false, false)
            .expect("unprotect");
        assert!(!ws.protected);
        assert!(svc.can_break(&ws, bob, false));
        assert!(!svc.can_edit(&ws, bob, false));

        // Remote command removal MUST deny non-owner even when unprotected.
        let err = svc
            .remove_waystone_by_command(ws.id, Some(bob), false)
            .expect_err("non-owner remote remove denied");
        assert!(err.to_string().contains("owner or a manager"));

        // Non-owner cannot probe Private names via rename duplicate check.
        let secret = svc
            .place_waystone(place_req(Some("SecretVault"), 100, alice, "Alice"))
            .expect("place secret");
        let secret = svc
            .set_visibility(secret.id, Some(alice), false, Visibility::Private)
            .expect("private");
        assert!(!svc.can_see(&secret, bob, "Bob", false));
        assert!(svc.can_see(&secret, mod_user, "Mod", true));
        let rename_err = svc
            .rename_waystone(ws.id, Some(bob), false, "SecretVault")
            .expect_err("non-owner rename denied before duplicate check");
        assert!(
            rename_err.to_string().contains("owner or a manager"),
            "unexpected error: {rename_err}"
        );

        // All edit mutations denied for non-owner, allowed for manager.
        assert!(svc.set_icon(ws.id, Some(bob), false, "beacon").is_err());
        assert!(
            svc.set_visibility(ws.id, Some(bob), false, Visibility::Private)
                .is_err()
        );
        assert!(svc.set_protected(ws.id, Some(bob), false, true).is_err());
        assert!(svc.share_add(ws.id, Some(bob), false, "Carol").is_err());
        assert!(svc.share_remove(ws.id, Some(bob), false, "Carol").is_err());

        assert!(svc.set_icon(ws.id, Some(mod_user), true, "beacon").is_ok());
        assert!(
            svc.share_add(ws.id, Some(mod_user), true, "Carol")
                .expect("manager share")
        );

        // Physical break of unprotected waystone IS allowed for non-owner.
        let broken = svc
            .remove_waystone(ws.id, Some(bob), false)
            .expect("physical break allowed when unprotected");
        assert_eq!(broken.name, "OpenCamp");

        // Manager can remotely remove another player's protected waystone.
        let removed = svc
            .remove_waystone_by_command(secret.id, Some(mod_user), true)
            .expect("manager remote remove allowed");
        assert_eq!(removed.name, "SecretVault");
    }

    #[test]
    fn hologram_toggles_and_legacy_warp_plate_deserialization() {
        let (_dir, mut svc) = test_service(Config::default());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let ws = svc
            .place_waystone(place_req(Some("HoloGate"), 0, alice, "Alice"))
            .expect("ws");
        assert!(ws.show_hologram);
        assert!(
            svc.set_show_hologram(ws.id, Some(bob), false, false)
                .is_err()
        );
        let ws = svc
            .set_show_hologram(ws.id, Some(alice), false, false)
            .expect("hide ws holo");
        assert!(!ws.show_hologram);
        let ws = svc
            .set_show_hologram(ws.id, Some(bob), true, true)
            .expect("manager show ws holo");
        assert!(ws.show_hologram);

        let plate = svc
            .place_warp_plate(
                DimensionPos::new("minecraft:overworld", 10, 64, 10, 0.0),
                WarpPlateVariant::Crimson,
                Some(alice),
                "Alice".to_owned(),
                Some("Crimson Pad".to_owned()),
                false,
                false,
                1_000,
            )
            .expect("plate");
        assert!(plate.show_hologram);
        assert!(
            svc.set_warp_plate_show_hologram(plate.id, Some(bob), false, false)
                .is_err()
        );
        let plate = svc
            .set_warp_plate_show_hologram(plate.id, Some(alice), false, false)
            .expect("hide plate holo");
        assert!(!plate.show_hologram);
        svc.link_warp_plate(plate.id, ws.id, Some(alice), false)
            .expect("link");
        assert_eq!(svc.warp_plates_targeting(ws.id).len(), 1);

        // Legacy WarpPlate JSON lacking variant / show_hologram / nameplate_entity_uuid deserializes cleanly.
        let legacy_json = r#"{
            "id": "00000000-0000-0000-0000-000000000001",
            "name": "Old Pad",
            "pos": { "coord": { "world": "minecraft:overworld", "x": 1, "y": 64, "z": 1 }, "yaw": 0.0 },
            "owner_uuid": null,
            "owner_name": "console",
            "target_waystone": null,
            "protected": true,
            "created_at": 100
        }"#;
        let legacy: WarpPlate = serde_json::from_str(legacy_json).expect("legacy parse");
        assert_eq!(legacy.variant, WarpPlateVariant::Blackstone);
        assert!(legacy.show_hologram);
        assert_eq!(legacy.nameplate_entity_uuid, None);
    }

    #[test]
    fn default_config_toml_roundtrips_cleanly() {
        let dir = tempdir().expect("tempdir");
        let cfg_path = dir.path().join("config.toml");
        let loaded = Config::ensure_file(&cfg_path).expect("ensure_file");
        assert_eq!(loaded, Config::default());
    }
}
