//! The `/waystones` (`/ws`, `/stonywaystones`) Brigadier command tree.

use std::sync::Arc;

use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
    CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
};
use pumpkin_plugin_api::commands::{CommandHandler, CommandSuggestionHandler};
use pumpkin_plugin_api::{Server, TextComponent};
use stonywaystones_core::{
    BlockCoord, Config, DimensionPos, PlaceCheck, TravelItemKind, Visibility, WarpPlateVariant,
    WaystoneService, WaystoneVariant, service::ReorderAction,
};

use crate::items;
use crate::monument;
use crate::runtime::Runtime;
use crate::ui;
use crate::{ADMIN_PERM, COMMAND_NAMES, USE_PERM};

/// Builds the `/waystones` (`/ws`, `/stonywaystones`) command tree.
pub fn build(runtime: Arc<Runtime>) -> Command {
    let names: Vec<String> = COMMAND_NAMES.iter().map(|s| (*s).to_owned()).collect();
    let root = Command::new(&names, "Manage and travel between craftable StonyWaystones");

    let arg_tokens = CommandNode::argument("args", &ArgumentType::String(StringType::Greedy))
        .suggest(WsSuggest {
            runtime: runtime.clone(),
        })
        .execute(WsExec {
            runtime: runtime.clone(),
        });

    root.execute(WsExec { runtime }).then(arg_tokens)
}

struct WsExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for WsExec {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let raw = match args.get_value("args") {
            Arg::Simple(s) | Arg::Msg(s) => s,
            _ => String::new(),
        };
        let tokens = tokenize(&raw);
        dispatch(&self.runtime, &server, &sender, &tokens).await;
        Ok(1)
    }
}

struct WsSuggest {
    runtime: Arc<Runtime>,
}

impl CommandSuggestionHandler for WsSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        let raw = req.input;
        let parts: Vec<&str> = raw.split_whitespace().collect();
        let trailing_space = raw.ends_with(' ');
        let sub_parts: &[&str] = if parts.is_empty() { &[] } else { &parts[1..] };
        let (idx, prefix) = if trailing_space {
            (sub_parts.len(), "")
        } else if let Some(last) = sub_parts.last() {
            (sub_parts.len() - 1, *last)
        } else {
            (0, "")
        };

        let candidates: Vec<String> = match idx {
            0 => vec![
                "help",
                "info",
                "menu",
                "list",
                "warp",
                "give",
                "place",
                "rename",
                "icon",
                "share",
                "visibility",
                "protect",
                "hologram",
                "hide",
                "unhide",
                "forget",
                "pin",
                "reorder",
                "remove",
                "rebuild",
                "reload",
            ]
            .into_iter()
            .map(ToOwned::to_owned)
            .collect(),
            1 => match sub_parts.first().copied().unwrap_or("") {
                "give" => server
                    .get_all_players()
                    .into_iter()
                    .map(|p| p.get_name())
                    .collect(),
                "warp" | "icon" | "share" | "visibility" | "protect" | "hide" | "unhide"
                | "forget" | "pin" | "reorder" | "remove" => {
                    visible_names_for_sender(&self.runtime, &sender).await
                }
                "hologram" => {
                    let mut names = visible_names_for_sender(&self.runtime, &sender).await;
                    names.extend(editable_plate_names_for_sender(&self.runtime, &sender).await);
                    names
                }
                _ => Vec::new(),
            },
            2 => match sub_parts.first().copied().unwrap_or("") {
                "give" => vec![
                    "waystone",
                    "warp_stone",
                    "warp_scroll",
                    "return_scroll",
                    "bound_scroll",
                    "warp_plate",
                ]
                .into_iter()
                .map(ToOwned::to_owned)
                .collect(),
                "place" => WaystoneVariant::ALL
                    .iter()
                    .map(|v| v.key().to_owned())
                    .collect(),
                "visibility" => vec!["discoverable", "public", "private"]
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                "protect" | "hologram" => vec!["on", "off"]
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                "share" => vec!["add", "remove", "list"]
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                "reorder" => vec!["up", "down", "top"]
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                "icon" => vec!["hand", "reset"]
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                _ => Vec::new(),
            },
            3 => match sub_parts.first().copied().unwrap_or("") {
                "give" if sub_parts.get(2).copied() == Some("waystone") => WaystoneVariant::ALL
                    .iter()
                    .map(|v| v.key().to_owned())
                    .collect(),
                "give" if sub_parts.get(2).copied() == Some("warp_plate") => WarpPlateVariant::ALL
                    .iter()
                    .map(|v| v.key().to_owned())
                    .collect(),
                "share" => server
                    .get_all_players()
                    .into_iter()
                    .map(|p| p.get_name())
                    .collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };

        let lower_prefix = prefix.to_ascii_lowercase();
        let start = (raw.len() - prefix.len()) as u32;
        let length = prefix.len() as u32;
        let values: Vec<CommandSuggestion> = candidates
            .into_iter()
            .filter(|c| c.to_ascii_lowercase().starts_with(&lower_prefix))
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect();

        CommandSuggestions {
            start,
            length,
            values,
        }
    }
}

