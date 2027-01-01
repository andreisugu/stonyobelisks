//! Deep domain service encapsulating all StonyObelisks business rules and persistence.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::config::{Config, EffectiveBenefits};
use crate::error::{Error, Result};
use crate::model::{
    BlockCoord, DimensionPos, LinkPlate, LinkPlateVariant, Obelisk, ObeliskVariant, PlayerProfile,
    StoreSnapshot, Visibility, sanitize_name,
};
use crate::storage;

/// Request parameters for placing a new Obelisk.
#[derive(Debug, Clone)]
pub struct PlaceCheck {
    /// Proposed name (`None` generates a sequential default name).
    pub name: Option<String>,
    /// Architectural variant.
    pub variant: ObeliskVariant,
    /// Base block position and placement yaw.
    pub pos: DimensionPos,
    /// GUI icon item key (e.g. from the pedestal block underneath, or variant default).
    pub icon_item: Option<String>,
    /// Owner UUID (`None` for server/console).
    pub owner_uuid: Option<Uuid>,
    /// Owner username.
    pub owner_name: String,
    /// Whether the placer holds manager/admin bypass privileges.
    pub is_manager: bool,
    /// Whether the placer bypasses per-player/server placement caps.
    pub bypass_place_limit: bool,
    /// Whether the placer bypasses dimension blacklist restrictions.
    pub bypass_blacklist: bool,
    /// Effective numeric benefits (role tier overrides) for the placer.
    pub benefits: EffectiveBenefits,
    /// Current Unix timestamp in seconds.
    pub now_epoch: i64,
}

/// Permission bypass flags evaluated during a warp request.
#[derive(Debug, Clone, Copy, Default)]
pub struct TravelBypass {
    /// Bypass XP level cost.
    pub cost: bool,
    /// Bypass warp cooldown and Lodestar cooldown (never the Link Plate anti-bounce delay).
    pub cooldown: bool,
    /// Bypass stand-still warmup.
    pub warmup: bool,
    /// Bypass cross-dimension restrictions (allows travel when cross-dimension is disabled).
    pub cross_dimension: bool,
    /// Bypass dimension blacklist restrictions.
    pub blacklist: bool,
    /// Bypass combat-tag restrictions.
    pub combat: bool,
    /// Bypass nearby-hostile-mob restrictions.
    pub monsters: bool,
    /// Manager override (can warp to any obelisk regardless of visibility).
    pub manager: bool,
    /// Activator or special item that waives XP cost.
    pub item_waives_xp: bool,
}

/// Parameters describing a player attempting to warp to an Obelisk.
#[derive(Debug, Clone)]
pub struct TravelRequest {
    /// Traveling player's UUID.
    pub player_uuid: Uuid,
    /// Traveling player's username.
    pub player_name: String,
    /// Player's current block coordinate.
    pub origin: BlockCoord,
    /// Destination Obelisk UUID.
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
    /// Effective numeric benefits (role tier overrides) for the traveler.
    pub benefits: EffectiveBenefits,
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

/// Direction for reordering a obelisk in a player's personal list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderAction {
    /// Move one slot closer to the front.
    Up,
    /// Move one slot closer to the back.
    Down,
    /// Move to the very front.
    Top,
}

/// Stateful service managing all Obelisks, Link Plates, Player Profiles, and atomic persistence.
#[derive(Debug)]
pub struct ObeliskService {
    config: Config,
    snapshot: StoreSnapshot,
    store_path: PathBuf,
}

impl ObeliskService {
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

    /// Replaces the active configuration (used by `/so reload`).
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

    /// Number of placed obelisks.
    #[must_use]
    pub fn obelisk_count(&self) -> usize {
        self.snapshot.obelisks.len()
    }

    /// Number of placed link plates.
    #[must_use]
    pub fn link_plate_count(&self) -> usize {
        self.snapshot.link_plates.len()
    }

