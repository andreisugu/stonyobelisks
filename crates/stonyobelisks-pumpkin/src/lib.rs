//! StonyObelisks — Clean-room craftable Obelisks, Lodestars, Activators, and Link Plates
//! for PumpkinMC.

#![deny(missing_docs)]
#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]

mod bedrock_icons;
mod commands;
mod events;
mod items;
mod monument;
mod runtime;
mod ui;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use pumpkin_plugin_api::events::EventPriority;
use pumpkin_plugin_api::permission::{
    Permission, PermissionChild, PermissionDefault, PermissionLevel,
};
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, Result, register_plugin, scheduler};
use stonyobelisks_core::Config;
use tracing::{error, info};

use crate::runtime::Runtime;

/// Command aliases exposed by StonyObelisks (avoids colliding with `/ws` walk-speed plugins).
pub(crate) const COMMAND_NAMES: [&str; 4] = ["obelisks", "so", "obelisk", "stonyobelisks"];

/// Permission to open physical Obelisks, travel items, Link Plates, and personal `/so` commands.
pub(crate) const USE_PERM: &str = "stonyobelisks:use";
/// Permission to place Obelisks and Link Plates.
pub(crate) const PLACE_PERM: &str = "stonyobelisks:place";
/// Permission to change an owned Obelisk's visibility (`Discoverable` ↔ `Private`).
pub(crate) const EDIT_VISIBILITY_PERM: &str = "stonyobelisks:edit.visibility";
/// Permission to toggle an owned Obelisk's break & explosion protection.
pub(crate) const EDIT_PROTECTION_PERM: &str = "stonyobelisks:edit.protection";
/// Permission to manage an owned Obelisk's private share list.
pub(crate) const EDIT_SHARE_PERM: &str = "stonyobelisks:edit.share";
/// Permission to set an Obelisk to `Public` (global server visibility).
pub(crate) const VISIBILITY_PUBLIC_PERM: &str = "stonyobelisks:visibility.public";
/// Permission to warp anywhere via `/so warp <name>`.
pub(crate) const COMMAND_WARP_PERM: &str = "stonyobelisks:command.warp";
/// Permission to open the Obelisks GUI anywhere via `/so menu`.
pub(crate) const COMMAND_MENU_PERM: &str = "stonyobelisks:command.menu";
/// Manager role: bypasses ownership, visibility, protection, limits, and travel restrictions.
pub(crate) const MANAGE_PERM: &str = "stonyobelisks:manage";
/// Full administrative access (`/so reload`, `/so rebuild`, implies `manage`).
pub(crate) const ADMIN_PERM: &str = "stonyobelisks:admin";
/// Bypass XP warp costs.
pub(crate) const BYPASS_COST_PERM: &str = "stonyobelisks:bypass.cost";
/// Bypass warp cooldown and Lodestar recharge cooldown (never the Link Plate anti-bounce delay).
pub(crate) const BYPASS_COOLDOWN_PERM: &str = "stonyobelisks:bypass.cooldown";
/// Skip the stand-still warp warmup.
pub(crate) const BYPASS_WARMUP_PERM: &str = "stonyobelisks:bypass.warmup";
/// Parent alias implying both dimension bypasses (`cross_dimension` + `blacklist`).
pub(crate) const BYPASS_DIMENSION_PERM: &str = "stonyobelisks:bypass.dimension";
/// Allow cross-dimension warps when disabled server-wide.
pub(crate) const BYPASS_CROSS_DIMENSION_PERM: &str = "stonyobelisks:bypass.cross_dimension";
/// Ignore the dimension blacklist for warps and placement.
pub(crate) const BYPASS_BLACKLIST_PERM: &str = "stonyobelisks:bypass.blacklist";
/// Bypass the combat-tag warp restriction.
pub(crate) const BYPASS_COMBAT_PERM: &str = "stonyobelisks:bypass.combat";
/// Bypass the nearby-hostile-mob warp restriction.
pub(crate) const BYPASS_MONSTERS_PERM: &str = "stonyobelisks:bypass.monsters";
/// Parent alias implying all cap bypasses (`place_limit` + `plate_limit` + `share_limit`).
pub(crate) const BYPASS_LIMIT_PERM: &str = "stonyobelisks:bypass.limit";
/// Bypass per-player and server-wide Obelisk caps.
pub(crate) const BYPASS_PLACE_LIMIT_PERM: &str = "stonyobelisks:bypass.place_limit";
/// Bypass the per-player Link Plate cap.
pub(crate) const BYPASS_PLATE_LIMIT_PERM: &str = "stonyobelisks:bypass.plate_limit";
/// Bypass the per-Obelisk share-list cap.
pub(crate) const BYPASS_SHARE_LIMIT_PERM: &str = "stonyobelisks:bypass.share_limit";
/// Use Lodestars (checked together with `stonyobelisks:use`).
pub(crate) const USE_LODESTAR_PERM: &str = "stonyobelisks:use.lodestar";
/// Use Gilded Eyes (checked together with `stonyobelisks:use`).
pub(crate) const USE_GILDED_EYE_PERM: &str = "stonyobelisks:use.gilded_eye";
/// Use Recall Shards (checked together with `stonyobelisks:use`).
pub(crate) const USE_RECALL_SHARD_PERM: &str = "stonyobelisks:use.recall_shard";
/// Use Bound Pearls (checked together with `stonyobelisks:use`).
pub(crate) const USE_BOUND_PEARL_PERM: &str = "stonyobelisks:use.bound_pearl";
/// Open and travel via physical Obelisks (checked together with `stonyobelisks:use`).
pub(crate) const USE_OBELISKS_PERM: &str = "stonyobelisks:use.obelisks";
/// Trigger Link Plates (checked together with `stonyobelisks:use`).
pub(crate) const USE_LINK_PLATES_PERM: &str = "stonyobelisks:use.link_plates";