async fn visible_names_for_sender(runtime: &Arc<Runtime>, sender: &CommandSender) -> Vec<String> {
    if let Some(player) = sender.as_player() {
        let is_manager = runtime.is_manager(&player).await;
        let uuid = Runtime::uuid_of(&player);
        let name = player.get_name();
        runtime
            .service
            .lock()
            .map(|s| {
                s.visible_waystones_for(uuid, &name, is_manager, None, true)
                    .into_iter()
                    .map(|w| w.name)
                    .collect()
            })
            .unwrap_or_default()
    } else {
        runtime
            .service
            .lock()
            .map(|s| s.all_waystones().map(|w| w.name.clone()).collect())
            .unwrap_or_default()
    }
}

async fn editable_plate_names_for_sender(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
) -> Vec<String> {
    if let Some(player) = sender.as_player() {
        let is_manager = runtime.is_manager(&player).await;
        let uuid = Runtime::uuid_of(&player);
        runtime
            .service
            .lock()
            .map(|s| {
                s.all_warp_plates()
                    .filter(|p| s.can_edit_plate(p, uuid, is_manager))
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default()
    } else {
        runtime
            .service
            .lock()
            .map(|s| s.all_warp_plates().map(|p| p.name.clone()).collect())
            .unwrap_or_default()
    }
}

fn send(sender: &CommandSender, msg: &str) {
    if sender.is_player() {
        sender.send_message(TextComponent::from_legacy_string_with_code(msg, '&'));
    } else {
        sender.send_message(TextComponent::text(&strip_legacy_codes(msg)));
    }
}

fn strip_legacy_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if (c == '&' || c == '§') && chars.peek().is_some() {
            let _ = chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// Splits command input supporting double-quoted multi-word waystone names (e.g. `"Spawn Hub"`).
fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

async fn sender_is_manager(runtime: &Arc<Runtime>, sender: &CommandSender) -> bool {
    match sender.as_player() {
        Some(p) => runtime.is_manager(&p).await,
        None => true,
    }
}

async fn sender_is_admin(sender: &CommandSender) -> bool {
    match sender.as_player() {
        Some(p) => p.has_permission(ADMIN_PERM.to_owned()).await,
        None => true,
    }
}

async fn sender_has_use(runtime: &Arc<Runtime>, sender: &CommandSender) -> bool {
    match sender.as_player() {
        Some(p) => runtime.is_manager(&p).await || p.has_permission(USE_PERM.to_owned()).await,
        None => true,
    }
}

/// Caller identity used to resolve waystones without leaking invisible private/undiscovered entries.
struct SenderIdentity {
    actor_uuid: Option<uuid::Uuid>,
    actor_name: String,
    is_manager: bool,
}

async fn sender_identity(runtime: &Arc<Runtime>, sender: &CommandSender) -> SenderIdentity {
    match sender.as_player() {
        Some(p) => SenderIdentity {
            actor_uuid: Some(Runtime::uuid_of(&p)),
            actor_name: p.get_name(),
            is_manager: runtime.is_manager(&p).await,
        },
        None => SenderIdentity {
            actor_uuid: None,
            actor_name: "console".to_owned(),
            is_manager: true,
        },
    }
}

/// Resolves a waystone by name ONLY if the sender is permitted to see it (console/manager sees all).
/// Returning `None` prevents existence-probe leaks on Private or undiscovered Waystones.
fn resolve_visible_waystone(
    svc: &WaystoneService,
    name: &str,
    id: &SenderIdentity,
) -> Option<stonywaystones_core::Waystone> {
    let ws = svc.waystone_by_name(name)?;
    match id.actor_uuid {
        None => Some(ws.clone()),
        Some(uuid) if svc.can_see(ws, uuid, &id.actor_name, id.is_manager) => Some(ws.clone()),
        Some(_) => None,
    }
}

async fn require_use_perm(runtime: &Arc<Runtime>, sender: &CommandSender) -> bool {
    if sender_has_use(runtime, sender).await {
        true
    } else {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:use).",
        );
        false
    }
}

async fn dispatch(
    runtime: &Arc<Runtime>,
    server: &Server,
    sender: &CommandSender,
    args: &[String],
) {
    let sub = args.first().map(|s| s.to_ascii_lowercase());
    match sub.as_deref() {
        None | Some("help" | "?") => {
            let page = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            send_help(sender, page);
        }
        Some("info" | "status") => cmd_info(runtime, sender),
        Some("menu" | "gui") => {
            let Some(player) = sender.as_player() else {
                send(
                    sender,
                    "&6[SW]&r &cOnly players can open the Waystones GUI.",
                );
                return;
            };
            if !runtime.can_command_menu(&player).await {
                send(
                    sender,
                    "&6[SW]&r &cYou do not have permission (requires stonywaystones:command.menu).",
                );
                return;
            }
            ui::open_waystone_menu(runtime, &player, None, None, false, false, 1).await;
        }
        Some("list") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            let page = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            cmd_list(runtime, sender, page).await;
        }
        Some("warp" | "tp") => {
            let Some(player) = sender.as_player() else {
                send(sender, "&6[SW]&r &cOnly players can warp.");
                return;
            };
            if !runtime.can_command_warp(&player).await {
                send(
                    sender,
                    "&6[SW]&r &cYou do not have permission (requires stonywaystones:command.warp).",
                );
                return;
            }
            let target_name = args[1..].join(" ");
            if target_name.trim().is_empty() {
                send(sender, "&6[SW]&r &cUsage: &b/ws warp <waystone>");
                return;
            }
            let ident = sender_identity(runtime, sender).await;
            let target_id = runtime
                .service
                .lock()
                .ok()
                .and_then(|s| resolve_visible_waystone(&s, &target_name, &ident).map(|w| w.id));
            let Some(id) = target_id else {
                send(sender, "&6[SW]&r &cWaystone not found.");
                return;
            };
            if let Err(err) = runtime.start_warp(&player, id, false, false).await {
                send(
                    sender,
                    &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
                );
            }
        }
        Some("give") => cmd_give(runtime, server, sender, &args[1..]).await,
        Some("place") => cmd_place(runtime, sender, &args[1..]).await,
        Some("rename") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_rename(runtime, sender, &args[1..]).await;
        }
        Some("icon") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_icon(runtime, sender, &args[1..]).await;
        }
        Some("visibility" | "vis") => cmd_visibility(runtime, sender, &args[1..]).await,
        Some("protect") => cmd_protect(runtime, sender, &args[1..]).await,
        Some("hologram" | "holo") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_hologram(runtime, sender, &args[1..]).await;
        }
        Some("share") => cmd_share(runtime, sender, &args[1..]).await,
        Some("hide") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_hide(runtime, sender, &args[1..], true).await;
        }
        Some("unhide") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_hide(runtime, sender, &args[1..], false).await;
        }
        Some("forget") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_forget(runtime, sender, &args[1..]).await;
        }
        Some("pin") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_pin(runtime, sender, &args[1..]).await;
        }
        Some("reorder") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_reorder(runtime, sender, &args[1..]).await;
        }
        Some("remove" | "delete") => {
            if !require_use_perm(runtime, sender).await {
                return;
            }
            cmd_remove(runtime, sender, &args[1..]).await;
        }
        Some("rebuild") => {
            if !sender_is_admin(sender).await {
                send(
                    sender,
                    "&6[SW]&r &cYou do not have permission (requires stonywaystones:admin).",
                );
                return;
            }
            let (rebuilt_ws, rebuilt_plates, skipped) = runtime.rebuild_all_monuments().await;
            send(
                sender,
                &format!(
                    "&6[SW]&r &aRebuilt &f{rebuilt_ws}&a Waystone monument(s) and &f{rebuilt_plates}&a Warp Plate(s) &7({skipped} skipped in unloaded worlds)&a."
                ),
            );
        }
        Some("reload") => cmd_reload(runtime, sender).await,
        Some(other) => {
            send(
                sender,
                &format!("&6[SW]&r &cUnknown subcommand '{other}'. &7Try: &b/ws help"),
            );
        }
    }
}

