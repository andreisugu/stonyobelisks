//! Shared adapter runtime: thread-safe core service, UI session state, warmups, and teleport execution.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::common::{BlockPos, Position};
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::{EntityType, Server, TextComponent};
use stonyobelisks_core::config::PolicyConfig;
use stonyobelisks_core::{
    BlockCoord, Config, EffectiveBenefits, Error, Obelisk, ObeliskService, Result, TravelBypass,
    TravelRequest,
};
use uuid::Uuid;

use crate::monument;
use crate::ui::BedrockManageFields;
use crate::{
    ADMIN_PERM, ALL_STATIC_PERMS, BYPASS_BLACKLIST_PERM, BYPASS_COMBAT_PERM, BYPASS_COOLDOWN_PERM,
    BYPASS_COST_PERM, BYPASS_CROSS_DIMENSION_PERM, BYPASS_DIMENSION_PERM, BYPASS_LIMIT_PERM,
    BYPASS_MONSTERS_PERM, BYPASS_PLACE_LIMIT_PERM, BYPASS_PLATE_LIMIT_PERM,
    BYPASS_SHARE_LIMIT_PERM, BYPASS_WARMUP_PERM, COMMAND_MENU_PERM, COMMAND_WARP_PERM,
    EDIT_PROTECTION_PERM, EDIT_SHARE_PERM, EDIT_VISIBILITY_PERM, MANAGE_PERM, USE_PERM,
    VISIBILITY_PUBLIC_PERM,
};

/// Active Chest GUI state for one Java player.
#[derive(Debug, Clone)]
pub struct GuiSession {
    /// Physical Obelisk the player opened the GUI from (`None` if opened via Lodestar / activator / `/so`).
    pub source_obelisk: Option<Uuid>,
    /// Optional Link Plate being linked by this GUI session.
    pub linking_plate: Option<Uuid>,
    /// Whether this GUI was opened via a Lodestar (triggers Lodestar cooldown on warp).
    pub used_lodestar: bool,
    /// Whether this GUI was opened via a Gilded Eye (consumes one activator + waives XP on warp).
    pub used_gilded_eye: bool,
    /// Current 1-indexed page number.
    pub page: usize,
    /// Total pages available in this GUI view.
    pub total_pages: usize,
    /// Obelisk UUIDs rendered in slots `0..items.len()` on the current page.
    pub slot_targets: Vec<Uuid>,
    /// Whether the player can manage `source_obelisk`.
    pub can_manage_source: bool,
    /// Whether the player can change visibility (`stonyobelisks:edit.visibility`).
    pub can_edit_visibility: bool,
    /// Whether the player can toggle protection (`stonyobelisks:edit.protection`).
    pub can_edit_protection: bool,
    /// Whether the player can manage shares (`stonyobelisks:edit.share`).
    pub can_edit_share: bool,
    /// When `Some((page, variant_idx))`, this GUI displays the read-only recipe viewer (pages `1..=6`).
    pub recipe_view: Option<(usize, usize)>,
}

/// Active Bedrock Form state keyed by Pumpkin's returned form ID.
#[derive(Debug, Clone)]
pub struct BedrockSession {
    /// Player UUID who owns this form.
    pub player_uuid: Uuid,
    /// Action variant expected when the form submits.
    pub kind: BedrockFormKind,
}

/// State of one Bedrock destination list.
#[derive(Debug, Clone, Copy)]
pub struct BedrockListView {
    /// Physical source obelisk (if any).
    pub source_obelisk: Option<Uuid>,
    /// Optional Link Plate being linked.
    pub linking_plate: Option<Uuid>,
    /// Opened via Lodestar.
    pub used_lodestar: bool,
    /// Opened via Gilded Eye.
    pub used_gilded_eye: bool,
    /// Current page (0-based) of the paginated destination list.
    pub page: usize,
    /// Whether tapping a destination pins/unpins it instead of warping.
    pub pin_mode: bool,
}

/// Variants of Bedrock forms we open.
#[derive(Debug, Clone)]
pub enum BedrockFormKind {
    /// Main obelisk list with optional navigation, pin, manage and hologram buttons.
    ObeliskList {
        /// What the list is showing, reused to reopen or page it.
        view: BedrockListView,
        /// Destination IDs corresponding to button indices `0..targets.len()` on this page.
        targets: Vec<Uuid>,
        /// Whether a `Prev Page` button is shown after the targets.
        has_prev_button: bool,
        /// Whether a `Next Page` button is shown after the targets/prev button.
        has_next_button: bool,
        /// Whether a button toggles pin mode.
        has_pin_button: bool,
        /// Whether a button opens the owner/manager editor form.
        has_manage_button: bool,
        /// Whether a final button toggles the linking Link Plate's hologram.
        has_plate_hologram_button: bool,
    },
    /// Owner/manager CustomForm editing a specific obelisk's name, visibility, protection, hologram, share list, and icon.
    ManageObelisk {
        /// Obelisk being edited.
        obelisk_id: Uuid,
        /// Which permission-dependent controls the form showed.
        fields: BedrockManageFields,
    },
    /// Browsable recipe reference: category list, variant lists, and per-item detail pages.
    RecipeViewer {
        /// Which page of the recipe browser this form shows.
        page: RecipePage,
    },
}