/// Every static permission node, primed on player join so observation-based permission
/// catalogs (older StonyPerms versions) discover them without waiting for real checks.
pub(crate) const ALL_STATIC_PERMS: &[&str] = &[
    USE_PERM,
    PLACE_PERM,
    EDIT_VISIBILITY_PERM,
    EDIT_PROTECTION_PERM,
    EDIT_SHARE_PERM,
    VISIBILITY_PUBLIC_PERM,
    COMMAND_WARP_PERM,
    COMMAND_MENU_PERM,
    BYPASS_COST_PERM,
    BYPASS_COOLDOWN_PERM,
    BYPASS_WARMUP_PERM,
    BYPASS_DIMENSION_PERM,
    BYPASS_CROSS_DIMENSION_PERM,
    BYPASS_BLACKLIST_PERM,
    BYPASS_COMBAT_PERM,
    BYPASS_MONSTERS_PERM,
    BYPASS_LIMIT_PERM,
    BYPASS_PLACE_LIMIT_PERM,
    BYPASS_PLATE_LIMIT_PERM,
    BYPASS_SHARE_LIMIT_PERM,
    USE_LODESTAR_PERM,
    USE_GILDED_EYE_PERM,
    USE_RECALL_SHARD_PERM,
    USE_BOUND_PEARL_PERM,
    USE_OBELISKS_PERM,
    USE_LINK_PLATES_PERM,
    MANAGE_PERM,
    ADMIN_PERM,
];

struct StonyObelisksPlugin {
    runtime: OnceLock<Arc<Runtime>>,
}