fn send_help(sender: &CommandSender, page: usize) {
    let page = page.clamp(1, 2);
    send(
        sender,
        &format!("&6[SW]&r &eStonyWaystones Help (Page {page}/2)"),
    );
    send(sender, "&8----------------------------------------");
    if page == 1 {
        send(
            sender,
            "&b/ws menu &8- &7Open the Waystones GUI / Bedrock Form",
        );
        send(
            sender,
            "&b/ws list [page] &8- &7List your visible Waystones",
        );
        send(
            sender,
            "&b/ws warp <name> &8- &7Teleport to a discovered/public Waystone",
        );
        send(
            sender,
            "&b/ws info &8- &7Show plugin version, storage counts, and settings",
        );
        send(
            sender,
            "&b/ws pin <name> &8- &7Pin or unpin a Waystone to the top",
        );
        send(
            sender,
            "&b/ws hide|unhide <name> &8- &7Hide or show a Waystone in your GUI",
        );
        send(
            sender,
            "&b/ws forget <name> &8- &7Forget a discovered Waystone",
        );
        send(
            sender,
            "&b/ws reorder <name> <up|down|top> &8- &7Customize your list order",
        );
        send(sender, "&7Next: &b/ws help 2 &7(Owner and Admin commands)");
    } else {
        send(
            sender,
            "&b/ws give <player> <item> [variant] [amount] &8- &7Give travel items",
        );
        send(
            sender,
            "&b/ws place <name> [variant] &8- &7Place a Waystone at your feet",
        );
        send(
            sender,
            "&b/ws rename <waystone> <new-name> &8- &7Rename a Waystone",
        );
        send(
            sender,
            "&b/ws icon <waystone> [item|reset] &8- &7Set or reset GUI icon",
        );
        send(
            sender,
            "&b/ws visibility <name> <discoverable|public|private> &8- &7Set visibility",
        );
        send(
            sender,
            "&b/ws protect <name> <on|off> &8- &7Toggle break and explosion protection",
        );
        send(
            sender,
            "&b/ws hologram <name> <on|off> &8- &7Show or hide a Waystone or Warp Plate hologram",
        );
        send(
            sender,
            "&b/ws share <name> <add|remove|list> [player] &8- &7Manage private shares",
        );
        send(
            sender,
            "&b/ws remove <name> &8- &7Dismantle a Waystone cleanly",
        );
        send(
            sender,
            "&b/ws rebuild &8| &b/ws reload &8- &7Rebuild monuments or reload config.toml",
        );
    }
}