/// Pages of the Bedrock recipe browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipePage {
    /// The 6 category buttons.
    Categories,
    /// List of all 20 obelisk variants.
    ObeliskVariants,
    /// List of all 17 link plate variants.
    PlateVariants,
    /// Detail page for one obelisk variant (index into `ObeliskVariant::ALL`).
    ObeliskDetail(usize),
    /// Detail page for one link plate variant (index into `LinkPlateVariant::ALL`).
    PlateDetail(usize),
    /// Detail page for the Lodestar.
    LodestarDetail,
    /// Detail page for the Gilded Eye.
    GildedEyeDetail,
    /// Detail page for the Recall Shard.
    RecallShardDetail,
    /// Detail page for the Bound Pearl.
    BoundPearlDetail,
}

/// Native Sign Editor prompt opened from the Java Chest GUI toolbar (Rename / Share).
#[derive(Debug, Clone)]
pub struct SignPrompt {
    /// Obelisk being modified.
    pub obelisk_id: Uuid,
    /// What submitting the sign should do.
    pub action: SignPromptAction,
    /// Canonical world/dimension key hosting the transient `oak_sign` block.
    pub world_key: String,
    /// Coordinates of the transient `oak_sign` block (always chosen in `air` and restored to `air`).
    pub fake_pos: BlockPos,
    /// Expiration timestamp in Unix epoch seconds.
    pub expires_at: i64,
}

/// Action to execute when a player submits a `SignPrompt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignPromptAction {
    /// Rename the obelisk to the combined sign lines.
    Rename,
    /// Add or remove (`-name`) usernames entered across sign lines / comma-separated tokens.
    Share,
}

/// Scheduled teleport awaiting stand-still warmup completion.
#[derive(Debug, Clone)]
pub struct PendingWarmup {
    /// Destination Obelisk UUID.
    pub target_id: Uuid,
    /// Origin coordinates captured when warmup began (moving cancels).
    pub origin_pos: Position,
    /// Unix epoch seconds when the teleport executes.
    pub execute_at: i64,
    /// Whether opened via Lodestar.
    pub used_lodestar: bool,
    /// Whether opened via Gilded Eye / Return / Bound Pearl (waives XP).
    pub item_waives_xp: bool,
}

/// Snapshot of plain (untagged) inventory counts captured when opening a Crafting Table,
/// used to restore custom components/PDC dropped by Pumpkin's `OwnedRecipeResult`.
#[derive(Debug, Clone, Default)]
pub struct CraftingSession {
    /// Baseline counts of plain (non-StonyObelisks) items in the player's 36 main slots + cursor.
    pub baseline_plain: HashMap<String, u32>,
    /// Most recently observed plain inventory counts (used to detect newly crafted plain outputs
    /// even for self-ingredient recipes such as Paper -> Gilded Eye or Lodestone -> Andesite Obelisk).
    pub last_plain: HashMap<String, u32>,
    /// Whether the crafting player is connected via Bedrock Edition (which bypasses `CraftItemEvent`).
    pub is_bedrock: bool,
    /// Monotonic counter incremented when a Java `CraftItemEvent` schedules a delayed upgrade,
    /// so `OnInventoryClose` avoids double-upgrading or leaving an orphaned tick task.
    pub java_pending_upgrades: u32,
}

/// Shared runtime state held inside `Arc<Runtime>`.
pub struct Runtime {
    /// Pumpkin server handle.
    pub server: Server,
    /// Plugin data directory (`plugins/stonyobelisks/`).
    pub data_dir: PathBuf,
    /// Policy settings captured when permissions were registered at `on_load`.
    pub boot_policy: PolicyConfig,
    /// Core domain & persistence service (never hold this lock across `.await`).
    pub service: Mutex<ObeliskService>,
    /// Open Chest GUI sessions keyed by player UUID.
    pub guis: Mutex<HashMap<Uuid, GuiSession>>,
    /// Players currently transitioning between GUI screens (prevents `OnInventoryClose` from wiping the new session).
    pub opening_gui: Mutex<HashSet<Uuid>>,
    /// Open Bedrock form sessions keyed by form ID.
    pub bedrock_forms: Mutex<HashMap<u32, BedrockSession>>,
    /// Pending Java Sign Editor prompts keyed by player UUID.
    pub sign_prompts: Mutex<HashMap<Uuid, SignPrompt>>,
    /// Active Crafting Table snapshots keyed by player UUID.
    pub crafting_sessions: Mutex<HashMap<Uuid, CraftingSession>>,
    /// Last combat damage timestamp (epoch secs) keyed by player UUID.
    pub combat_tags: Mutex<HashMap<Uuid, i64>>,
    /// Last Link Plate trigger timestamp (epoch secs) keyed by player UUID.
    pub plate_cooldowns: Mutex<HashMap<Uuid, i64>>,
    /// Per-player debounce timestamp (epoch ms) for Bound Pearl binding.
    pub bind_debounce_ms: Mutex<HashMap<Uuid, u128>>,
    /// Per-player debounce timestamp (epoch ms) for travel-item use, so a
    /// cancelled block click retried by the client as an air click is ignored.
    pub use_debounce_ms: Mutex<HashMap<Uuid, u128>>,
    /// Active stand-still teleport warmups keyed by player UUID.
    pub warmups: Mutex<HashMap<Uuid, PendingWarmup>>,
}