impl Plugin for StonyObelisksPlugin {
    fn new() -> Self {
        Self {
            runtime: OnceLock::new(),
        }
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "stonyobelisks".to_owned(),
            version: stonyobelisks_core::VERSION.to_owned(),
            authors: vec!["ChaoniusMC".to_owned()],
            description:
                "Clean-room craftable Obelisks, Lodestar, Gilded Eye, Recall Shard, Bound Pearl, and Link Plates for PumpkinMC"
                    .to_owned(),
            dependencies: Vec::new(),
            permissions: vec!["fs.read.data".to_owned(), "fs.write.data".to_owned()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_folder = PathBuf::from(context.get_data_folder());
        let config_path = data_folder.join("config.toml");
        let config = match Config::ensure_file(&config_path) {
            Ok(cfg) => cfg,
            Err(err) => {
                error!(path = %config_path.display(), %err, "failed to load StonyObelisks config");
                return Err(format!("{}: {err}", config_path.display()));
            }
        };

        let recipes_cfg = config.recipes.clone();
        let boot_policy = config.policy.clone();
        let boot_tiers = config.tiers.clone();
        let runtime = match Runtime::new(context.get_server(), config, data_folder) {
            Ok(rt) => Arc::new(rt),
            Err(err) => {
                error!(%err, "failed to initialize StonyObelisks store");
                return Err(err.to_string());
            }
        };
        if self.runtime.set(runtime.clone()).is_err() {
            return Err("stonyobelisks is already loaded".to_owned());
        }

        register_permissions(&context, &boot_policy, &boot_tiers)?;
        items::register_recipes(&context.get_recipe_manager(), &recipes_cfg).await;

        for name in COMMAND_NAMES {
            let cmd = commands::build_for_root(runtime.clone(), name);
            context.register_command(cmd, USE_PERM.to_owned()).await;
        }

        // Blocking handlers (may cancel or mutate events)
        context.register_event_handler::<pumpkin_plugin_api::events::BlockPlaceEvent, _>(
            events::OnBlockPlace {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::BlockBreakEvent, _>(
            events::OnBlockBreak {
                runtime: runtime.clone(),
            },
            EventPriority::High,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::EntityExplodeEvent, _>(
            events::OnEntityExplode {
                runtime: runtime.clone(),
            },
            EventPriority::High,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PlayerInteractEvent, _>(
            events::OnPlayerInteract {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::InventoryOpenEvent, _>(
            events::OnInventoryOpen {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::CraftItemEvent, _>(
            events::OnCraftItem {
                runtime: runtime.clone(),
            },
            EventPriority::High,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::InventoryClickEvent, _>(
            events::OnInventoryClick {
                runtime: runtime.clone(),
            },
            EventPriority::High,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PacketReceivedEvent, _>(
            events::OnPacketReceived {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            true,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PlayerChatEvent, _>(
            events::OnPlayerChat {
                runtime: runtime.clone(),
            },
            EventPriority::Low,
            false,
        );

        // Notification handlers
        context.register_event_handler::<pumpkin_plugin_api::events::BlockDestroyEvent, _>(
            events::OnBlockDestroy {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::InventoryCloseEvent, _>(
            events::OnInventoryClose {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::BedrockFormResponseEvent, _>(
            events::OnBedrockFormResponse {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::EntityDamageEvent, _>(
            events::OnEntityDamage {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::EntityPickupItemEvent, _>(
            events::OnEntityPickupItem {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PlayerMoveEvent, _>(
            events::OnPlayerMove {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PlayerJoinEvent, _>(
            events::OnPlayerJoin {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );
        context.register_event_handler::<pumpkin_plugin_api::events::PlayerLeaveEvent, _>(
            events::OnPlayerLeave {
                runtime: runtime.clone(),
            },
            EventPriority::Normal,
            false,
        );

        // 1-second repeating tick to process stand-still teleport warmups
        let warmup_rt = runtime.clone();
        scheduler::schedule_repeating_task(20, 20, move |_server| {
            let warmup_rt = warmup_rt.clone();
            async move {
                warmup_rt.tick_warmups().await;
            }
        });

        let (ws_count, plate_count) = runtime
            .service
            .lock()
            .map(|s| (s.obelisk_count(), s.link_plate_count()))
            .unwrap_or((0, 0));
        info!(
            version = stonyobelisks_core::VERSION,
            obelisks = ws_count,
            link_plates = plate_count,
            "StonyObelisks loaded"
        );
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        if let Some(rt) = self.runtime.get() {
            rt.clear_all_sign_prompts().await;
        }
        info!("StonyObelisks unloaded");
        Ok(())
    }
}

fn policy_default(allow: bool) -> PermissionDefault {
    if allow {
        PermissionDefault::Allow
    } else {
        PermissionDefault::Op(PermissionLevel::Two)
    }
}

fn register_permissions(
    context: &Context,
    policy: &stonyobelisks_core::config::PolicyConfig,
    tiers: &std::collections::BTreeMap<String, stonyobelisks_core::TierConfig>,
) -> Result<()> {
    let perms = [
        (
            USE_PERM,
            "Use physical Obelisks, Lodestar, Gilded Eye, Recall Shard, Bound Pearl, Link Plates, and personal /so commands",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            PLACE_PERM,
            "Place craftable Obelisks and Link Plates",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            EDIT_VISIBILITY_PERM,
            "Change an owned Obelisk's visibility (Discoverable <-> Private)",
            policy_default(policy.allow_edit_visibility),
            Vec::new(),
        ),
        (
            EDIT_PROTECTION_PERM,
            "Toggle break and explosion protection on owned Obelisks",
            policy_default(policy.allow_edit_protection),
            Vec::new(),
        ),
        (
            EDIT_SHARE_PERM,
            "Manage the private share list on owned Obelisks",
            policy_default(policy.allow_edit_share),
            Vec::new(),
        ),
        (
            VISIBILITY_PUBLIC_PERM,
            "Set an Obelisk to Public (global visibility)",
            policy_default(policy.allow_public_visibility),
            Vec::new(),
        ),
        (
            COMMAND_WARP_PERM,
            "Warp anywhere via /so warp <name>",
            policy_default(policy.allow_command_warp),
            Vec::new(),
        ),
        (
            COMMAND_MENU_PERM,
            "Open the Obelisks GUI anywhere via /so menu",
            policy_default(policy.allow_command_menu),
            Vec::new(),
        ),
        (
            BYPASS_COST_PERM,
            "Bypass XP level costs when warping",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_COOLDOWN_PERM,
            "Bypass warp cooldown and Lodestar recharge cooldown (never the Link Plate anti-bounce delay)",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_WARMUP_PERM,
            "Skip the stand-still warp warmup",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_DIMENSION_PERM,
            "Bypass all dimension travel restrictions (implies cross_dimension + blacklist)",
            PermissionDefault::Op(PermissionLevel::Two),
            vec![
                PermissionChild {
                    node: BYPASS_CROSS_DIMENSION_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_BLACKLIST_PERM.to_owned(),
                    value: true,
                },
            ],
        ),
        (
            BYPASS_CROSS_DIMENSION_PERM,
            "Allow cross-dimension warps when disabled server-wide",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_BLACKLIST_PERM,
            "Ignore the dimension blacklist for warps and placement",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_COMBAT_PERM,
            "Bypass the combat-tag warp restriction",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_MONSTERS_PERM,
            "Bypass the nearby-hostile-mob warp restriction",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_LIMIT_PERM,
            "Bypass all placement and share caps (implies place_limit + plate_limit + share_limit)",
            PermissionDefault::Op(PermissionLevel::Two),
            vec![
                PermissionChild {
                    node: BYPASS_PLACE_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_PLATE_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_SHARE_LIMIT_PERM.to_owned(),
                    value: true,
                },
            ],
        ),
        (
            BYPASS_PLACE_LIMIT_PERM,
            "Bypass per-player and server-wide Obelisk caps",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_PLATE_LIMIT_PERM,
            "Bypass the per-player Link Plate cap",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_SHARE_LIMIT_PERM,
            "Bypass the per-Obelisk share-list cap",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            USE_LODESTAR_PERM,
            "Use Lodestars (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            USE_GILDED_EYE_PERM,
            "Use Gilded Eyes (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            USE_RECALL_SHARD_PERM,
            "Use Recall Shards (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            USE_BOUND_PEARL_PERM,
            "Use Bound Pearls (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            USE_OBELISKS_PERM,
            "Open and travel via physical Obelisks (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            USE_LINK_PLATES_PERM,
            "Trigger Link Plates (requires stonyobelisks:use)",
            PermissionDefault::Allow,
            Vec::new(),
        ),
        (
            MANAGE_PERM,
            "Manage any Obelisk or Link Plate regardless of ownership or protection",
            PermissionDefault::Op(PermissionLevel::Three),
            vec![
                PermissionChild {
                    node: USE_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: PLACE_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: EDIT_VISIBILITY_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: EDIT_PROTECTION_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: EDIT_SHARE_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: VISIBILITY_PUBLIC_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: COMMAND_WARP_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: COMMAND_MENU_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_COST_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_COOLDOWN_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_DIMENSION_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_COMBAT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_WARMUP_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_CROSS_DIMENSION_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_BLACKLIST_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_MONSTERS_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_PLACE_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_PLATE_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: BYPASS_SHARE_LIMIT_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_LODESTAR_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_GILDED_EYE_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_RECALL_SHARD_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_BOUND_PEARL_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_OBELISKS_PERM.to_owned(),
                    value: true,
                },
                PermissionChild {
                    node: USE_LINK_PLATES_PERM.to_owned(),
                    value: true,
                },
            ],
        ),
        (
            ADMIN_PERM,
            "Full administrative control over StonyObelisks (/so reload, /so rebuild)",
            PermissionDefault::Op(PermissionLevel::Three),
            vec![PermissionChild {
                node: MANAGE_PERM.to_owned(),
                value: true,
            }],
        ),
    ];

    for (node, description, default, children) in perms {
        context
            .register_permission(&Permission {
                node: node.to_owned(),
                description: description.to_owned(),
                default,
                children,
            })
            .map_err(|e| e.to_string())?;
    }

    // Role-tier nodes from config.toml `[tiers.*]`; denied by default so benefits are opt-in.
    for (name, tier) in tiers {
        context
            .register_permission(&Permission {
                node: tier.permission.clone(),
                description: format!(
                    "Role tier '{name}': numeric benefits from config.toml [tiers.{name}]"
                ),
                default: PermissionDefault::Deny,
                children: Vec::new(),
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

register_plugin!(StonyObelisksPlugin);