fn cmd_info(runtime: &Arc<Runtime>, sender: &CommandSender) {
    let Ok(svc) = runtime.service.lock() else {
        return;
    };
    let cfg = svc.config();
    send(sender, "&6[SW]&r &eStonyWaystones Info");
    send(sender, "&8----------------------------------------");
    send(
        sender,
        &format!(
            "&7Version: &f{} &8| &7Platform: &fPumpkinMC",
            stonywaystones_core::VERSION
        ),
    );
    send(
        sender,
        &format!(
            "&7Waystones: &f{} &8| &7Warp Plates: &f{} &8| &7Players: &f{} &8| &7Rev: &f#{}",
            svc.waystone_count(),
            svc.warp_plate_count(),
            svc.player_count(),
            svc.revision()
        ),
    );
    send(
        sender,
        &format!(
            "&7Defaults: &fvisibility={}, protected={}, nameplates={}, plate-nameplates={}",
            cfg.general.default_visibility,
            cfg.general.default_protected,
            cfg.general.display_nameplates,
            cfg.general.display_warp_plate_nameplates
        ),
    );
    send(
        sender,
        &format!(
            "&7Limits: &fmax/player={}, min-dist={}b &8| &7Travel: &fcooldown={}s, cross-dim={}xp",
            cfg.limits.max_per_player,
            cfg.limits.min_distance_blocks,
            cfg.travel.cooldown_seconds,
            cfg.travel.xp_cost_levels_cross_dimension
        ),
    );
}

async fn cmd_list(runtime: &Arc<Runtime>, sender: &CommandSender, page: usize) {
    let (slice, show_coords) = if let Some(player) = sender.as_player() {
        let is_manager = runtime.is_manager(&player).await;
        let uuid = Runtime::uuid_of(&player);
        let name = player.get_name();
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        let list = svc.visible_waystones_for(uuid, &name, is_manager, None, false);
        (
            WaystoneService::paginate(&list, page, 8),
            svc.config().general.show_coordinates_in_gui,
        )
    } else {
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        let list: Vec<_> = svc.all_waystones().cloned().collect();
        (WaystoneService::paginate(&list, page, 12), true)
    };

    send(
        sender,
        &format!(
            "&6[SW]&r &eWaystones &7({} total, page {}/{})",
            slice.total_items, slice.page, slice.total_pages
        ),
    );
    if slice.items.is_empty() {
        send(sender, "&7  (none)");
        return;
    }
    for ws in slice.items {
        let coords = if show_coords {
            format!(
                " &8[{} {}, {}, {}]",
                ui::short_world_name(&ws.pos.coord.world),
                ws.pos.coord.x,
                ws.pos.coord.y,
                ws.pos.coord.z
            )
        } else {
            String::new()
        };
        send(
            sender,
            &format!("&7- &f{} &8({}){coords}", ws.name, ws.visibility.label()),
        );
    }
}