impl Runtime {
    /// Creates a new `Runtime` backed by `<data_dir>/obelisks.json`.
    pub fn new(server: Server, config: Config, data_dir: PathBuf) -> Result<Self> {
        let store_path = data_dir.join("obelisks.json");
        let boot_policy = config.policy.clone();
        let service = ObeliskService::load(store_path, config)?;
        Ok(Self {
            server,
            data_dir,
            boot_policy,
            service: Mutex::new(service),
            guis: Mutex::new(HashMap::new()),
            opening_gui: Mutex::new(HashSet::new()),
            bedrock_forms: Mutex::new(HashMap::new()),
            sign_prompts: Mutex::new(HashMap::new()),
            crafting_sessions: Mutex::new(HashMap::new()),
            combat_tags: Mutex::new(HashMap::new()),
            plate_cooldowns: Mutex::new(HashMap::new()),
            bind_debounce_ms: Mutex::new(HashMap::new()),
            use_debounce_ms: Mutex::new(HashMap::new()),
            warmups: Mutex::new(HashMap::new()),
        })
    }

    /// Current Unix timestamp in seconds.
    #[must_use]
    pub fn now_epoch() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    /// Current Unix timestamp in milliseconds.
    #[must_use]
    pub fn now_millis() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    }

    /// Formats a domain error with consistent sentence-case capitalization and punctuation.
    #[must_use]
    pub fn format_error(err: &Error) -> String {
        let raw = err.to_string();
        let mut chars = raw.chars();
        let mut out = match chars.next() {
            Some(first) => {
                let mut s = first.to_uppercase().to_string();
                s.push_str(chars.as_str());
                s
            }
            None => return "An unknown error occurred.".to_owned(),
        };
        if !out.ends_with(['.', '!', '?']) {
            out.push('.');
        }
        out
    }

    /// Converts a Pumpkin `Player`'s UUID to `uuid::Uuid`.
    #[must_use]
    pub fn uuid_of(player: &Player) -> Uuid {
        monument::from_wit_uuid(player.get_id())
    }

    /// Sends a prefixed `&`-formatted system message to a player.
    pub fn send_player(player: &Player, msg: &str) {
        player.send_system_message(TextComponent::from_legacy_string_with_code(msg, '&'), false);
    }

    /// Sends an actionbar notification to a player.
    pub fn send_actionbar(player: &Player, msg: &str) {
        player.show_actionbar(TextComponent::from_legacy_string_with_code(msg, '&'));
    }

    /// Checks whether a player holds a policy-backed permission, honoring both live
    /// permission plugins (StonyPerms / Pumpkin) and hot-reloaded `[policy]` changes.
    pub async fn has_policy_perm(
        &self,
        player: &Player,
        node: &str,
        current_allow: bool,
        boot_allow: bool,
    ) -> bool {
        if self.is_manager(player).await {
            return true;
        }
        if current_allow == boot_allow {
            return player.has_permission(node.to_owned()).await;
        }
        if current_allow {
            // Hot-reloaded false -> true: allow unless explicitly denied by permission plugin or `use` is revoked.
            player.has_permission_set(node) != Some(false)
                && player.has_permission(USE_PERM.to_owned()).await
        } else {
            // Hot-reloaded true -> false: deny unless explicitly granted by permission plugin.
            player.has_permission_set(node) == Some(true)
        }
    }

    /// Checks `stonyobelisks:command.warp` with `[policy].allow_command_warp`.
    pub async fn can_command_warp(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_command_warp)
            .unwrap_or(self.boot_policy.allow_command_warp);
        self.has_policy_perm(
            player,
            COMMAND_WARP_PERM,
            current,
            self.boot_policy.allow_command_warp,
        )
        .await
    }

    /// Checks `stonyobelisks:command.menu` with `[policy].allow_command_menu`.
    pub async fn can_command_menu(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_command_menu)
            .unwrap_or(self.boot_policy.allow_command_menu);
        self.has_policy_perm(
            player,
            COMMAND_MENU_PERM,
            current,
            self.boot_policy.allow_command_menu,
        )
        .await
    }

    /// Checks `stonyobelisks:visibility.public` with `[policy].allow_public_visibility`.
    pub async fn can_public_visibility(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_public_visibility)
            .unwrap_or(self.boot_policy.allow_public_visibility);
        self.has_policy_perm(
            player,
            VISIBILITY_PUBLIC_PERM,
            current,
            self.boot_policy.allow_public_visibility,
        )
        .await
    }

    /// Checks `stonyobelisks:edit.visibility` with `[policy].allow_edit_visibility`.
    pub async fn can_edit_visibility(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_edit_visibility)
            .unwrap_or(self.boot_policy.allow_edit_visibility);
        self.has_policy_perm(
            player,
            EDIT_VISIBILITY_PERM,
            current,
            self.boot_policy.allow_edit_visibility,
        )
        .await
    }

    /// Checks `stonyobelisks:edit.protection` with `[policy].allow_edit_protection`.
    pub async fn can_edit_protection(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_edit_protection)
            .unwrap_or(self.boot_policy.allow_edit_protection);
        self.has_policy_perm(
            player,
            EDIT_PROTECTION_PERM,
            current,
            self.boot_policy.allow_edit_protection,
        )
        .await
    }

    /// Checks `stonyobelisks:edit.share` with `[policy].allow_edit_share`.
    pub async fn can_edit_share(&self, player: &Player) -> bool {
        let current = self
            .service
            .lock()
            .map(|s| s.config().policy.allow_edit_share)
            .unwrap_or(self.boot_policy.allow_edit_share);
        self.has_policy_perm(
            player,
            EDIT_SHARE_PERM,
            current,
            self.boot_policy.allow_edit_share,
        )
        .await
    }

    /// Returns `(enable_particles, enable_sounds)` from active config.
    #[must_use]
    pub fn fx_flags(&self) -> (bool, bool) {
        self.service
            .lock()
            .map(|s| {
                let t = &s.config().travel;
                (t.enable_particles, t.enable_sounds)
            })
            .unwrap_or((true, true))
    }

    /// Returns whether activators waive XP level costs according to active config.
    #[must_use]
    pub fn activators_waive_xp(&self) -> bool {
        self.service
            .lock()
            .map(|s| s.config().travel.activators_waive_xp)
            .unwrap_or(true)
    }

    /// Returns whether stepping on Link Plates charges XP levels according to active config.
    #[must_use]
    pub fn link_plates_cost_xp(&self) -> bool {
        self.service
            .lock()
            .map(|s| s.config().travel.link_plates_cost_xp)
            .unwrap_or(false)
    }

    /// Checks whether a player holds manager/admin privileges (either via `[policy].managers` or permissions).
    pub async fn is_manager(&self, player: &Player) -> bool {
        let listed = self
            .service
            .lock()
            .is_ok_and(|s| s.config().policy.is_manager(&player.get_name()));
        listed
            || player.has_permission(MANAGE_PERM.to_owned()).await
            || player.has_permission(ADMIN_PERM.to_owned()).await
    }

    /// Resolves all travel permission bypass flags for `player`.
    pub async fn travel_bypass_for(&self, player: &Player, item_waives_xp: bool) -> TravelBypass {
        let manager = self.is_manager(player).await;
        let dimension_alias = player
            .has_permission(BYPASS_DIMENSION_PERM.to_owned())
            .await;
        TravelBypass {
            cost: manager || player.has_permission(BYPASS_COST_PERM.to_owned()).await,
            cooldown: manager || player.has_permission(BYPASS_COOLDOWN_PERM.to_owned()).await,
            warmup: manager || player.has_permission(BYPASS_WARMUP_PERM.to_owned()).await,
            cross_dimension: manager
                || dimension_alias
                || player
                    .has_permission(BYPASS_CROSS_DIMENSION_PERM.to_owned())
                    .await,
            blacklist: manager
                || dimension_alias
                || player
                    .has_permission(BYPASS_BLACKLIST_PERM.to_owned())
                    .await,
            combat: manager || player.has_permission(BYPASS_COMBAT_PERM.to_owned()).await,
            monsters: manager || player.has_permission(BYPASS_MONSTERS_PERM.to_owned()).await,
            manager,
            item_waives_xp,
        }
    }

    /// Checks whether a player bypasses per-player and server-wide Obelisk caps.
    pub async fn bypasses_place_limit(&self, player: &Player) -> bool {
        self.is_manager(player).await
            || player
                .has_permission(BYPASS_PLACE_LIMIT_PERM.to_owned())
                .await
            || player.has_permission(BYPASS_LIMIT_PERM.to_owned()).await
    }

    /// Checks whether a player bypasses the per-player Link Plate cap.
    pub async fn bypasses_plate_limit(&self, player: &Player) -> bool {
        self.is_manager(player).await
            || player
                .has_permission(BYPASS_PLATE_LIMIT_PERM.to_owned())
                .await
            || player.has_permission(BYPASS_LIMIT_PERM.to_owned()).await
    }

    /// Checks whether a player bypasses the per-Obelisk share-list cap.
    pub async fn bypasses_share_limit(&self, player: &Player) -> bool {
        self.is_manager(player).await
            || player
                .has_permission(BYPASS_SHARE_LIMIT_PERM.to_owned())
                .await
            || player.has_permission(BYPASS_LIMIT_PERM.to_owned()).await
    }

    /// Checks whether a player ignores the dimension blacklist.
    pub async fn bypasses_blacklist(&self, player: &Player) -> bool {
        self.is_manager(player).await
            || player
                .has_permission(BYPASS_BLACKLIST_PERM.to_owned())
                .await
            || player
                .has_permission(BYPASS_DIMENSION_PERM.to_owned())
                .await
    }

    /// Returns the baseline numeric benefits from the active config.
    #[must_use]
    pub fn base_benefits(&self) -> EffectiveBenefits {
        self.service
            .lock()
            .map(|s| s.config().base_benefits())
            .unwrap_or_else(|_| Config::default().base_benefits())
    }

    /// Resolves a player's effective numeric benefits: global config plus every role tier
    /// whose permission node they hold, applied in ascending priority order.
    pub async fn effective_benefits_for(&self, player: &Player) -> EffectiveBenefits {
        let (mut benefits, tiers) = self
            .service
            .lock()
            .map(|s| (s.config().base_benefits(), s.config().tiers_sorted()))
            .unwrap_or_else(|_| (Config::default().base_benefits(), Vec::new()));
        for (_, tier) in tiers {
            if player.has_permission(tier.permission.clone()).await {
                tier.apply_to(&mut benefits);
            }
        }
        benefits
    }

    /// Checks the master `stonyobelisks:use` node plus a specific per-item/per-block use node.
    pub async fn can_use(&self, player: &Player, specific_node: &str) -> bool {
        if self.is_manager(player).await {
            return true;
        }
        player.has_permission(USE_PERM.to_owned()).await
            && player.has_permission(specific_node.to_owned()).await
    }

    /// Primes every registered permission node once so observation-based permission
    /// catalogs (older StonyPerms versions) discover the full node set on join.
    pub async fn prime_permissions(&self, player: &Player) {
        for node in ALL_STATIC_PERMS {
            let _ = player.has_permission((*node).to_owned()).await;
        }
        let tier_nodes: Vec<String> = self
            .service
            .lock()
            .map(|s| {
                s.config()
                    .tiers
                    .values()
                    .map(|t| t.permission.clone())
                    .collect()
            })
            .unwrap_or_default();
        for node in tier_nodes {
            let _ = player.has_permission(node).await;
        }
    }

    /// Returns whether any hostile mob is within `radius` blocks of `player`.
    #[must_use]
    pub fn has_monsters_nearby(player: &Player, radius: f64) -> bool {
        if radius <= 0.0 {
            return false;
        }
        let pos = player.get_position();
        let min: Position = (pos.0 - radius, pos.1 - radius, pos.2 - radius);
        let max: Position = (pos.0 + radius, pos.1 + radius, pos.2 + radius);
        let world = player.get_world();
        world
            .get_entities_in_box(min, max)
            .into_iter()
            .any(|e| is_hostile_entity(e.get_type()))
    }

    /// Returns the last recorded combat damage timestamp for `player_uuid`.
    #[must_use]
    pub fn last_damaged_at(&self, player_uuid: Uuid) -> i64 {
        self.combat_tags
            .lock()
            .ok()
            .and_then(|m| m.get(&player_uuid).copied())
            .unwrap_or(0)
    }

    /// Records a combat damage hit on `player_uuid`.
    pub fn mark_combat(&self, player_uuid: Uuid) {
        if let Ok(mut map) = self.combat_tags.lock() {
            map.insert(player_uuid, Self::now_epoch());
        }
    }

    /// Returns whether `coord` is currently occupied by a transient Sign Editor prompt block.
    #[must_use]
    pub fn is_sign_prompt_block(&self, coord: &BlockCoord) -> bool {
        self.sign_prompts.lock().ok().is_some_and(|map| {
            map.values().any(|p| {
                p.fake_pos.x == coord.x
                    && p.fake_pos.y == coord.y
                    && p.fake_pos.z == coord.z
                    && p.world_key.eq_ignore_ascii_case(&coord.world)
            })
        })
    }

    /// Restores a transient Sign Editor prompt block back to `minecraft:air` (no drops, no neighbor updates).
    pub async fn restore_sign_prompt_block(&self, world_key: &str, pos: BlockPos) {
        if let Some(world) = monument::find_world(&self.server, world_key) {
            let _ = world
                .set_block_by_name(
                    pos,
                    "minecraft:air".to_owned(),
                    pumpkin_plugin_api::world::BlockFlags::NOTIFY_LISTENERS,
                )
                .await;
        }
    }

    /// Removes any pending Sign Editor prompt for `player` and restores its transient block to `air`.
    pub async fn clear_sign_prompt(&self, player: &Player) {
        let player_uuid = Self::uuid_of(player);
        let removed = self
            .sign_prompts
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&player_uuid));
        if let Some(prompt) = removed {
            self.restore_sign_prompt_block(&prompt.world_key, prompt.fake_pos)
                .await;
            player.reset_block_change(prompt.fake_pos);
        }
    }

    /// Restores all active transient Sign Editor blocks back to `air` (used on plugin unload).
    pub async fn clear_all_sign_prompts(&self) {
        let pending: Vec<SignPrompt> = self
            .sign_prompts
            .lock()
            .ok()
            .map(|mut map| map.drain().map(|(_, p)| p).collect())
            .unwrap_or_default();
        for prompt in pending {
            self.restore_sign_prompt_block(&prompt.world_key, prompt.fake_pos)
                .await;
        }
    }

    /// Cleans up ephemeral per-player session state on disconnect, returning any active Sign Editor
    /// block that must be restored asynchronously to `air`.
    pub fn clear_player_sessions(&self, player_uuid: Uuid) -> Option<SignPrompt> {
        if let Ok(mut g) = self.guis.lock() {
            g.remove(&player_uuid);
        }
        if let Ok(mut o) = self.opening_gui.lock() {
            o.remove(&player_uuid);
        }
        if let Ok(mut b) = self.bind_debounce_ms.lock() {
            b.remove(&player_uuid);
        }
        if let Ok(mut u) = self.use_debounce_ms.lock() {
            u.remove(&player_uuid);
        }
        let sign_prompt = self
            .sign_prompts
            .lock()
            .ok()
            .and_then(|mut p| p.remove(&player_uuid));
        if let Ok(mut c) = self.crafting_sessions.lock() {
            c.remove(&player_uuid);
        }
        if let Ok(mut w) = self.warmups.lock() {
            w.remove(&player_uuid);
        }
        if let Ok(mut f) = self.bedrock_forms.lock() {
            f.retain(|_, s| s.player_uuid != player_uuid);
        }
        sign_prompt
    }

    /// Initiates a warp (either starting a stand-still warmup or teleporting immediately).
    pub async fn start_warp(
        &self,
        player: &Player,
        target_id: Uuid,
        used_lodestar: bool,
        item_waives_xp: bool,
    ) -> Result<()> {
        let player_uuid = Self::uuid_of(player);
        let player_name = player.get_name();
        let bypass = self.travel_bypass_for(player, item_waives_xp).await;
        let benefits = self.effective_benefits_for(player).await;

        let radius = {
            let svc = self
                .service
                .lock()
                .map_err(|_| Error::Storage("service lock poisoned".to_owned()))?;
            svc.config().travel.monster_check_radius
        };
        let warmup_secs = benefits.warmup_seconds;

        let monsters = Self::has_monsters_nearby(player, radius);
        let origin_pos = player.get_position();
        let origin_world = monument::world_key(&player.get_world());
        let origin_coord = BlockCoord::new(
            origin_world.clone(),
            origin_pos.0.floor() as i32,
            origin_pos.1.floor() as i32,
            origin_pos.2.floor() as i32,
        );
        let req = TravelRequest {
            player_uuid,
            player_name,
            origin: origin_coord,
            target_id,
            player_xp_levels: player.get_experience_level().max(0) as u32,
            monsters_nearby: monsters,
            last_damaged_at: self.last_damaged_at(player_uuid),
            now_epoch: Self::now_epoch(),
            bypass,
            benefits,
        };

        let target_name = {
            let svc = self
                .service
                .lock()
                .map_err(|_| Error::Storage("service lock poisoned".to_owned()))?;
            let _ = svc.evaluate_travel(&req)?;
            svc.get_obelisk(target_id)
                .map(|w| w.name.clone())
                .ok_or(Error::ObeliskNotFound)?
        };

        if warmup_secs > 0 && !bypass.warmup {
            let execute_at = Self::now_epoch().saturating_add(warmup_secs as i64);
            if let Ok(mut warmups) = self.warmups.lock() {
                warmups.insert(
                    player_uuid,
                    PendingWarmup {
                        target_id,
                        origin_pos,
                        execute_at,
                        used_lodestar,
                        item_waives_xp,
                    },
                );
            }
            Self::send_player(
                player,
                &format!(
                    "&6[SO]&r &eChanneling warp to &f{target_name}&e — stand still for &f{warmup_secs}s&e..."
                ),
            );
            return Ok(());
        }

        self.execute_warp_now(player, target_id, used_lodestar, item_waives_xp)
            .await
    }

    /// Executes validation, XP deduction, ridden-vehicle transfer, teleportation, and FX right now.
    pub async fn execute_warp_now(
        &self,
        player: &Player,
        target_id: Uuid,
        used_lodestar: bool,
        item_waives_xp: bool,
    ) -> Result<()> {
        let player_uuid = Self::uuid_of(player);
        let player_name = player.get_name();
        let bypass = self.travel_bypass_for(player, item_waives_xp).await;
        let benefits = self.effective_benefits_for(player).await;

        let (radius, teleport_vehicle) = {
            let svc = self
                .service
                .lock()
                .map_err(|_| Error::Storage("service lock poisoned".to_owned()))?;
            (
                svc.config().travel.monster_check_radius,
                svc.config().travel.teleport_ridden_vehicle,
            )
        };
        let lodestar_cd_secs = benefits.lodestar_cooldown_seconds;

        let monsters = Self::has_monsters_nearby(player, radius);
        let origin_pos = player.get_position();
        let origin_world = monument::world_key(&player.get_world());
        let origin_coord = BlockCoord::new(
            origin_world.clone(),
            origin_pos.0.floor() as i32,
            origin_pos.1.floor() as i32,
            origin_pos.2.floor() as i32,
        );
        let now = Self::now_epoch();
        let req = TravelRequest {
            player_uuid,
            player_name: player_name.clone(),
            origin: origin_coord,
            target_id,
            player_xp_levels: player.get_experience_level().max(0) as u32,
            monsters_nearby: monsters,
            last_damaged_at: self.last_damaged_at(player_uuid),
            now_epoch: now,
            bypass,
            benefits,
        };

        let (cost, target_ws): (_, Obelisk) = {
            let svc = self
                .service
                .lock()
                .map_err(|_| Error::Storage("service lock poisoned".to_owned()))?;
            let cost = svc.evaluate_travel(&req)?;
            let ws = svc
                .get_obelisk(target_id)
                .cloned()
                .ok_or(Error::ObeliskNotFound)?;
            (cost, ws)
        };

        let dest_world = monument::find_world(&self.server, &target_ws.pos.coord.world)
            .ok_or_else(|| {
                Error::TravelDenied(format!(
                    "destination world '{}' is not currently loaded",
                    target_ws.pos.coord.world
                ))
            })?;

        monument::ensure_landing_chunks_loaded(&dest_world, &target_ws).await;
        let landing = monument::safe_landing_position(&dest_world, &target_ws);

        let (particles, sounds) = self.fx_flags();
        monument::play_warp_fx(player, origin_pos, particles, sounds);

        // Pumpkin's host API rejects cross-world teleportation for non-player entities
        // ("Cross-world teleport is not supported for non-player entities"), which would
        // trap the WASM plugin store if called across dimensions.
        let same_dimension = origin_world.eq_ignore_ascii_case(&target_ws.pos.coord.world);
        let bring_vehicle = teleport_vehicle && same_dimension;
        let player_entity = player.as_entity();
        let vehicle = player_entity.get_vehicle();
        let left_vehicle_cross_dim = teleport_vehicle && !same_dimension && vehicle.is_some();

        if let Some(ref v) = vehicle {
            v.eject_passengers().await;
            if bring_vehicle
                && let Some(v_world) =
                    monument::find_world(&self.server, &target_ws.pos.coord.world)
            {
                v.teleport_with_rotation(landing, target_ws.pos.yaw, 0.0, v_world)
                    .await;
            }
        }

        if cost.xp_levels > 0 {
            player.add_experience_levels(-(cost.xp_levels as i32)).await;
        }

        if same_dimension {
            player
                .teleport(landing, Some(target_ws.pos.yaw), Some(0.0), dest_world)
                .await;
        } else {
            player
                .teleport_world(dest_world, landing, Some(target_ws.pos.yaw), Some(0.0))
                .await;
        }

        if bring_vehicle && let Some(v) = vehicle {
            player_entity.set_vehicle(Some(v)).await;
        } else if left_vehicle_cross_dim {
            Self::send_player(
                player,
                "&6[SO]&r &7Your mount stayed behind in the previous dimension.",
            );
        }

        if used_lodestar && !bypass.cooldown && lodestar_cd_secs > 0 {
            player.set_item_cooldown(
                "minecraft:compass",
                (lodestar_cd_secs * 20).min(i32::MAX as u64) as i32,
            );
        }

        if let Ok(mut svc) = self.service.lock() {
            let _ = svc.record_warp(
                player_uuid,
                &player_name,
                target_ws.id,
                now,
                used_lodestar,
                lodestar_cd_secs,
            );
        }

        monument::play_warp_fx(player, landing, particles, sounds);

        let cost_note = if cost.xp_levels > 0 {
            format!(" &7(-{} XP lvl)", cost.xp_levels)
        } else {
            String::new()
        };
        Self::send_actionbar(
            player,
            &format!("&aWarped to &f&l{}{cost_note}", target_ws.name),
        );
        Ok(())
    }

    /// Processes due teleport warmups and expires stale Sign Editor prompts once per second.
    pub async fn tick_warmups(&self) {
        let now = Self::now_epoch();
        let expired_signs: Vec<(Uuid, SignPrompt)> = {
            let Ok(mut map) = self.sign_prompts.lock() else {
                return;
            };
            let stale: Vec<Uuid> = map
                .iter()
                .filter(|(_, p)| now > p.expires_at)
                .map(|(id, _)| *id)
                .collect();
            stale
                .into_iter()
                .filter_map(|id| map.remove(&id).map(|p| (id, p)))
                .collect()
        };
        for (player_uuid, prompt) in expired_signs {
            self.restore_sign_prompt_block(&prompt.world_key, prompt.fake_pos)
                .await;
            if let Some(player) = self
                .server
                .get_player_by_uuid(monument::to_wit_uuid(player_uuid))
            {
                player.reset_block_change(prompt.fake_pos);
            }
        }

        let due: Vec<(Uuid, PendingWarmup)> = {
            let Ok(mut map) = self.warmups.lock() else {
                return;
            };
            let ready_ids: Vec<Uuid> = map
                .iter()
                .filter(|(_, w)| now >= w.execute_at)
                .map(|(id, _)| *id)
                .collect();
            ready_ids
                .into_iter()
                .filter_map(|id| map.remove(&id).map(|w| (id, w)))
                .collect()
        };

        for (player_uuid, warmup) in due {
            let Some(player) = self
                .server
                .get_player_by_uuid(monument::to_wit_uuid(player_uuid))
            else {
                continue;
            };
            if let Err(err) = self
                .execute_warp_now(
                    &player,
                    warmup.target_id,
                    warmup.used_lodestar,
                    warmup.item_waives_xp,
                )
                .await
            {
                Self::send_player(&player, &format!("&6[SO]&r &cWarp cancelled: {err}"));
            }
        }

        // Lightweight reconciliation for any Bedrock player with an active Crafting Table session
        // (PumpkinMC's Bedrock item_stack_request path does not fire CraftItemEvent).
        let bedrock_crafters: Vec<Uuid> = self
            .crafting_sessions
            .lock()
            .ok()
            .map(|map| {
                map.iter()
                    .filter(|(_, s)| s.is_bedrock)
                    .map(|(id, _)| *id)
                    .collect()
            })
            .unwrap_or_default();
        for player_uuid in bedrock_crafters {
            if let Some(player) = self
                .server
                .get_player_by_uuid(monument::to_wit_uuid(player_uuid))
            {
                crate::events::reconcile_crafting_session(self, &player).await;
            }
        }
    }

    /// Rebuilds all physical Obelisk monuments, TextDisplay nameplates, and Link Plate blocks/holograms.
    ///
    /// Returns `(obelisks_rebuilt, link_plates_rebuilt, skipped_unloaded)`.
    pub async fn rebuild_all_monuments(&self) -> (usize, usize, usize) {
        let (obelisks, plates, ws_names, display_nameplates, display_plate_nameplates) = {
            let Ok(svc) = self.service.lock() else {
                return (0, 0, 0);
            };
            let ws_names: HashMap<Uuid, String> =
                svc.all_obelisks().map(|w| (w.id, w.name.clone())).collect();
            (
                svc.all_obelisks().cloned().collect::<Vec<_>>(),
                svc.all_link_plates().cloned().collect::<Vec<_>>(),
                ws_names,
                svc.config().general.display_nameplates,
                svc.config().general.display_link_plate_nameplates,
            )
        };

        let mut rebuilt_ws = 0usize;
        let mut rebuilt_plates = 0usize;
        let mut skipped = 0usize;
        for ws in obelisks {
            let Some(world) = monument::find_world(&self.server, &ws.pos.coord.world) else {
                skipped += 1;
                continue;
            };
            monument::build_monument_blocks(&world, &ws).await;
            let show = display_nameplates && ws.show_hologram;
            let new_np = monument::sync_nameplate(&world, &ws, show).await;
            if let Ok(mut svc) = self.service.lock() {
                let _ = svc.set_nameplate_uuid(ws.id, new_np);
            }
            rebuilt_ws += 1;
        }
        for plate in plates {
            let Some(world) = monument::find_world(&self.server, &plate.pos.coord.world) else {
                skipped += 1;
                continue;
            };
            monument::build_link_plate_block(&world, &plate).await;
            let target_name = plate
                .target_obelisk
                .and_then(|id| ws_names.get(&id).map(String::as_str));
            let show = display_plate_nameplates && plate.show_hologram;
            let new_np =
                monument::sync_link_plate_nameplate(&world, &plate, target_name, show).await;
            if let Ok(mut svc) = self.service.lock() {
                let _ = svc.set_link_plate_nameplate_uuid(plate.id, new_np);
            }
            rebuilt_plates += 1;
        }
        (rebuilt_ws, rebuilt_plates, skipped)
    }
}

