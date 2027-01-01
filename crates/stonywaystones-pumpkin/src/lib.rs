//! StonyWaystones — Clean-room craftable Waystones, Warp Stones, Scrolls, and Warp Plates
//! for PumpkinMC.

#![deny(missing_docs)]
#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]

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
use stonywaystones_core::Config;
use tracing::{error, info};

use crate::runtime::Runtime;

/// Command aliases exposed by StonyWaystones (avoids colliding with `/ws` walk-speed plugins).
pub(crate) const COMMAND_NAMES: [&str; 4] = ["waystones", "sws", "waystone", "stonywaystones"];

/// Permission to open physical Waystones, travel items, Warp Plates, and personal `/sws` commands.
pub(crate) const USE_PERM: &str = "stonywaystones:use";
/// Permission to place Waystones and Warp Plates.
pub(crate) const PLACE_PERM: &str = "stonywaystones:place";
/// Permission to change an owned Waystone's visibility (`Discoverable` ↔ `Private`).
pub(crate) const EDIT_VISIBILITY_PERM: &str = "stonywaystones:edit.visibility";
/// Permission to toggle an owned Waystone's break & explosion protection.
pub(crate) const EDIT_PROTECTION_PERM: &str = "stonywaystones:edit.protection";
/// Permission to manage an owned Waystone's private share list.
pub(crate) const EDIT_SHARE_PERM: &str = "stonywaystones:edit.share";
/// Permission to set a Waystone to `Public` (global server visibility).
pub(crate) const VISIBILITY_PUBLIC_PERM: &str = "stonywaystones:visibility.public";
/// Permission to warp anywhere via `/sws warp <name>`.
pub(crate) const COMMAND_WARP_PERM: &str = "stonywaystones:command.warp";
/// Permission to open the Waystones GUI anywhere via `/sws menu`.
pub(crate) const COMMAND_MENU_PERM: &str = "stonywaystones:command.menu";
/// Manager role: bypasses ownership, visibility, protection, limits, and travel restrictions.
pub(crate) const MANAGE_PERM: &str = "stonywaystones:manage";
/// Full administrative access (`/sws reload`, `/sws rebuild`, implies `manage`).
pub(crate) const ADMIN_PERM: &str = "stonywaystones:admin";
/// Bypass XP warp costs.
pub(crate) const BYPASS_COST_PERM: &str = "stonywaystones:bypass.cost";
/// Bypass warp & Warp Stone cooldowns and warmups.
pub(crate) const BYPASS_COOLDOWN_PERM: &str = "stonywaystones:bypass.cooldown";
/// Bypass cross-dimension restrictions and dimension blacklists.
pub(crate) const BYPASS_DIMENSION_PERM: &str = "stonywaystones:bypass.dimension";
/// Bypass combat tag and nearby monster restrictions.
pub(crate) const BYPASS_COMBAT_PERM: &str = "stonywaystones:bypass.combat";
/// Bypass per-player and server-wide Waystone placement limits.
pub(crate) const BYPASS_LIMIT_PERM: &str = "stonywaystones:bypass.limit";

struct StonyWaystonesPlugin {
    runtime: OnceLock<Arc<Runtime>>,
}

impl Plugin for StonyWaystonesPlugin {
    fn new() -> Self {
        Self {
            runtime: OnceLock::new(),
        }
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "stonywaystones".to_owned(),
            version: stonywaystones_core::VERSION.to_owned(),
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
                error!(path = %config_path.display(), %err, "failed to load StonyWaystones config");
                return Err(format!("{}: {err}", config_path.display()));
            }
        };

        let recipes_cfg = config.recipes.clone();
        let boot_policy = config.policy.clone();
        let runtime = match Runtime::new(context.get_server(), config, data_folder) {
            Ok(rt) => Arc::new(rt),
            Err(err) => {
                error!(%err, "failed to initialize StonyWaystones store");
                return Err(err.to_string());
            }
        };
        if self.runtime.set(runtime.clone()).is_err() {
            return Err("stonywaystones is already loaded".to_owned());
        }

        register_permissions(&context, &boot_policy)?;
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
            .map(|s| (s.waystone_count(), s.warp_plate_count()))
            .unwrap_or((0, 0));
        info!(
            version = stonywaystones_core::VERSION,
            waystones = ws_count,
            warp_plates = plate_count,
            "StonyWaystones loaded"
        );
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        if let Some(rt) = self.runtime.get() {
            rt.clear_all_sign_prompts().await;
        }
        info!("StonyWaystones unloaded");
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
    policy: &stonywaystones_core::config::PolicyConfig,
) -> Result<()> {
    let perms = [
        (
            USE_PERM,
            "Use physical Obelisks, Lodestar, Gilded Eye, Recall Shard, Bound Pearl, Link Plates, and personal /sws commands",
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
            "Warp anywhere via /sws warp <name>",
            policy_default(policy.allow_command_warp),
            Vec::new(),
        ),
        (
            COMMAND_MENU_PERM,
            "Open the Obelisks GUI anywhere via /sws menu",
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
            "Bypass warp cooldowns and warmups",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_DIMENSION_PERM,
            "Bypass cross-dimension rules and dimension blacklists",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_COMBAT_PERM,
            "Bypass combat-tag and nearby-monster warp checks",
            PermissionDefault::Op(PermissionLevel::Two),
            Vec::new(),
        ),
        (
            BYPASS_LIMIT_PERM,
            "Bypass per-player and server-wide Obelisk placement limits",
            PermissionDefault::Op(PermissionLevel::Two),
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
            ],
        ),
        (
            ADMIN_PERM,
            "Full administrative control over StonyWaystones (/sws reload, /sws rebuild)",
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
    Ok(())
}

register_plugin!(StonyWaystonesPlugin);