async fn cmd_give(
    runtime: &Arc<Runtime>,
    server: &Server,
    sender: &CommandSender,
    args: &[String],
) {
    if !sender_is_manager(runtime, sender).await {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:manage).",
        );
        return;
    }
    let Some(target_name) = args.first() else {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws give <player> <waystone|warp_stone|warp_scroll|return_scroll|bound_scroll|warp_plate> [variant] [amount]",
        );
        return;
    };
    let Some(item_arg) = args.get(1) else {
        send(
            sender,
            "&6[SW]&r &cMissing item type. &7Try: &b/ws give <player> waystone andesite 1",
        );
        return;
    };
    let Some(target) = server.get_player_by_name(target_name) else {
        send(
            sender,
            &format!("&6[SW]&r &cPlayer '{target_name}' is not online."),
        );
        return;
    };

    let has_variant = matches!(
        item_arg
            .trim()
            .to_ascii_lowercase()
            .replace('-', "_")
            .as_str(),
        "waystone" | "stone" | "warp_plate" | "warpplate"
    );
    let (variant_arg, amount_arg) = if has_variant {
        match args.get(2) {
            Some(a) if a.parse::<i64>().is_ok() && args.get(3).is_none() => {
                (None, Some(a.as_str()))
            }
            Some(a) => (Some(a.as_str()), args.get(3).map(String::as_str)),
            None => (None, None),
        }
    } else {
        (None, args.get(2).map(String::as_str))
    };

    let kind = match TravelItemKind::parse_cli(item_arg, variant_arg) {
        Ok(k) => k,
        Err(err) => {
            send(
                sender,
                &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
            );
            return;
        }
    };
    let amount = match amount_arg {
        None => 1u8,
        Some(raw) => match raw.parse::<i64>() {
            Ok(n) if (1..=64).contains(&n) => n as u8,
            _ => {
                send(
                    sender,
                    &format!("&6[SW]&r &cInvalid amount '{raw}' (expected a number from 1 to 64)."),
                );
                return;
            }
        },
    };

    let stack = items::build_item(kind, amount).await;
    let _ = target.get_inventory().give_item(stack, true).await;
    send(
        sender,
        &format!(
            "&6[SW]&r &aGave &f{amount}x {}&a to &f{}&a.",
            kind.pdc_kind(),
            target.get_name()
        ),
    );
}