/// Hostile mob classification used by `block_when_monsters_nearby`.
#[must_use]
pub const fn is_hostile_entity(kind: EntityType) -> bool {
    matches!(
        kind,
        EntityType::Zombie
            | EntityType::ZombieVillager
            | EntityType::Husk
            | EntityType::Drowned
            | EntityType::Skeleton
            | EntityType::Stray
            | EntityType::Bogged
            | EntityType::WitherSkeleton
            | EntityType::Creeper
            | EntityType::Spider
            | EntityType::CaveSpider
            | EntityType::Enderman
            | EntityType::Witch
            | EntityType::Slime
            | EntityType::MagmaCube
            | EntityType::Blaze
            | EntityType::Ghast
            | EntityType::Phantom
            | EntityType::Pillager
            | EntityType::Vindicator
            | EntityType::Evoker
            | EntityType::Ravager
            | EntityType::Vex
            | EntityType::Guardian
            | EntityType::ElderGuardian
            | EntityType::Shulker
            | EntityType::Hoglin
            | EntityType::Zoglin
            | EntityType::PiglinBrute
            | EntityType::Warden
            | EntityType::Breeze
            | EntityType::Silverfish
            | EntityType::Endermite
            | EntityType::Wither
            | EntityType::EnderDragon
    )
}