    /// Number of tracked player profiles.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.snapshot.players.len()
    }

    /// Iterates over all obelisks.
    pub fn all_obelisks(&self) -> impl Iterator<Item = &Obelisk> {
        self.snapshot.obelisks.values()
    }

    /// Iterates over all link plates.
    pub fn all_link_plates(&self) -> impl Iterator<Item = &LinkPlate> {
        self.snapshot.link_plates.values()
    }

    /// Looks up a obelisk by UUID.
    #[must_use]
    pub fn get_obelisk(&self, id: Uuid) -> Option<&Obelisk> {
        self.snapshot.obelisks.get(&id)
    }

    /// Looks up a obelisk occupying either the base or top block at `coord`.
    #[must_use]
    pub fn obelisk_at(&self, coord: &BlockCoord) -> Option<&Obelisk> {
        self.snapshot
            .obelisks
            .values()
            .find(|ws| ws.occupies(coord))
    }

    /// Looks up a obelisk by case-insensitive exact name.
    #[must_use]
    pub fn obelisk_by_name(&self, name: &str) -> Option<&Obelisk> {
        let needle = name.trim();
        self.snapshot
            .obelisks
            .values()
            .find(|ws| ws.name.eq_ignore_ascii_case(needle))
    }

    /// Looks up a link plate by UUID.
    #[must_use]
    pub fn get_link_plate(&self, id: Uuid) -> Option<&LinkPlate> {
        self.snapshot.link_plates.get(&id)
    }

    /// Looks up a link plate at `coord`.
    #[must_use]
    pub fn link_plate_at(&self, coord: &BlockCoord) -> Option<&LinkPlate> {
        self.snapshot
            .link_plates
            .values()
            .find(|p| &p.pos.coord == coord)
    }

    /// Looks up a link plate by case-insensitive exact name.
    #[must_use]
    pub fn link_plate_by_name(&self, name: &str) -> Option<&LinkPlate> {
        let needle = name.trim();
        self.snapshot
            .link_plates
            .values()
            .find(|p| p.name.eq_ignore_ascii_case(needle))
    }

    /// Returns all link plates currently linked to `obelisk_id`.
    #[must_use]
    pub fn link_plates_targeting(&self, obelisk_id: Uuid) -> Vec<LinkPlate> {
        self.snapshot
            .link_plates
            .values()
            .filter(|p| p.target_obelisk == Some(obelisk_id))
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

    /// Places and persists a new Obelisk after running all validation checks.
    pub fn place_obelisk(&mut self, req: PlaceCheck) -> Result<Obelisk> {
        if !req.is_manager
            && !req.bypass_blacklist
            && self.is_dimension_blacklisted(&req.pos.coord.world)
        {
            return Err(Error::PlacementDenied(format!(
                "obelisks cannot be placed in dimension '{}'",
                req.pos.coord.world
            )));
        }

        if !req.is_manager
            && !req.bypass_place_limit
            && self.config.limits.max_server_total > 0
            && self.snapshot.obelisks.len() >= self.config.limits.max_server_total
        {
            return Err(Error::PlacementDenied(format!(
                "server obelisk limit ({}) has been reached",
                self.config.limits.max_server_total
            )));
        }

        if !req.is_manager
            && !req.bypass_place_limit
            && req.benefits.max_per_player > 0
            && let Some(owner) = req.owner_uuid
        {
            let owned = self
                .snapshot
                .obelisks
                .values()
                .filter(|ws| ws.owner_uuid == Some(owner))
                .count();
            if owned >= req.benefits.max_per_player {
                return Err(Error::PlacementDenied(format!(
                    "you have reached your obelisk limit ({}/{})",
                    owned, req.benefits.max_per_player
                )));
            }
        }

        let base = &req.pos.coord;
        let top = base.above();
        if self.obelisk_at(base).is_some()
            || self.obelisk_at(&top).is_some()
            || self.link_plate_at(base).is_some()
            || self.link_plate_at(&top).is_some()
        {
            return Err(Error::PlacementDenied(
                "another obelisk or link plate already occupies this space".to_owned(),
            ));
        }

        if !req.is_manager && req.benefits.min_distance_blocks > 0 {
            let min_dist = f64::from(req.benefits.min_distance_blocks);
            for existing in self.snapshot.obelisks.values() {
                if let Some(dist) = base.horizontal_distance(&existing.pos.coord)
                    && dist < min_dist
                {
                    return Err(Error::PlacementDenied(format!(
                        "too close to obelisk '{}' ({} blocks away; minimum is {})",
                        existing.name,
                        dist.round() as u32,
                        req.benefits.min_distance_blocks
                    )));
                }
            }
        }

        let name = match req.name {
            Some(raw) if !raw.trim().is_empty() => {
                let clean = sanitize_name(&raw)?;
                if self.obelisk_by_name(&clean).is_some() {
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
        let obelisk = Obelisk {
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

        self.snapshot.obelisks.insert(id, obelisk.clone());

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
            profile.last_obelisk = Some(id);
        }

        self.commit()?;
        Ok(obelisk)
    }

    /// Records the active floating `TextDisplay` entity UUID for a obelisk.
    pub fn set_nameplate_uuid(&mut self, id: Uuid, entity_uuid: Option<Uuid>) -> Result<()> {
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if ws.nameplate_entity_uuid != entity_uuid {
            ws.nameplate_entity_uuid = entity_uuid;
            self.commit()?;
        }
        Ok(())
    }

    /// Records the active floating `TextDisplay` entity UUID for a link plate.
    pub fn set_link_plate_nameplate_uuid(
        &mut self,
        id: Uuid,
        entity_uuid: Option<Uuid>,
    ) -> Result<()> {
        let plate = self
            .snapshot
            .link_plates
            .get_mut(&id)
            .ok_or(Error::LinkPlateNotFound)?;
        if plate.nameplate_entity_uuid != entity_uuid {
            plate.nameplate_entity_uuid = entity_uuid;
            self.commit()?;
        }
        Ok(())
    }

    /// Returns whether `player_uuid` can edit attributes (rename, visibility, protection, sharing, hologram).
    #[must_use]
    pub fn can_edit(&self, ws: &Obelisk, player_uuid: Uuid, is_manager: bool) -> bool {
        is_manager || ws.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` can edit/link/toggle a Link Plate.
    #[must_use]
    pub fn can_edit_plate(&self, plate: &LinkPlate, player_uuid: Uuid, is_manager: bool) -> bool {
        is_manager || plate.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` is allowed to break/remove `ws`.
    #[must_use]
    pub fn can_break(&self, ws: &Obelisk, player_uuid: Uuid, is_manager: bool) -> bool {
        !ws.protected || is_manager || ws.owner_uuid == Some(player_uuid)
    }

    /// Returns whether `player_uuid` / `player_name` can see and warp to `ws`.
    #[must_use]
    pub fn can_see(
        &self,
        ws: &Obelisk,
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

    /// Marks `obelisk_id` as discovered by `player_uuid`. Returns `true` if this is a brand-new discovery.
    pub fn discover(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        obelisk_id: Uuid,
    ) -> Result<bool> {
        if !self.snapshot.obelisks.contains_key(&obelisk_id) {
            return Err(Error::ObeliskNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        profile.last_obelisk = Some(obelisk_id);
        let newly_discovered = if profile.discovered.contains(&obelisk_id) {
            false
        } else {
            profile.discovered.push(obelisk_id);
            true
        };
        self.commit()?;
        Ok(newly_discovered)
    }

    /// Returns visible obelisks sorted for `player_uuid` (pinned → custom order → public first → name).
    #[must_use]
    pub fn visible_obelisks_for(
        &self,
        player_uuid: Uuid,
        player_name: &str,
        is_manager: bool,
        exclude_id: Option<Uuid>,
        include_hidden: bool,
    ) -> Vec<Obelisk> {
        let profile = self.snapshot.players.get(&player_uuid);
        let public_first = self.config.general.public_first_in_gui;

        let mut list: Vec<Obelisk> = self
            .snapshot
            .obelisks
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
            .obelisks
            .get(&req.target_id)
            .ok_or(Error::ObeliskNotFound)?;

        if !self.can_see(
            target,
            req.player_uuid,
            &req.player_name,
            req.bypass.manager,
        ) {
            return Err(Error::TravelDenied(
                "you do not have access to that obelisk".to_owned(),
            ));
        }

        if !req.bypass.blacklist {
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
        if cross_dimension
            && !self.config.travel.allow_cross_dimension
            && !req.bypass.cross_dimension
        {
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
            && !req.bypass.monsters
            && req.monsters_nearby
        {
            return Err(Error::TravelDenied(
                "you cannot warp while hostile monsters are nearby".to_owned(),
            ));
        }

        if !req.bypass.cooldown
            && req.benefits.cooldown_seconds > 0
            && let Some(profile) = self.snapshot.players.get(&req.player_uuid)
            && profile.last_warp_at > 0
        {
            let elapsed = req.now_epoch.saturating_sub(profile.last_warp_at) as u64;
            if elapsed < req.benefits.cooldown_seconds {
                let remaining = req.benefits.cooldown_seconds - elapsed;
                return Err(Error::TravelDenied(format!(
                    "obelisk travel is on cooldown ({remaining}s remaining)"
                )));
            }
        }

        let distance_blocks = req
            .origin
            .horizontal_distance(&target.pos.coord)
            .map(|d| d.round() as u32);

        let xp_levels = self.compute_xp_cost_with(
            cross_dimension,
            distance_blocks,
            &req.bypass,
            req.benefits.xp_cost_multiplier,
        );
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

    /// Computes the baseline XP level cost for a potential warp (used for GUI tooltips and validation).
    #[must_use]
    pub fn compute_xp_cost(
        &self,
        cross_dimension: bool,
        distance_blocks: Option<u32>,
        bypass: &TravelBypass,
    ) -> u32 {
        self.compute_xp_cost_with(cross_dimension, distance_blocks, bypass, 1.0)
    }

    /// Computes the XP level cost after applying a role-tier multiplier to the capped base cost.
    #[must_use]
    pub fn compute_xp_cost_with(
        &self,
        cross_dimension: bool,
        distance_blocks: Option<u32>,
        bypass: &TravelBypass,
        xp_cost_multiplier: f64,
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
        let capped = if self.config.travel.xp_cost_levels_max > 0 {
            raw.min(self.config.travel.xp_cost_levels_max)
        } else {
            raw
        };
        let multiplier = if xp_cost_multiplier.is_finite() {
            xp_cost_multiplier.max(0.0)
        } else {
            1.0
        };
        (f64::from(capped) * multiplier)
            .floor()
            .min(f64::from(u32::MAX)) as u32
    }

    /// Records a completed teleport (updates player's cooldown, last obelisk, and obelisk usage counter).
    pub fn record_warp(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        target_id: Uuid,
        now_epoch: i64,
        used_lodestar: bool,
        lodestar_cooldown_seconds: u64,
    ) -> Result<()> {
        if let Some(ws) = self.snapshot.obelisks.get_mut(&target_id) {
            ws.uses = ws.uses.saturating_add(1);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        profile.last_obelisk = Some(target_id);
        profile.last_warp_at = now_epoch;
        if used_lodestar {
            profile.lodestar_cooldown_until =
                now_epoch.saturating_add(lodestar_cooldown_seconds as i64);
        }
        self.commit()?;
        Ok(())
    }

    /// Checks whether a player's Lodestar is currently on cooldown, returning remaining seconds if so.
    #[must_use]
    pub fn lodestar_remaining_cooldown(&self, player_uuid: Uuid, now_epoch: i64) -> u64 {
        self.snapshot.players.get(&player_uuid).map_or(0, |p| {
            p.lodestar_cooldown_until.saturating_sub(now_epoch).max(0) as u64
        })
    }

    /// Renames a obelisk after validating ownership and uniqueness.
    pub fn rename_obelisk(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        new_name: &str,
    ) -> Result<Obelisk> {
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can rename it".to_owned(),
            ));
        }
        let clean = sanitize_name(new_name)?;
        if let Some(existing) = self.obelisk_by_name(&clean)
            && existing.id != id
        {
            return Err(Error::DuplicateName(clean));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        ws.name = clean;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a obelisk's visibility.
    pub fn set_visibility(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        visibility: Visibility,
    ) -> Result<Obelisk> {
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can change visibility".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        ws.visibility = visibility;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a obelisk's GUI icon item registry key (normalizes `minecraft:` prefix).
    pub fn set_icon(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        icon_item: &str,
    ) -> Result<Obelisk> {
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
        // Registry keys only allow [a-z0-9_.-] in the namespace and
        // [a-z0-9_/.-] in the path (same charset Pumpkin's item argument
        // parser accepts). Reject anything else so a greedy command arg or
        // free-form Bedrock input cannot store a garbage icon string.
        let valid_key = normalized
            .split_once(':')
            .map(|(ns, path)| {
                !ns.is_empty()
                    && !path.is_empty()
                    && ns
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c))
                    && path
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_/.-".contains(c))
            })
            .unwrap_or(false);
        if !valid_key {
            return Err(Error::InvalidName(format!(
                "invalid icon item id '{normalized}': expected a registry key like minecraft:beacon"
            )));
        }
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can change its icon".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        ws.icon_item = normalized;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates a obelisk's protection flag.
    pub fn set_protected(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        protected: bool,
    ) -> Result<Obelisk> {
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can change protection".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        ws.protected = protected;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates whether a obelisk displays its floating hologram.
    pub fn set_show_hologram(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        show: bool,
    ) -> Result<Obelisk> {
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can toggle its hologram".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        ws.show_hologram = show;
        let updated = ws.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Updates whether a link plate displays its floating hologram.
    pub fn set_link_plate_show_hologram(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        show: bool,
    ) -> Result<LinkPlate> {
        let current = self
            .snapshot
            .link_plates
            .get(&id)
            .ok_or(Error::LinkPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit_plate(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the link plate owner or a manager can toggle its hologram".to_owned(),
            ));
        }
        let plate = self
            .snapshot
            .link_plates
            .get_mut(&id)
            .ok_or(Error::LinkPlateNotFound)?;
        plate.show_hologram = show;
        let updated = plate.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Adds a player username to a obelisk's `shared_with` list (case-insensitive deduplication).
    ///
    /// `max_shared_per_obelisk` is the actor's effective share cap (role tiers may override the
    /// global `[limits]` value); `bypass_share_limit` skips the cap entirely.
    pub fn share_add(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        target_player: &str,
        max_shared_per_obelisk: usize,
        bypass_share_limit: bool,
    ) -> Result<bool> {
        let clean = sanitize_name(target_player)?;
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can manage sharing".to_owned(),
            ));
        }
        let max_shared = max_shared_per_obelisk;
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if ws
            .shared_with
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&clean))
        {
            return Ok(false);
        }
        if !is_manager
            && !bypass_share_limit
            && max_shared > 0
            && ws.shared_with.len() >= max_shared
        {
            return Err(Error::AccessDenied(format!(
                "this obelisk has reached the shared-player limit ({max_shared})"
            )));
        }
        ws.shared_with.push(clean);
        self.commit()?;
        Ok(true)
    }

    /// Removes a player username from a obelisk's `shared_with` list.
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
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid
            && !self.can_edit(current, actor, is_manager)
        {
            return Err(Error::AccessDenied(
                "only the obelisk owner or a manager can manage sharing".to_owned(),
            ));
        }
        let ws = self
            .snapshot
            .obelisks
            .get_mut(&id)
            .ok_or(Error::ObeliskNotFound)?;
        let before = ws.shared_with.len();
        ws.shared_with.retain(|p| !p.eq_ignore_ascii_case(needle));
        let removed = ws.shared_with.len() != before;
        if removed {
            self.commit()?;
        }
        Ok(removed)
    }

    /// Removes a obelisk via a physical break (`can_break`: allows non-owners if unprotected).
    pub fn remove_obelisk(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<Obelisk> {
        self.remove_obelisk_inner(id, actor_uuid, is_manager, true)
    }

    /// Removes a obelisk via a remote command (`/so remove`), strictly requiring owner or manager
    /// (`can_edit`) even when the obelisk is unprotected.
    pub fn remove_obelisk_by_command(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<Obelisk> {
        self.remove_obelisk_inner(id, actor_uuid, is_manager, false)
    }

    fn remove_obelisk_inner(
        &mut self,
        id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
        allow_unprotected_non_owner: bool,
    ) -> Result<Obelisk> {
        let current = self
            .snapshot
            .obelisks
            .get(&id)
            .ok_or(Error::ObeliskNotFound)?;
        if let Some(actor) = actor_uuid {
            let allowed = if allow_unprotected_non_owner {
                self.can_break(current, actor, is_manager)
            } else {
                self.can_edit(current, actor, is_manager)
            };
            if !allowed {
                let msg = if allow_unprotected_non_owner {
                    "this obelisk is protected; only its owner or a manager can remove it"
                } else {
                    "only the obelisk owner or a manager can remove it"
                };
                return Err(Error::AccessDenied(msg.to_owned()));
            }
        }
        let removed = self
            .snapshot
            .obelisks
            .remove(&id)
            .ok_or(Error::ObeliskNotFound)?;

        for profile in self.snapshot.players.values_mut() {
            profile.discovered.retain(|x| x != &id);
            profile.hidden.retain(|x| x != &id);
            profile.pinned.retain(|x| x != &id);
            profile.custom_order.retain(|x| x != &id);
            if profile.last_obelisk == Some(id) {
                profile.last_obelisk = None;
            }
        }
        for plate in self.snapshot.link_plates.values_mut() {
            if plate.target_obelisk == Some(id) {
                plate.target_obelisk = None;
            }
        }

        self.commit()?;
        Ok(removed)
    }

    /// Hides or unhides a obelisk from a player's GUI list.
    pub fn set_hidden(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        obelisk_id: Uuid,
        hidden: bool,
    ) -> Result<()> {
        if !self.snapshot.obelisks.contains_key(&obelisk_id) {
            return Err(Error::ObeliskNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        if hidden {
            if !profile.hidden.contains(&obelisk_id) {
                profile.hidden.push(obelisk_id);
            }
        } else {
            profile.hidden.retain(|id| id != &obelisk_id);
        }
        self.commit()?;
        Ok(())
    }

    /// Removes a obelisk from a player's discovered list (and hidden/pinned/order lists).
    pub fn forget_obelisk(&mut self, player_uuid: Uuid, obelisk_id: Uuid) -> Result<bool> {
        if !self.snapshot.obelisks.contains_key(&obelisk_id) {
            return Err(Error::ObeliskNotFound);
        }
        let Some(profile) = self.snapshot.players.get_mut(&player_uuid) else {
            return Ok(false);
        };
        let before = profile.discovered.len();
        profile.discovered.retain(|id| id != &obelisk_id);
        profile.hidden.retain(|id| id != &obelisk_id);
        profile.pinned.retain(|id| id != &obelisk_id);
        profile.custom_order.retain(|id| id != &obelisk_id);
        if profile.last_obelisk == Some(obelisk_id) {
            profile.last_obelisk = None;
        }
        let removed = profile.discovered.len() != before;
        if removed {
            self.commit()?;
        }
        Ok(removed)
    }

    /// Toggles pin status for a obelisk in a player's list. Returns the new pinned state.
    pub fn toggle_pin(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        obelisk_id: Uuid,
    ) -> Result<bool> {
        if !self.snapshot.obelisks.contains_key(&obelisk_id) {
            return Err(Error::ObeliskNotFound);
        }
        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();
        let now_pinned = if let Some(pos) = profile.pinned.iter().position(|id| id == &obelisk_id) {
            profile.pinned.remove(pos);
            false
        } else {
            profile.pinned.push(obelisk_id);
            true
        };
        self.commit()?;
        Ok(now_pinned)
    }

    /// Moves a obelisk within a player's personal sort order.
    pub fn reorder_obelisk(
        &mut self,
        player_uuid: Uuid,
        username: &str,
        is_manager: bool,
        obelisk_id: Uuid,
        action: ReorderAction,
    ) -> Result<()> {
        let visible_ids: Vec<Uuid> = self
            .visible_obelisks_for(player_uuid, username, is_manager, None, true)
            .into_iter()
            .map(|w| w.id)
            .collect();
        if !visible_ids.contains(&obelisk_id) {
            return Err(Error::ObeliskNotFound);
        }

        let profile = self
            .snapshot
            .players
            .entry(player_uuid)
            .or_insert_with(|| PlayerProfile::new(player_uuid, username));
        profile.username = username.to_owned();

        // Seed custom_order from the currently displayed order so Up/Down feel immediate and intuitive.
        let mut order: Vec<Uuid> = visible_ids;
        if let Some(idx) = order.iter().position(|id| id == &obelisk_id) {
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

    /// Places a step-on Link Plate at `pos`.
    #[allow(clippy::too_many_arguments)]
    pub fn place_link_plate(
        &mut self,
        pos: DimensionPos,
        variant: LinkPlateVariant,
        owner_uuid: Option<Uuid>,
        owner_name: String,
        name: Option<String>,
        is_manager: bool,
        bypass_plate_limit: bool,
        max_link_plates_per_player: usize,
        now_epoch: i64,
    ) -> Result<LinkPlate> {
        if self.obelisk_at(&pos.coord).is_some() || self.link_plate_at(&pos.coord).is_some() {
            return Err(Error::PlacementDenied(
                "another obelisk or link plate already occupies this block".to_owned(),
            ));
        }
        if !is_manager
            && !bypass_plate_limit
            && max_link_plates_per_player > 0
            && let Some(owner) = owner_uuid
        {
            let owned = self
                .snapshot
                .link_plates
                .values()
                .filter(|p| p.owner_uuid == Some(owner))
                .count();
            if owned >= max_link_plates_per_player {
                return Err(Error::PlacementDenied(format!(
                    "you have reached your link plate limit ({owned}/{max_link_plates_per_player})"
                )));
            }
        }
        let clean_name = match name {
            Some(raw) if !raw.trim().is_empty() => sanitize_name(&raw)?,
            _ => format!("Link Plate #{}", self.snapshot.link_plates.len() + 1),
        };
        let id = Uuid::new_v4();
        let plate = LinkPlate {
            id,
            name: clean_name,
            variant,
            pos,
            owner_uuid,
            owner_name,
            target_obelisk: None,
            protected: self.config.general.default_protected,
            show_hologram: true,
            nameplate_entity_uuid: None,
            created_at: now_epoch,
        };
        self.snapshot.link_plates.insert(id, plate.clone());
        self.commit()?;
        Ok(plate)
    }

    /// Links a Link Plate to a destination Obelisk.
    pub fn link_link_plate(
        &mut self,
        plate_id: Uuid,
        target_obelisk: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<LinkPlate> {
        if !self.snapshot.obelisks.contains_key(&target_obelisk) {
            return Err(Error::ObeliskNotFound);
        }
        let plate = self
            .snapshot
            .link_plates
            .get_mut(&plate_id)
            .ok_or(Error::LinkPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && !is_manager
            && plate.owner_uuid != Some(actor)
        {
            return Err(Error::AccessDenied(
                "only the link plate owner or a manager can link it".to_owned(),
            ));
        }
        plate.target_obelisk = Some(target_obelisk);
        let updated = plate.clone();
        self.commit()?;
        Ok(updated)
    }

    /// Removes a Link Plate.
    pub fn remove_link_plate(
        &mut self,
        plate_id: Uuid,
        actor_uuid: Option<Uuid>,
        is_manager: bool,
    ) -> Result<LinkPlate> {
        let plate = self
            .snapshot
            .link_plates
            .get(&plate_id)
            .ok_or(Error::LinkPlateNotFound)?;
        if let Some(actor) = actor_uuid
            && plate.protected
            && !is_manager
            && plate.owner_uuid != Some(actor)
        {
            return Err(Error::AccessDenied(
                "this link plate is protected; only its owner or a manager can remove it"
                    .to_owned(),
            ));
        }
        let removed = self
            .snapshot
            .link_plates
            .remove(&plate_id)
            .ok_or(Error::LinkPlateNotFound)?;
        self.commit()?;
        Ok(removed)
    }

    /// Returns whether `coord` is protected against explosions.
    ///
    /// For Link Plates, the supporting block directly underneath (`coord.above()` is a protected
    /// plate) is also protected so explosions cannot pop the pressure plate off the ground.
    #[must_use]
    pub fn is_explosion_protected(&self, coord: &BlockCoord) -> bool {
        if let Some(ws) = self.obelisk_at(coord) {
            return ws.protected;
        }
        if let Some(plate) = self.link_plate_at(coord) {
            return plate.protected;
        }
        if let Some(plate) = self.link_plate_at(&coord.above()) {
            return plate.protected;
        }
        false
    }

    fn generate_unique_name(&mut self, owner_name: &str) -> String {
        let prefix = if owner_name.trim().is_empty() || owner_name.eq_ignore_ascii_case("console") {
            "Obelisk"
        } else {
            owner_name.trim()
        };
        for _ in 0..10_000 {
            self.snapshot.next_auto_index = self.snapshot.next_auto_index.saturating_add(1);
            let candidate = format!("{prefix} #{}", self.snapshot.next_auto_index);
            if self.obelisk_by_name(&candidate).is_none() {
                return candidate;
            }
        }
        format!("Obelisk {}", Uuid::new_v4().simple())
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

    fn test_service(config: Config) -> (tempfile::TempDir, ObeliskService) {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("obelisks.json");
        let svc = ObeliskService::load(path, config).expect("load service");
        (dir, svc)
    }

    fn place_req(
        cfg: &Config,
        name: Option<&str>,
        x: i32,
        owner: Uuid,
        owner_name: &str,
    ) -> PlaceCheck {
        PlaceCheck {
            name: name.map(ToOwned::to_owned),
            variant: ObeliskVariant::StoneBrick,
            pos: DimensionPos::new("minecraft:overworld", x, 64, 0, 0.0),
            icon_item: Some("minecraft:emerald_block".to_owned()),
            owner_uuid: Some(owner),
            owner_name: owner_name.to_owned(),
            is_manager: false,
            bypass_place_limit: false,
            bypass_blacklist: false,
            benefits: cfg.base_benefits(),
            now_epoch: 1_000,
        }
    }

    #[test]
    fn placement_enforces_distance_limits_and_blacklist() {
        let mut cfg = Config::default();
        cfg.limits.max_per_player = 2;
        cfg.limits.min_distance_blocks = 32;
        cfg.limits.blacklisted_dimensions = vec!["minecraft:the_end".to_owned()];
        let (_dir, mut svc) = test_service(cfg.clone());

        let alice = Uuid::new_v4();
        let ws1 = svc
            .place_obelisk(place_req(&cfg, Some("Spawn"), 0, alice, "Alice"))
            .expect("first placement succeeds");
        assert_eq!(ws1.name, "Spawn");
        assert_eq!(ws1.icon_item, "minecraft:emerald_block");

        // Too close (< 32 blocks)
        let err = svc
            .place_obelisk(place_req(&cfg, Some("TooClose"), 10, alice, "Alice"))
            .expect_err("min distance blocks placement");
        assert!(err.to_string().contains("too close"));

        // Second valid placement
        svc.place_obelisk(place_req(&cfg, Some("Farm"), 100, alice, "Alice"))
            .expect("second placement succeeds");

        // Third exceeds per-player cap
        let err = svc
            .place_obelisk(place_req(&cfg, Some("Mine"), 200, alice, "Alice"))
            .expect_err("limit exceeded");
        assert!(err.to_string().contains("limit"));

        // Blacklisted dimension denied for normal player, allowed for manager
        let mut end_req = place_req(&cfg, Some("EndHub"), 0, alice, "Alice");
        end_req.pos = DimensionPos::new("minecraft:the_end", 0, 64, 0, 0.0);
        assert!(svc.place_obelisk(end_req.clone()).is_err());
        end_req.is_manager = true;
        svc.place_obelisk(end_req)
            .expect("manager bypasses blacklist & limit");
    }

    #[test]
    fn visibility_discovery_sharing_and_manager_access() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let carol = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("Citadel"), 0, alice, "Alice"))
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
        svc.share_add(
            ws.id,
            Some(alice),
            false,
            "bob",
            cfg.limits.max_shared_per_obelisk,
            false,
        )
        .expect("share add");
        let ws = svc.get_obelisk(ws.id).expect("exists").clone();
        assert!(svc.can_see(&ws, bob, "Bob", false));
        assert!(!svc.can_see(&ws, carol, "Carol", false));

        // Switch to Public: Carol sees it immediately
        let ws = svc
            .set_visibility(ws.id, Some(alice), false, Visibility::Public)
            .expect("set public");
        assert!(svc.can_see(&ws, carol, "Carol", false));

        // Non-owner cannot edit or remove protected obelisk
        assert!(
            svc.rename_obelisk(ws.id, Some(bob), false, "Stolen")
                .is_err()
        );
        assert!(svc.remove_obelisk(ws.id, Some(bob), false).is_err());
        assert!(svc.is_explosion_protected(&ws.pos.coord));
        assert!(svc.is_explosion_protected(&ws.pos.coord.above()));
    }

    #[test]
    fn travel_evaluates_xp_scaling_combat_monsters_cooldown_and_bypasses() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("Outpost"), 2_500, alice, "Alice"))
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
            benefits: cfg.base_benefits(),
        };

        // 2500 blocks -> floor(2500/1000) * 1 = 2 levels
        let cost = svc.evaluate_travel(&base_req()).expect("travel ok");
        assert_eq!(cost.xp_levels, 2);
        assert!(!cost.cross_dimension);

        // Insufficient XP denied
        let mut low_xp = base_req();
        low_xp.player_xp_levels = 1;
        assert!(svc.evaluate_travel(&low_xp).is_err());

        // Activator waives XP cost
        low_xp.bypass.item_waives_xp = true;
        assert_eq!(
            svc.evaluate_travel(&low_xp)
                .expect("activator free")
                .xp_levels,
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
        svc.record_warp(
            alice,
            "Alice",
            ws.id,
            2_000,
            true,
            cfg.travel.lodestar_cooldown_seconds,
        )
        .expect("record");
        let mut too_soon = base_req();
        too_soon.now_epoch = 2_002;
        assert!(svc.evaluate_travel(&too_soon).is_err());
        assert_eq!(svc.lodestar_remaining_cooldown(alice, 2_010), 50);
    }

    #[test]
    fn role_tier_benefits_override_travel_and_placement_numbers() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("Hub"), 0, alice, "Alice"))
            .expect("place");

        // Simulate a role tier: half XP cost, no warp cooldown, tighter spacing.
        let mut tier = cfg.base_benefits();
        tier.xp_cost_multiplier = 0.5;
        tier.cooldown_seconds = 0;
        tier.min_distance_blocks = 4;

        let req = |now_epoch: i64| TravelRequest {
            player_uuid: alice,
            player_name: "Alice".to_owned(),
            origin: BlockCoord::new("minecraft:overworld", 2_500, 64, 0),
            target_id: ws.id,
            player_xp_levels: 10,
            monsters_nearby: false,
            last_damaged_at: 0,
            now_epoch,
            bypass: TravelBypass::default(),
            benefits: tier,
        };

        // 2500 blocks -> base 2 levels, halved to 1 by the tier multiplier.
        let cost = svc.evaluate_travel(&req(2_000)).expect("travel ok");
        assert_eq!(cost.xp_levels, 1);

        // Zero tier cooldown allows an immediate re-warp after recording one.
        svc.record_warp(
            alice,
            "Alice",
            ws.id,
            2_000,
            false,
            cfg.travel.lodestar_cooldown_seconds,
        )
        .expect("record");
        assert!(svc.evaluate_travel(&req(2_001)).is_ok());

        // Global spacing (32) still applies to baseline benefits...
        let mut base_near = place_req(&cfg, Some("BaseNear"), 10, alice, "Alice");
        base_near.benefits = cfg.base_benefits();
        assert!(svc.place_obelisk(base_near).is_err());

        // ...but the tier's tighter spacing (4) allows the same spot.
        let mut tier_near = place_req(&cfg, Some("TierNear"), 10, alice, "Alice");
        tier_near.benefits = tier;
        assert!(svc.place_obelisk(tier_near).is_ok());

        // A tier cap below the global cap blocks further placements.
        let mut capped = tier;
        capped.max_per_player = 2;
        let mut tier_capped = place_req(&cfg, Some("TierCapped"), 500, alice, "Alice");
        tier_capped.benefits = capped;
        let err = svc.place_obelisk(tier_capped).expect_err("tier cap");
        assert!(err.to_string().contains("limit"));

        // The same spot stays placeable under baseline benefits (global cap 10).
        let mut base_far = place_req(&cfg, Some("BaseFar"), 500, alice, "Alice");
        base_far.benefits = cfg.base_benefits();
        assert!(svc.place_obelisk(base_far).is_ok());
    }

    #[test]
    fn sorting_pinning_hiding_reordering_link_plates_and_atomic_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("obelisks.json");
        let alice = Uuid::new_v4();
        let cfg = Config::default();

        {
            let mut svc = ObeliskService::load(path.clone(), cfg.clone()).expect("load");
            let a = svc
                .place_obelisk(place_req(&cfg, Some("Alpha"), 0, alice, "Alice"))
                .expect("a");
            let b = svc
                .place_obelisk(place_req(&cfg, Some("Beta"), 100, alice, "Alice"))
                .expect("b");
            let c = svc
                .place_obelisk(place_req(&cfg, Some("Gamma"), 200, alice, "Alice"))
                .expect("c");

            // Pin Gamma -> appears first
            assert!(svc.toggle_pin(alice, "Alice", c.id).expect("pin"));
            let list = svc.visible_obelisks_for(alice, "Alice", false, None, false);
            assert_eq!(list[0].id, c.id);

            // Hide Beta -> omitted unless include_hidden=true
            svc.set_hidden(alice, "Alice", b.id, true).expect("hide");
            let list = svc.visible_obelisks_for(alice, "Alice", false, None, false);
            assert_eq!(list.len(), 2);
            assert!(list.iter().all(|w| w.id != b.id));

            // Warp plate linked to Alpha
            let plate = svc
                .place_link_plate(
                    DimensionPos::new("minecraft:overworld", 50, 64, 50, 90.0),
                    LinkPlateVariant::Gold,
                    Some(alice),
                    "Alice".to_owned(),
                    Some("Hub Pad".to_owned()),
                    false,
                    false,
                    cfg.limits.max_link_plates_per_player,
                    1_000,
                )
                .expect("plate");
            assert_eq!(plate.variant, LinkPlateVariant::Gold);
            assert!(plate.show_hologram);
            svc.link_link_plate(plate.id, a.id, Some(alice), false)
                .expect("link");
            assert!(svc.is_explosion_protected(&plate.pos.coord));
            assert!(svc.is_explosion_protected(&plate.pos.coord.below()));
        }

        // Reload from disk and verify full fidelity
        let reloaded = ObeliskService::load(path, Config::default()).expect("reload");
        assert_eq!(reloaded.obelisk_count(), 3);
        assert_eq!(reloaded.link_plate_count(), 1);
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
        assert_eq!(parsed.limits.max_link_plates_per_player, 10);
        assert_eq!(parsed.limits.max_shared_per_obelisk, 25);
        assert!(parsed.travel.activators_waive_xp);
        assert!(!parsed.travel.link_plates_cost_xp);
        assert!(parsed.travel.enable_particles);
        assert!(parsed.travel.enable_sounds);
    }

    #[test]
    fn enforces_link_plate_and_shared_player_limits() {
        let mut cfg = Config::default();
        cfg.limits.max_link_plates_per_player = 1;
        cfg.limits.max_shared_per_obelisk = 1;
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("Citadel"), 0, alice, "Alice"))
            .expect("place");
        assert!(
            svc.share_add(
                ws.id,
                Some(alice),
                false,
                "Bob",
                cfg.limits.max_shared_per_obelisk,
                false
            )
            .expect("share 1")
        );
        assert!(
            !svc.share_add(
                ws.id,
                Some(alice),
                false,
                "bob",
                cfg.limits.max_shared_per_obelisk,
                false
            )
            .expect("dedup share")
        );
        let err = svc
            .share_add(
                ws.id,
                Some(alice),
                false,
                "Charlie",
                cfg.limits.max_shared_per_obelisk,
                false,
            )
            .expect_err("over limit");
        assert!(err.to_string().contains("shared-player limit (1)"));
        // Manager bypasses share cap
        assert!(
            svc.share_add(
                ws.id,
                Some(alice),
                true,
                "Charlie",
                cfg.limits.max_shared_per_obelisk,
                false
            )
            .expect("manager share")
        );
        // bypass_share_limit overrides the cap for non-managers
        assert!(
            svc.share_add(
                ws.id,
                Some(alice),
                false,
                "Dave",
                cfg.limits.max_shared_per_obelisk,
                true
            )
            .expect("bypass share limit")
        );

        let _p1 = svc
            .place_link_plate(
                DimensionPos::new("minecraft:overworld", 10, 64, 10, 0.0),
                LinkPlateVariant::Blackstone,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                false,
                cfg.limits.max_link_plates_per_player,
                1_000,
            )
            .expect("plate 1");
        let err = svc
            .place_link_plate(
                DimensionPos::new("minecraft:overworld", 12, 64, 10, 0.0),
                LinkPlateVariant::Oak,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                false,
                cfg.limits.max_link_plates_per_player,
                1_001,
            )
            .expect_err("over plate limit");
        assert!(err.to_string().contains("link plate limit (1/1)"));
        // Manager / bypass_plate_limit overrides cap
        assert!(
            svc.place_link_plate(
                DimensionPos::new("minecraft:overworld", 14, 64, 10, 0.0),
                LinkPlateVariant::Stone,
                Some(alice),
                "Alice".to_owned(),
                None,
                true,
                false,
                cfg.limits.max_link_plates_per_player,
                1_002,
            )
            .is_ok()
        );
        assert!(
            svc.place_link_plate(
                DimensionPos::new("minecraft:overworld", 16, 64, 10, 0.0),
                LinkPlateVariant::Warped,
                Some(alice),
                "Alice".to_owned(),
                None,
                false,
                true,
                cfg.limits.max_link_plates_per_player,
                1_003,
            )
            .is_ok()
        );
    }

    #[test]
    fn set_icon_normalizes_validates_and_checks_ownership() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("Beacon Hub"), 0, alice, "Alice"))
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

        // Garbage input (e.g. greedy command arg swallowing extra words) is rejected.
        assert!(
            svc.set_icon(ws.id, Some(alice), false, "total garbage item")
                .is_err()
        );
        assert!(
            svc.set_icon(ws.id, Some(alice), false, "minecraft:total garbage")
                .is_err()
        );
        assert!(svc.set_icon(ws.id, Some(alice), false, ":beacon").is_err());
        assert!(
            svc.set_icon(ws.id, Some(alice), false, "minecraft:")
                .is_err()
        );
        // Valid namespaced and plain keys still pass.
        let updated = svc
            .set_icon(ws.id, Some(alice), false, "minecraft:chiseled_stone_bricks")
            .expect("namespaced icon");
        assert_eq!(updated.icon_item, "minecraft:chiseled_stone_bricks");
    }

    #[test]
    fn auto_generated_names_never_collide_with_recently_broken_obelisk() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();

        let ws1 = svc
            .place_obelisk(place_req(&cfg, None, 0, alice, "Alice"))
            .expect("first auto-named");
        assert_eq!(ws1.name, "Alice #1");

        svc.remove_obelisk(ws1.id, Some(alice), false)
            .expect("remove ws1");

        // Next unnamed placement advances to #2 instead of colliding with dropped "Alice #1"
        let ws2 = svc
            .place_obelisk(place_req(&cfg, None, 0, alice, "Alice"))
            .expect("second auto-named");
        assert_eq!(ws2.name, "Alice #2");

        // Re-placing the dropped "Alice #1" succeeds without duplicate-name collision
        let ws1_replaced = svc
            .place_obelisk(place_req(&cfg, Some("Alice #1"), 100, alice, "Alice"))
            .expect("re-place dropped Alice #1");
        assert_eq!(ws1_replaced.name, "Alice #1");
    }

    #[test]
    fn remote_command_remove_requires_owner_even_when_unprotected() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let mod_user = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("OpenCamp"), 0, alice, "Alice"))
            .expect("place");
        let ws = svc
            .set_protected(ws.id, Some(alice), false, false)
            .expect("unprotect");
        assert!(!ws.protected);
        assert!(svc.can_break(&ws, bob, false));
        assert!(!svc.can_edit(&ws, bob, false));

        // Remote command removal MUST deny non-owner even when unprotected.
        let err = svc
            .remove_obelisk_by_command(ws.id, Some(bob), false)
            .expect_err("non-owner remote remove denied");
        assert!(err.to_string().contains("owner or a manager"));

        // Non-owner cannot probe Private names via rename duplicate check.
        let secret = svc
            .place_obelisk(place_req(&cfg, Some("SecretVault"), 100, alice, "Alice"))
            .expect("place secret");
        let secret = svc
            .set_visibility(secret.id, Some(alice), false, Visibility::Private)
            .expect("private");
        assert!(!svc.can_see(&secret, bob, "Bob", false));
        assert!(svc.can_see(&secret, mod_user, "Mod", true));
        let rename_err = svc
            .rename_obelisk(ws.id, Some(bob), false, "SecretVault")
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
        assert!(
            svc.share_add(
                ws.id,
                Some(bob),
                false,
                "Carol",
                cfg.limits.max_shared_per_obelisk,
                false
            )
            .is_err()
        );
        assert!(svc.share_remove(ws.id, Some(bob), false, "Carol").is_err());

        assert!(svc.set_icon(ws.id, Some(mod_user), true, "beacon").is_ok());
        assert!(
            svc.share_add(
                ws.id,
                Some(mod_user),
                true,
                "Carol",
                cfg.limits.max_shared_per_obelisk,
                false
            )
            .expect("manager share")
        );

        // Physical break of unprotected obelisk IS allowed for non-owner.
        let broken = svc
            .remove_obelisk(ws.id, Some(bob), false)
            .expect("physical break allowed when unprotected");
        assert_eq!(broken.name, "OpenCamp");

        // Manager can remotely remove another player's protected obelisk.
        let removed = svc
            .remove_obelisk_by_command(secret.id, Some(mod_user), true)
            .expect("manager remote remove allowed");
        assert_eq!(removed.name, "SecretVault");
    }

    #[test]
    fn hologram_toggles_and_legacy_link_plate_deserialization() {
        let cfg = Config::default();
        let (_dir, mut svc) = test_service(cfg.clone());
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let ws = svc
            .place_obelisk(place_req(&cfg, Some("HoloGate"), 0, alice, "Alice"))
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
            .place_link_plate(
                DimensionPos::new("minecraft:overworld", 10, 64, 10, 0.0),
                LinkPlateVariant::Crimson,
                Some(alice),
                "Alice".to_owned(),
                Some("Crimson Pad".to_owned()),
                false,
                false,
                cfg.limits.max_link_plates_per_player,
                1_000,
            )
            .expect("plate");
        assert!(plate.show_hologram);
        assert!(
            svc.set_link_plate_show_hologram(plate.id, Some(bob), false, false)
                .is_err()
        );
        let plate = svc
            .set_link_plate_show_hologram(plate.id, Some(alice), false, false)
            .expect("hide plate holo");
        assert!(!plate.show_hologram);
        svc.link_link_plate(plate.id, ws.id, Some(alice), false)
            .expect("link");
        assert_eq!(svc.link_plates_targeting(ws.id).len(), 1);

        // Legacy LinkPlate JSON lacking variant / show_hologram / nameplate_entity_uuid deserializes cleanly.
        let legacy_json = r#"{
            "id": "00000000-0000-0000-0000-000000000001",
            "name": "Old Pad",
            "pos": { "coord": { "world": "minecraft:overworld", "x": 1, "y": 64, "z": 1 }, "yaw": 0.0 },
            "owner_uuid": null,
            "owner_name": "console",
            "target_obelisk": null,
            "protected": true,
            "created_at": 100
        }"#;
        let legacy: LinkPlate = serde_json::from_str(legacy_json).expect("legacy parse");
        assert_eq!(legacy.variant, LinkPlateVariant::Blackstone);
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