async fn cmd_place(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if !sender_is_manager(runtime, sender).await {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:manage).",
        );
        return;
    }
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SW]&r &cOnly players can run /ws place.");
        return;
    };
    let Some(name) = args.first() else {
        send(sender, "&6[SW]&r &cUsage: &b/ws place \"<name>\" [variant]");
        return;
    };
    let variant = match args.get(1) {
        Some(v) => match v.parse::<WaystoneVariant>() {
            Ok(parsed) => parsed,
            Err(err) => {
                send(
                    sender,
                    &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
                );
                return;
            }
        },
        None => WaystoneVariant::StoneBrick,
    };

    let world = player.get_world();
    let pos = player.get_position();
    let coord = BlockCoord::new(
        monument::world_key(&world),
        pos.0.floor() as i32,
        pos.1.floor() as i32,
        pos.2.floor() as i32,
    );
    let icon_item = monument::detect_pedestal_icon(&world, &coord);
    let display_nameplates = runtime
        .service
        .lock()
        .map(|s| s.config().general.display_nameplates)
        .unwrap_or(true);

    let req = PlaceCheck {
        name: Some(name.clone()),
        variant,
        pos: DimensionPos {
            coord,
            yaw: player.get_yaw(),
        },
        icon_item,
        owner_uuid: Some(Runtime::uuid_of(&player)),
        owner_name: player.get_name(),
        is_manager: true,
        bypass_limit: true,
        now_epoch: Runtime::now_epoch(),
    };
    let placed = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        svc.place_waystone(req)
    };
    match placed {
        Ok(ws) => {
            monument::build_monument_blocks(&world, &ws).await;
            let np = monument::sync_nameplate(&world, &ws, display_nameplates).await;
            if let Ok(mut svc) = runtime.service.lock() {
                let _ = svc.set_nameplate_uuid(ws.id, np);
            }
            let (particles, sounds) = runtime.fx_flags();
            monument::play_activate_fx(&player, &ws.pos.coord, particles, sounds);
            send(
                sender,
                &format!("&6[SW]&r &aPlaced &f{}&a (&7{}&a).", ws.name, ws.variant),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_rename(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws rename \"<waystone>\" \"<new-name>\"",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let new_name = args[1..].join(" ");
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &args[0], &ident).map(|w| w.id) {
            Some(id) => svc.rename_waystone(id, ident.actor_uuid, ident.is_manager, &new_name),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_waystone_nameplate(runtime, &ws).await;
            ui::refresh_plates_targeting_waystone(runtime, ws.id).await;
            send(
                sender,
                &format!("&6[SW]&r &aRenamed Waystone to &f{}&a.", ws.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_icon(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    let Some(ws_name) = args.first() else {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws icon \"<waystone>\" [item|hand|reset]",
        );
        return;
    };
    let ident = sender_identity(runtime, sender).await;
    let mode = args.get(1).map(|s| s.trim().to_ascii_lowercase());

    let icon_key = match mode.as_deref() {
        None | Some("hand") => {
            let Some(player) = sender.as_player() else {
                send(
                    sender,
                    "&6[SW]&r &cConsole must pass an explicit item ID or 'reset'.",
                );
                return;
            };
            let Some(held) = player.get_inventory().get_main_hand() else {
                send(
                    sender,
                    "&6[SW]&r &cHold an item in your main hand, or specify an item ID / 'reset'.",
                );
                return;
            };
            held.get_registry_key().await
        }
        Some("reset") => {
            let ws_opt = runtime
                .service
                .lock()
                .ok()
                .and_then(|s| resolve_visible_waystone(&s, ws_name, &ident));
            let Some(ws) = ws_opt else {
                send(sender, "&6[SW]&r &cWaystone not found.");
                return;
            };
            let use_pedestal = runtime
                .service
                .lock()
                .map(|s| s.config().general.pedestal_block_icon)
                .unwrap_or(true);
            let pedestal = if use_pedestal {
                monument::find_world(&runtime.server, &ws.pos.coord.world)
                    .and_then(|w| monument::detect_pedestal_icon(&w, &ws.pos.coord))
            } else {
                None
            };
            pedestal.unwrap_or_else(|| ws.variant.item_material().to_owned())
        }
        Some(explicit) => explicit.to_owned(),
    };

    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, ws_name, &ident).map(|w| w.id) {
            Some(id) => svc.set_icon(id, ident.actor_uuid, ident.is_manager, &icon_key),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(ws) => send(
            sender,
            &format!(
                "&6[SW]&r &aUpdated icon for &f{}&a to &f{}&a.",
                ws.name, ws.icon_item
            ),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_visibility(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_visibility(&p).await
    {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:edit.visibility).",
        );
        return;
    }
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws visibility \"<waystone>\" <discoverable|public|private>",
        );
        return;
    }
    let vis = match args[1].parse::<Visibility>() {
        Ok(v) => v,
        Err(err) => {
            send(
                sender,
                &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
            );
            return;
        }
    };
    if vis == Visibility::Public
        && let Some(p) = sender.as_player()
        && !runtime.can_public_visibility(&p).await
    {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:visibility.public).",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &args[0], &ident).map(|w| w.id) {
            Some(id) => svc.set_visibility(id, ident.actor_uuid, ident.is_manager, vis),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_waystone_nameplate(runtime, &ws).await;
            send(
                sender,
                &format!(
                    "&6[SW]&r &aSet &f{}&a visibility to &f{}&a.",
                    ws.name,
                    ws.visibility.label()
                ),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_protect(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_protection(&p).await
    {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:edit.protection).",
        );
        return;
    }
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws protect \"<waystone>\" <on|off>",
        );
        return;
    }
    let enabled = match args[1].to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => true,
        "off" | "false" | "no" => false,
        other => {
            send(
                sender,
                &format!("&6[SW]&r &cInvalid value '{other}' (expected on or off)."),
            );
            return;
        }
    };
    let ident = sender_identity(runtime, sender).await;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &args[0], &ident).map(|w| w.id) {
            Some(id) => svc.set_protected(id, ident.actor_uuid, ident.is_manager, enabled),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_waystone_nameplate(runtime, &ws).await;
            let state = if ws.protected { "enabled" } else { "disabled" };
            send(
                sender,
                &format!("&6[SW]&r &aProtection {state} for &f{}&a.", ws.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_hologram(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws hologram \"<name>\" <on|off>",
        );
        return;
    }
    let show = match args[1].to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "show" => true,
        "off" | "false" | "no" | "hide" => false,
        other => {
            send(
                sender,
                &format!("&6[SW]&r &cInvalid value '{other}' (expected on or off)."),
            );
            return;
        }
    };
    let ident = sender_identity(runtime, sender).await;
    enum HoloTarget {
        Waystone(stonywaystones_core::Waystone),
        Plate(stonywaystones_core::WarpPlate),
    }
    let res: stonywaystones_core::Result<HoloTarget> = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        if let Some(ws) = resolve_visible_waystone(&svc, &args[0], &ident) {
            svc.set_show_hologram(ws.id, ident.actor_uuid, ident.is_manager, show)
                .map(HoloTarget::Waystone)
        } else if let Some(plate) = svc.warp_plate_by_name(&args[0]).cloned() {
            svc.set_warp_plate_show_hologram(plate.id, ident.actor_uuid, ident.is_manager, show)
                .map(HoloTarget::Plate)
        } else {
            Err(stonywaystones_core::Error::WaystoneNotFound)
        }
    };
    match res {
        Ok(HoloTarget::Waystone(ws)) => {
            ui::refresh_waystone_nameplate(runtime, &ws).await;
            let state = if ws.show_hologram { "shown" } else { "hidden" };
            send(
                sender,
                &format!("&6[SW]&r &aHologram {state} for Waystone &f{}&a.", ws.name),
            );
        }
        Ok(HoloTarget::Plate(plate)) => {
            ui::refresh_warp_plate_nameplate(runtime, &plate).await;
            let state = if plate.show_hologram {
                "shown"
            } else {
                "hidden"
            };
            send(
                sender,
                &format!(
                    "&6[SW]&r &aHologram {state} for Warp Plate &f{}&a.",
                    plate.name
                ),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_share(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_share(&p).await
    {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:edit.share).",
        );
        return;
    }
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws share \"<waystone>\" <add|remove|list> [player]",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let action = args[1].to_ascii_lowercase();
    let Ok(mut svc) = runtime.service.lock() else {
        return;
    };
    let Some(ws) = resolve_visible_waystone(&svc, &args[0], &ident) else {
        send(sender, "&6[SW]&r &cWaystone not found.");
        return;
    };
    match action.as_str() {
        "list" => {
            if let Some(actor) = ident.actor_uuid
                && !svc.can_edit(&ws, actor, ident.is_manager)
            {
                send(
                    sender,
                    "&6[SW]&r &cOnly the waystone owner or a manager can view its share list.",
                );
                return;
            }
            let list = if ws.shared_with.is_empty() {
                "(none)".to_owned()
            } else {
                ws.shared_with.join(", ")
            };
            send(
                sender,
                &format!("&6[SW]&r &eShared with ({}): &f{list}", ws.name),
            );
        }
        "add" => {
            let Some(target) = args.get(2) else {
                send(
                    sender,
                    "&6[SW]&r &cUsage: &b/ws share \"<waystone>\" add <player>",
                );
                return;
            };
            match svc.share_add(ws.id, ident.actor_uuid, ident.is_manager, target) {
                Ok(true) => send(
                    sender,
                    &format!("&6[SW]&r &aShared &f{}&a with &f{target}&a.", ws.name),
                ),
                Ok(false) => send(
                    sender,
                    &format!("&6[SW]&r &7{target} already has access to {}.", ws.name),
                ),
                Err(err) => send(
                    sender,
                    &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
                ),
            }
        }
        "remove" => {
            let Some(target) = args.get(2) else {
                send(
                    sender,
                    "&6[SW]&r &cUsage: &b/ws share \"<waystone>\" remove <player>",
                );
                return;
            };
            match svc.share_remove(ws.id, ident.actor_uuid, ident.is_manager, target) {
                Ok(true) => send(
                    sender,
                    &format!("&6[SW]&r &eRemoved &f{target}&e from &f{}&e.", ws.name),
                ),
                Ok(false) => send(
                    sender,
                    &format!("&6[SW]&r &7{target} was not in {}'s share list.", ws.name),
                ),
                Err(err) => send(
                    sender,
                    &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
                ),
            }
        }
        _ => send(
            sender,
            "&6[SW]&r &cUsage: &b/ws share \"<waystone>\" <add|remove|list> [player]",
        ),
    }
}

async fn cmd_hide(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String], hidden: bool) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SW]&r &cOnly players can hide/unhide waystones.");
        return;
    };
    let name = args.join(" ");
    if name.trim().is_empty() {
        let verb = if hidden { "hide" } else { "unhide" };
        send(
            sender,
            &format!("&6[SW]&r &cUsage: &b/ws {verb} <waystone>"),
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc.set_hidden(uuid, &pname, id, hidden).map(|()| clean),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(clean) => {
            let verb = if hidden { "Hidden" } else { "Restored" };
            send(
                sender,
                &format!("&6[SW]&r &a{verb} &f{clean}&a in your Waystones list."),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_forget(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SW]&r &cOnly players can forget waystones.");
        return;
    };
    let name = args.join(" ");
    if name.trim().is_empty() {
        send(sender, "&6[SW]&r &cUsage: &b/ws forget <waystone>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc
                .forget_waystone(uuid, id)
                .map(|removed| (removed, clean)),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok((true, clean)) => send(sender, &format!("&6[SW]&r &eForgot Waystone &f{clean}&e.")),
        Ok((false, clean)) => send(
            sender,
            &format!("&6[SW]&r &7You had not discovered {clean}."),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_pin(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SW]&r &cOnly players can pin waystones.");
        return;
    };
    let name = args.join(" ");
    if name.trim().is_empty() {
        send(sender, "&6[SW]&r &cUsage: &b/ws pin <waystone>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc.toggle_pin(uuid, &pname, id).map(|p| (p, clean)),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok((true, clean)) => send(
            sender,
            &format!("&6[SW]&r &aPinned &f{clean}&a to the top of your list."),
        ),
        Ok((false, clean)) => send(sender, &format!("&6[SW]&r &eUnpinned &f{clean}&e.")),
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_reorder(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    let Some(player) = sender.as_player() else {
        send(
            sender,
            "&6[SW]&r &cOnly players can reorder their waystone list.",
        );
        return;
    };
    if args.len() < 2 {
        send(
            sender,
            "&6[SW]&r &cUsage: &b/ws reorder \"<waystone>\" <up|down|top>",
        );
        return;
    }
    let action = match args[1].to_ascii_lowercase().as_str() {
        "up" => ReorderAction::Up,
        "down" => ReorderAction::Down,
        "top" => ReorderAction::Top,
        other => {
            send(
                sender,
                &format!("&6[SW]&r &cInvalid direction '{other}' (expected up, down, or top)."),
            );
            return;
        }
    };
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let is_manager = ident.is_manager;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &args[0], &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc
                .reorder_waystone(uuid, &pname, is_manager, id, action)
                .map(|()| clean),
            None => Err(stonywaystones_core::Error::WaystoneNotFound),
        }
    };
    match res {
        Ok(clean) => send(
            sender,
            &format!("&6[SW]&r &aUpdated order for &f{clean}&a."),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_remove(runtime: &Arc<Runtime>, sender: &CommandSender, args: &[String]) {
    let name = args.join(" ");
    if name.trim().is_empty() {
        send(sender, "&6[SW]&r &cUsage: &b/ws remove <waystone>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let (linked_plates, res) = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_waystone(&svc, &name, &ident).map(|w| w.id) {
            Some(id) => {
                let plates = svc.warp_plates_targeting(id);
                let r = svc.remove_waystone_by_command(id, ident.actor_uuid, ident.is_manager);
                (plates, r)
            }
            None => (
                Vec::new(),
                Err(stonywaystones_core::Error::WaystoneNotFound),
            ),
        }
    };
    match res {
        Ok(removed) => {
            if let Some(world) = monument::find_world(&runtime.server, &removed.pos.coord.world) {
                monument::remove_nameplate(&world, &removed);
                monument::clear_monument_blocks(&world, &removed).await;
            }
            for mut plate in linked_plates {
                plate.target_waystone = None;
                ui::refresh_warp_plate_nameplate(runtime, &plate).await;
            }
            send(
                sender,
                &format!("&6[SW]&r &eRemoved Waystone &f{}&e.", removed.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SW]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_reload(runtime: &Arc<Runtime>, sender: &CommandSender) {
    if !sender_is_admin(sender).await {
        send(
            sender,
            "&6[SW]&r &cYou do not have permission (requires stonywaystones:admin).",
        );
        return;
    }
    let cfg_path = runtime.data_dir.join("config.toml");
    let cfg = match Config::ensure_file(&cfg_path) {
        Ok(c) => c,
        Err(err) => {
            send(
                sender,
                &format!("&6[SW]&r &cFailed to reload config.toml: {err}"),
            );
            return;
        }
    };
    if let Ok(mut svc) = runtime.service.lock() {
        svc.set_config(cfg);
    }
    let (rebuilt_ws, rebuilt_plates, _) = runtime.rebuild_all_monuments().await;
    send(
        sender,
        &format!(
            "&6[SW]&r &aReloaded config.toml and synced &f{rebuilt_ws}&a Waystone nameplate(s) and &f{rebuilt_plates}&a Warp Plate nameplate(s)."
        ),
    );
}
