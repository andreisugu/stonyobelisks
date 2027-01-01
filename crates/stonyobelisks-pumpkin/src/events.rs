//! Pumpkin event handlers for placement, protection, explosions, travel items, GUIs, Forms, and Link Plates.

use std::collections::HashMap;
use std::sync::Arc;

use pumpkin_plugin_api::common::{ClickType, GameMode, Hand, Position};
use pumpkin_plugin_api::events::{
    BedrockFormResponseEvent, BlockBreakEvent, BlockDestroyEvent, BlockPlaceEvent, CraftItemEvent,
    EntityDamageEvent, EntityExplodeEvent, EntityPickupItemEvent, EventHandler, EventRef,
    InventoryClickEvent, InventoryCloseEvent, InventoryOpenEvent, PacketReceivedEvent,
    PlayerChatEvent, PlayerInteractEvent, PlayerJoinEvent, PlayerLeaveEvent, PlayerMoveEvent,
};
use pumpkin_plugin_api::events_wit::{InteractAction, ServerboundPacket};
use pumpkin_plugin_api::host::sounds::{Sound, SoundCategory};
use pumpkin_plugin_api::java_packets::ServerboundPacket as JavaServerboundPacket;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::screens_wit::Screen;
use pumpkin_plugin_api::{Server, scheduler};
use stonyobelisks_core::recipes::{
    compute_missing_items, deduct_ingredients, is_candidate_output, is_discovery_trigger_item,
    match_crafted_recipe, qualify_item_id, ratchet_baseline, reconcile_crafted_output,
};
use stonyobelisks_core::{
    BlockCoord, DimensionPos, LinkPlateVariant, ObeliskVariant, PlaceCheck, TravelItemKind,
};
use uuid::Uuid;

use crate::items;
use crate::monument;
use crate::runtime::{CraftingSession, Runtime, SignPromptAction};
use crate::ui;
use crate::{
    PLACE_PERM, USE_BOUND_PEARL_PERM, USE_GILDED_EYE_PERM, USE_LINK_PLATES_PERM, USE_LODESTAR_PERM,
    USE_OBELISKS_PERM, USE_RECALL_SHARD_PERM,
};

/// Forces an unconditional client slot packet on tick +1 so a cancelled placement never hides
/// the player's held item client-side (`inv.sync()` is diff-only in Pumpkin).
fn resync_inventory_after_cancel(player_uuid: Uuid) {
    let wit_id = monument::to_wit_uuid(player_uuid);
    scheduler::schedule_delayed_task(1, move |server| async move {
        if let Some(p) = server.get_player_by_uuid(wit_id) {
            let inv = p.get_inventory();
            if let Some(main) = inv.get_main_hand() {
                inv.set_main_hand(Some(main)).await;
            }
            if let Some(off) = inv.get_off_hand() {
                inv.set_off_hand(Some(off)).await;
            }
            inv.sync();
        }
    });
}

/// Handles placing craftable Obelisks and Link Plates.
pub struct OnBlockPlace {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<BlockPlaceEvent> for OnBlockPlace {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let inv = ev.player.get_inventory();

        let identified = match inv.get_main_hand() {
            Some(ref stack) => items::identify_item(stack).await,
            None => None,
        }
        .or(match inv.get_off_hand() {
            Some(ref stack) => items::identify_item(stack).await,
            None => None,
        });

        let Some(identified) = identified else {
            return;
        };

        let world = ev.player.get_world();
        let coord = BlockCoord::new(
            monument::world_key(&world),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        let player_uuid = Runtime::uuid_of(&ev.player);
        let player_name = ev.player.get_name();

        match identified.kind {
            TravelItemKind::Obelisk(variant) => {
                if !ev.player.has_permission(PLACE_PERM.to_owned()).await
                    && !self.runtime.is_manager(&ev.player).await
                {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to place Obelisks.",
                    );
                    resync_inventory_after_cancel(player_uuid);
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                if !monument::top_space_is_clear(&world, &coord) {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cNeed 1 empty block directly above to build an Obelisk.",
                    );
                    resync_inventory_after_cancel(player_uuid);
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }

                let is_manager = self.runtime.is_manager(&ev.player).await;
                let bypass_place_limit = self.runtime.bypasses_place_limit(&ev.player).await;
                let bypass_blacklist = self.runtime.bypasses_blacklist(&ev.player).await;
                let benefits = self.runtime.effective_benefits_for(&ev.player).await;
                let (allow_anvil, pedestal_icon, display_nameplates) = {
                    let Ok(svc) = self.runtime.service.lock() else {
                        return;
                    };
                    (
                        svc.config().general.allow_anvil_rename,
                        svc.config().general.pedestal_block_icon,
                        svc.config().general.display_nameplates,
                    )
                };

                let icon_item = if pedestal_icon {
                    monument::detect_pedestal_icon(&world, &coord)
                } else {
                    None
                };

                let req = PlaceCheck {
                    name: if allow_anvil {
                        identified.custom_name
                    } else {
                        None
                    },
                    variant,
                    pos: DimensionPos {
                        coord: coord.clone(),
                        yaw: ev.player.get_yaw(),
                    },
                    icon_item,
                    owner_uuid: Some(player_uuid),
                    owner_name: player_name,
                    is_manager,
                    bypass_place_limit,
                    bypass_blacklist,
                    benefits,
                    now_epoch: Runtime::now_epoch(),
                };

                let placed = {
                    let Ok(mut svc) = self.runtime.service.lock() else {
                        return;
                    };
                    svc.place_obelisk(req)
                };

                match placed {
                    Ok(ws) => {
                        // Do NOT mutate `base_pos` inside `BlockPlaceEvent`: Pumpkin commits the
                        // placed block and consumes the survival item immediately after this event
                        // returns. Finalize the 2-block carved monolith and nameplate on tick +1.
                        let rt = self.runtime.clone();
                        let ws_clone = ws.clone();
                        let wit_player = monument::to_wit_uuid(player_uuid);
                        scheduler::schedule_delayed_task(1, move |server| async move {
                            let Some(w) = monument::find_world(&server, &ws_clone.pos.coord.world)
                            else {
                                return;
                            };
                            let base_state =
                                w.get_block_state(monument::to_block_pos(&ws_clone.pos.coord));
                            if base_state.is_air {
                                // Vanilla placement was aborted (e.g. spawn protection); roll back cleanly.
                                if let Ok(mut svc) = rt.service.lock() {
                                    let _ = svc.remove_obelisk(ws_clone.id, None, true);
                                }
                                if let Some(p) = server.get_player_by_uuid(wit_player) {
                                    let inv = p.get_inventory();
                                    if let Some(main) = inv.get_main_hand() {
                                        inv.set_main_hand(Some(main)).await;
                                    }
                                    if let Some(off) = inv.get_off_hand() {
                                        inv.set_off_hand(Some(off)).await;
                                    }
                                    inv.sync();
                                }
                                return;
                            }
                            monument::build_monument_blocks(&w, &ws_clone).await;
                            let np =
                                monument::sync_nameplate(&w, &ws_clone, display_nameplates).await;
                            if let Ok(mut svc) = rt.service.lock() {
                                let _ = svc.set_nameplate_uuid(ws_clone.id, np);
                            }
                            if let Some(p) = server.get_player_by_uuid(wit_player) {
                                let (particles, sounds) = rt.fx_flags();
                                monument::play_activate_fx(
                                    &p,
                                    &ws_clone.pos.coord,
                                    particles,
                                    sounds,
                                );
                                Runtime::send_player(
                                    &p,
                                    &format!(
                                        "&6[SO]&r &aPlaced Obelisk &f{}&a (&7{}&a). Right-click it to travel or manage settings.",
                                        ws_clone.name,
                                        ws_clone.visibility.label()
                                    ),
                                );
                            }
                        });
                    }
                    Err(err) => {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        );
                        resync_inventory_after_cancel(player_uuid);
                        ev.cancelled = true;
                        let _ = event.set(ev);
                    }
                }
            }
            TravelItemKind::LinkPlate(variant) => {
                if !ev.player.has_permission(PLACE_PERM.to_owned()).await
                    && !self.runtime.is_manager(&ev.player).await
                {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to place Link Plates.",
                    );
                    resync_inventory_after_cancel(player_uuid);
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                let is_manager = self.runtime.is_manager(&ev.player).await;
                let bypass_plate_limit = self.runtime.bypasses_plate_limit(&ev.player).await;
                let benefits = self.runtime.effective_benefits_for(&ev.player).await;
                let placed = {
                    let Ok(mut svc) = self.runtime.service.lock() else {
                        return;
                    };
                    svc.place_link_plate(
                        DimensionPos {
                            coord: coord.clone(),
                            yaw: ev.player.get_yaw(),
                        },
                        variant,
                        Some(player_uuid),
                        player_name,
                        identified.custom_name,
                        is_manager,
                        bypass_plate_limit,
                        benefits.max_link_plates_per_player,
                        Runtime::now_epoch(),
                    )
                };
                match placed {
                    Ok(plate) => {
                        let rt = self.runtime.clone();
                        let plate_clone = plate.clone();
                        let wit_player = monument::to_wit_uuid(player_uuid);
                        scheduler::schedule_delayed_task(1, move |server| async move {
                            let Some(w) =
                                monument::find_world(&server, &plate_clone.pos.coord.world)
                            else {
                                return;
                            };
                            let base_state =
                                w.get_block_state(monument::to_block_pos(&plate_clone.pos.coord));
                            if base_state.is_air {
                                if let Ok(mut svc) = rt.service.lock() {
                                    let _ = svc.remove_link_plate(plate_clone.id, None, true);
                                }
                                if let Some(p) = server.get_player_by_uuid(wit_player) {
                                    let inv = p.get_inventory();
                                    if let Some(main) = inv.get_main_hand() {
                                        inv.set_main_hand(Some(main)).await;
                                    }
                                    if let Some(off) = inv.get_off_hand() {
                                        inv.set_off_hand(Some(off)).await;
                                    }
                                    inv.sync();
                                }
                                return;
                            }
                            ui::refresh_link_plate_nameplate(&rt, &plate_clone).await;
                            if let Some(p) = server.get_player_by_uuid(wit_player) {
                                let (particles, sounds) = rt.fx_flags();
                                monument::play_activate_fx(
                                    &p,
                                    &plate_clone.pos.coord,
                                    particles,
                                    sounds,
                                );
                                Runtime::send_player(
                                    &p,
                                    &format!(
                                        "&6[SO]&r &aPlaced &f{}&a. Sneak + right-click it to link a destination Obelisk.",
                                        plate_clone.name
                                    ),
                                );
                            }
                        });
                    }
                    Err(err) => {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        );
                        resync_inventory_after_cancel(player_uuid);
                        ev.cancelled = true;
                        let _ = event.set(ev);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Handles breaking Obelisks and Link Plates with ownership/protection checks and clean drops.
pub struct OnBlockBreak {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<BlockBreakEvent> for OnBlockBreak {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let coord = BlockCoord::new(
            monument::world_key(&ev.target_world),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        if self.runtime.is_sign_prompt_block(&coord) {
            ev.should_drop = false;
            ev.cancelled = true;
            let _ = event.set(ev);
            return;
        }

        let (found_ws, found_plate, plate_above) = {
            let Ok(svc) = self.runtime.service.lock() else {
                return;
            };
            (
                svc.obelisk_at(&coord).cloned(),
                svc.link_plate_at(&coord).cloned(),
                svc.link_plate_at(&coord.above()).cloned(),
            )
        };

        if let Some(ws) = found_ws {
            let (actor_uuid, is_manager, is_creative) = match ev.player {
                Some(ref p) => (
                    Some(Runtime::uuid_of(p)),
                    self.runtime.is_manager(p).await,
                    p.get_gamemode() == GameMode::Creative,
                ),
                None => (None, false, false),
            };

            let (linked_plates, remove_res) = {
                let Ok(mut svc) = self.runtime.service.lock() else {
                    return;
                };
                let plates = svc.link_plates_targeting(ws.id);
                let res = svc.remove_obelisk(ws.id, actor_uuid, is_manager);
                (plates, res)
            };

            match remove_res {
                Ok(removed) => {
                    monument::remove_nameplate(&ev.target_world, &removed);
                    monument::clear_monument_blocks(&ev.target_world, &removed).await;
                    for mut plate in linked_plates {
                        plate.target_obelisk = None;
                        ui::refresh_link_plate_nameplate(&self.runtime, &plate).await;
                    }

                    if !is_creative {
                        let drop =
                            items::build_named_obelisk_drop(removed.variant, &removed.name).await;
                        let drop_pos: Position = (
                            f64::from(removed.pos.coord.x) + 0.5,
                            f64::from(removed.pos.coord.y) + 0.5,
                            f64::from(removed.pos.coord.z) + 0.5,
                        );
                        let _ = ev
                            .target_world
                            .spawn_item_with_uuid(
                                drop_pos,
                                drop,
                                monument::to_wit_uuid(Uuid::new_v4()),
                                0.0,
                                0.0,
                            )
                            .await;
                    }
                    if let Some(ref p) = ev.player {
                        Runtime::send_player(
                            p,
                            &format!("&6[SO]&r &eRemoved Obelisk &f{}&e.", removed.name),
                        );
                    }
                    ev.should_drop = false;
                    let _ = event.set(ev);
                }
                Err(err) => {
                    if let Some(ref p) = ev.player {
                        Runtime::send_player(
                            p,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        );
                    }
                    ev.cancelled = true;
                    let _ = event.set(ev);
                }
            }
            return;
        }

        if let Some(plate) = found_plate {
            let (actor_uuid, is_manager, is_creative) = match ev.player {
                Some(ref p) => (
                    Some(Runtime::uuid_of(p)),
                    self.runtime.is_manager(p).await,
                    p.get_gamemode() == GameMode::Creative,
                ),
                None => (None, false, false),
            };
            let remove_res = {
                let Ok(mut svc) = self.runtime.service.lock() else {
                    return;
                };
                svc.remove_link_plate(plate.id, actor_uuid, is_manager)
            };
            match remove_res {
                Ok(removed) => {
                    monument::remove_link_plate_nameplate(&ev.target_world, &removed);
                    monument::clear_link_plate_block(&ev.target_world, &removed).await;
                    if !is_creative {
                        let drop =
                            items::build_item(TravelItemKind::LinkPlate(removed.variant), 1).await;
                        let drop_pos: Position = (
                            f64::from(removed.pos.coord.x) + 0.5,
                            f64::from(removed.pos.coord.y) + 0.3,
                            f64::from(removed.pos.coord.z) + 0.5,
                        );
                        let _ = ev
                            .target_world
                            .spawn_item_with_uuid(
                                drop_pos,
                                drop,
                                monument::to_wit_uuid(Uuid::new_v4()),
                                0.0,
                                0.0,
                            )
                            .await;
                    }
                    if let Some(ref p) = ev.player {
                        Runtime::send_player(
                            p,
                            &format!("&6[SO]&r &eRemoved &f{}&e.", removed.name),
                        );
                    }
                    ev.should_drop = false;
                    let _ = event.set(ev);
                }
                Err(err) => {
                    if let Some(ref p) = ev.player {
                        Runtime::send_player(
                            p,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        );
                    }
                    ev.cancelled = true;
                    let _ = event.set(ev);
                }
            }
            return;
        }

        if let Some(plate) = plate_above {
            let (actor_uuid, is_manager, is_creative) = match ev.player {
                Some(ref p) => (
                    Some(Runtime::uuid_of(p)),
                    self.runtime.is_manager(p).await,
                    p.get_gamemode() == GameMode::Creative,
                ),
                None => (None, false, false),
            };
            let allowed = is_manager
                || !plate.protected
                || actor_uuid.is_some_and(|u| plate.owner_uuid == Some(u));
            if !allowed {
                if let Some(ref p) = ev.player {
                    Runtime::send_player(
                        p,
                        "&6[SO]&r &cYou cannot break the block beneath a protected Link Plate.",
                    );
                }
                ev.cancelled = true;
                let _ = event.set(ev);
                return;
            }
            let remove_res = {
                let Ok(mut svc) = self.runtime.service.lock() else {
                    return;
                };
                svc.remove_link_plate(plate.id, actor_uuid, is_manager)
            };
            if let Ok(removed) = remove_res {
                monument::remove_link_plate_nameplate(&ev.target_world, &removed);
                monument::clear_link_plate_block(&ev.target_world, &removed).await;
                if !is_creative {
                    let drop =
                        items::build_item(TravelItemKind::LinkPlate(removed.variant), 1).await;
                    let drop_pos: Position = (
                        f64::from(removed.pos.coord.x) + 0.5,
                        f64::from(removed.pos.coord.y) + 0.3,
                        f64::from(removed.pos.coord.z) + 0.5,
                    );
                    let _ = ev
                        .target_world
                        .spawn_item_with_uuid(
                            drop_pos,
                            drop,
                            monument::to_wit_uuid(Uuid::new_v4()),
                            0.0,
                            0.0,
                        )
                        .await;
                }
                if let Some(ref p) = ev.player {
                    Runtime::send_player(p, &format!("&6[SO]&r &eRemoved &f{}&e.", removed.name));
                }
            }
        }
    }
}

/// Cleans up unprotected obelisks and link plates destroyed by non-player world mechanics.
pub struct OnBlockDestroy {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<BlockDestroyEvent> for OnBlockDestroy {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockDestroyEvent>) {
        let Ok(ev) = event.get() else { return };
        let coord = BlockCoord::new(
            monument::world_key(&ev.target_world),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        let (unprotected_ws, unprotected_plate) = {
            let Ok(svc) = self.runtime.service.lock() else {
                return;
            };
            let ws = svc.obelisk_at(&coord).filter(|w| !w.protected).cloned();
            let plate = svc
                .link_plate_at(&coord)
                .or_else(|| svc.link_plate_at(&coord.above()))
                .filter(|p| !p.protected)
                .cloned();
            (ws, plate)
        };
        if let Some(ws) = unprotected_ws {
            let linked_plates = if let Ok(mut svc) = self.runtime.service.lock() {
                let plates = svc.link_plates_targeting(ws.id);
                let _ = svc.remove_obelisk(ws.id, None, true);
                plates
            } else {
                Vec::new()
            };
            monument::remove_nameplate(&ev.target_world, &ws);
            monument::clear_monument_blocks(&ev.target_world, &ws).await;
            for mut plate in linked_plates {
                plate.target_obelisk = None;
                ui::refresh_link_plate_nameplate(&self.runtime, &plate).await;
            }
        }
        if let Some(plate) = unprotected_plate {
            if let Ok(mut svc) = self.runtime.service.lock() {
                let _ = svc.remove_link_plate(plate.id, None, true);
            }
            monument::remove_link_plate_nameplate(&ev.target_world, &plate);
            monument::clear_link_plate_block(&ev.target_world, &plate).await;
        }
    }
}

/// Protects obelisks and link plates with `protected = true` from explosions (Creepers, TNT, Withers).
pub struct OnEntityExplode {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<EntityExplodeEvent> for OnEntityExplode {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityExplodeEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || ev.affected_blocks.is_empty() {
            return;
        }
        let world_key = monument::world_key(&ev.target_world);
        let before = ev.affected_blocks.len();
        {
            let Ok(svc) = self.runtime.service.lock() else {
                return;
            };
            ev.affected_blocks.retain(|pos| {
                let coord = BlockCoord::new(world_key.clone(), pos.x, pos.y, pos.z);
                !svc.is_explosion_protected(&coord)
            });
        }
        ev.affected_blocks.retain(|pos| {
            let coord = BlockCoord::new(world_key.clone(), pos.x, pos.y, pos.z);
            !self.runtime.is_sign_prompt_block(&coord)
        });
        if ev.affected_blocks.len() != before {
            let _ = event.set(ev);
        }
    }
}

/// Handles right-clicking Obelisks, Link Plates, Lodestars, and Activators.
pub struct OnPlayerInteract {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PlayerInteractEvent> for OnPlayerInteract {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || ev.hand != Hand::Right {
            return;
        }
        if !matches!(
            ev.action,
            InteractAction::RightClickBlock | InteractAction::RightClickAir
        ) {
            return;
        }

        let player_uuid = Runtime::uuid_of(&ev.player);
        let player_name = ev.player.get_name();
        let held_item = ev.player.get_inventory().get_main_hand();
        let held_id = match held_item {
            Some(ref stack) => items::identify_item(stack).await,
            None => None,
        };

        // 1. Right-click on a physical Obelisk or Link Plate
        if ev.action == InteractAction::RightClickBlock
            && let Some(pos) = ev.clicked_pos
        {
            let world_key = monument::world_key(&ev.player.get_world());
            let coord = BlockCoord::new(world_key, pos.x, pos.y, pos.z);

            let (ws, plate) = {
                let Ok(svc) = self.runtime.service.lock() else {
                    return;
                };
                (
                    svc.obelisk_at(&coord).cloned(),
                    svc.link_plate_at(&coord).cloned(),
                )
            };

            if let Some(ws) = ws {
                if !self.runtime.can_use(&ev.player, USE_OBELISKS_PERM).await {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to use Obelisks.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }

                if ev.player.is_sneaking()
                    && let Some(ref info) = held_id
                    && info.kind == TravelItemKind::BoundPearl
                    && let Some(stack) = held_item
                {
                    if !self.runtime.can_use(&ev.player, USE_BOUND_PEARL_PERM).await {
                        Runtime::send_player(
                            &ev.player,
                            "&6[SO]&r &cYou do not have permission to use Bound Pearls.",
                        );
                        ev.cancelled = true;
                        let _ = event.set(ev);
                        return;
                    }
                    let now_ms = Runtime::now_millis();
                    let recently_bound =
                        self.runtime
                            .bind_debounce_ms
                            .lock()
                            .ok()
                            .is_some_and(|mut map| {
                                if let Some(&prev) = map.get(&player_uuid)
                                    && now_ms.saturating_sub(prev) < 300
                                {
                                    return true;
                                }
                                map.insert(player_uuid, now_ms);
                                false
                            });
                    if !recently_bound {
                        items::bind_pearl_item(&stack, ws.id, &ws.name).await;
                        ev.player.get_inventory().set_main_hand(Some(stack)).await;
                        let (particles, sounds) = self.runtime.fx_flags();
                        monument::play_activate_fx(&ev.player, &ws.pos.coord, particles, sounds);
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &aBound Pearl to Obelisk &f{}&a.", ws.name),
                        );
                    }
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }

                let newly = {
                    let Ok(mut svc) = self.runtime.service.lock() else {
                        return;
                    };
                    svc.discover(player_uuid, &player_name, ws.id)
                        .unwrap_or(false)
                };
                if newly {
                    let (particles, sounds) = self.runtime.fx_flags();
                    monument::play_activate_fx(&ev.player, &ws.pos.coord, particles, sounds);
                    Runtime::send_player(
                        &ev.player,
                        &format!("&6[SO]&r &aDiscovered Obelisk &f&l{}&a!", ws.name),
                    );
                }

                ui::open_obelisk_menu(
                    &self.runtime,
                    &ev.player,
                    Some(ws.id),
                    None,
                    false,
                    false,
                    1,
                )
                .await;
                ev.cancelled = true;
                let _ = event.set(ev);
                return;
            }

            if let Some(plate) = plate
                && ev.player.is_sneaking()
            {
                let is_manager = self.runtime.is_manager(&ev.player).await;
                if !is_manager && plate.owner_uuid != Some(player_uuid) {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cOnly the Link Plate owner or a manager can link it.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                ui::open_obelisk_menu(
                    &self.runtime,
                    &ev.player,
                    None,
                    Some(plate.id),
                    false,
                    false,
                    1,
                )
                .await;
                ev.cancelled = true;
                let _ = event.set(ev);
                return;
            }
        }

        // 2. Travel items used in hand
        let Some(held_info) = held_id else { return };

        // A cancelled block click can be retried by the client as an air
        // click; swallow the duplicate so activators are not consumed twice.
        let duplicate_use = self
            .runtime
            .use_debounce_ms
            .lock()
            .ok()
            .is_some_and(|mut map| {
                let now_ms = Runtime::now_millis();
                if let Some(&prev) = map.get(&player_uuid)
                    && now_ms.saturating_sub(prev) < 500
                {
                    return true;
                }
                map.insert(player_uuid, now_ms);
                false
            });
        if duplicate_use {
            ev.cancelled = true;
            let _ = event.set(ev);
            return;
        }

        match held_info.kind {
            TravelItemKind::Lodestar => {
                if !self.runtime.can_use(&ev.player, USE_LODESTAR_PERM).await {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to use Lodestars.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                let bypass = self.runtime.travel_bypass_for(&ev.player, false).await;
                if !bypass.cooldown {
                    let rem = self
                        .runtime
                        .service
                        .lock()
                        .map(|s| s.lodestar_remaining_cooldown(player_uuid, Runtime::now_epoch()))
                        .unwrap_or(0);
                    if rem > 0 {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &cYour Lodestar is recharging ({rem}s remaining)."),
                        );
                        ev.cancelled = true;
                        let _ = event.set(ev);
                        return;
                    }
                }
                ui::open_obelisk_menu(&self.runtime, &ev.player, None, None, true, false, 1).await;
                ev.cancelled = true;
                let _ = event.set(ev);
            }
            TravelItemKind::GildedEye => {
                if !self.runtime.can_use(&ev.player, USE_GILDED_EYE_PERM).await {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to use Gilded Eyes.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                ui::open_obelisk_menu(&self.runtime, &ev.player, None, None, false, true, 1).await;
                ev.cancelled = true;
                let _ = event.set(ev);
            }
            TravelItemKind::RecallShard => {
                if !self
                    .runtime
                    .can_use(&ev.player, USE_RECALL_SHARD_PERM)
                    .await
                {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to use Recall Shards.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                let last_ws = self
                    .runtime
                    .service
                    .lock()
                    .ok()
                    .and_then(|s| s.player_profile(player_uuid).and_then(|p| p.last_obelisk));
                let Some(target_id) = last_ws else {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou have no recent Obelisk to return to yet.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                };
                match self
                    .runtime
                    .start_warp(
                        &ev.player,
                        target_id,
                        false,
                        self.runtime.activators_waive_xp(),
                    )
                    .await
                {
                    Ok(()) => ui::consume_one_matching_hand_item(&ev.player, "recall_shard").await,
                    Err(err) => Runtime::send_player(
                        &ev.player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
                ev.cancelled = true;
                let _ = event.set(ev);
            }
            TravelItemKind::BoundPearl => {
                if !self.runtime.can_use(&ev.player, USE_BOUND_PEARL_PERM).await {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission to use Bound Pearls.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                let Some(target_id) = held_info.bound_id else {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &eThis Bound Pearl is unbound — sneak + right-click an Obelisk to bind it.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                };
                match self
                    .runtime
                    .start_warp(
                        &ev.player,
                        target_id,
                        false,
                        self.runtime.activators_waive_xp(),
                    )
                    .await
                {
                    Ok(()) => ui::consume_one_matching_hand_item(&ev.player, "bound_pearl").await,
                    Err(err) => Runtime::send_player(
                        &ev.player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
                ev.cancelled = true;
                let _ = event.set(ev);
            }
            TravelItemKind::Obelisk(_) | TravelItemKind::LinkPlate(_) => {}
        }
    }
}

/// Routes Chest GUI clicks, guards Crafting Table drops/baselines, and blocks item movement while our GUI is active.
pub struct OnInventoryClick {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<InventoryClickEvent> for OnInventoryClick {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ui::handle_gui_click(&self.runtime, &ev.player, ev.raw_slot, ev.click_type).await {
            ev.cancelled = true;
            let _ = event.set(ev);
            return;
        }
        if ev.cancelled || ev.window_type != Some(Screen::Crafting) {
            return;
        }
        let player_uuid = Runtime::uuid_of(&ev.player);
        let (now_counts, _, _, _) = snapshot_plain_inventory(&ev.player).await;
        let baseline = {
            let Ok(mut map) = self.runtime.crafting_sessions.lock() else {
                return;
            };
            let session = map.entry(player_uuid).or_insert_with(|| CraftingSession {
                baseline_plain: now_counts.clone(),
                last_plain: now_counts.clone(),
                is_bedrock: ev.player.as_bedrock().is_some(),
                java_pending_upgrades: 0,
            });
            ratchet_baseline(&mut session.baseline_plain, &now_counts);
            session.last_plain = now_counts.clone();
            session.baseline_plain.clone()
        };

        // Block pressing Q / Ctrl+Q on a Crafting Table result slot when it matches a
        // StonyObelisks recipe so players never accidentally drop an un-upgraded plain block.
        if ev.raw_slot == 0
            && matches!(ev.click_type, ClickType::Drop | ClickType::ControlDrop)
            && let Some(ref clicked) = ev.clicked_item
        {
            let out_id = qualify_item_id(&clicked.get_registry_key().await);
            if is_candidate_output(&out_id) {
                let missing = compute_missing_items(&baseline, &now_counts);
                let recipes_cfg = self
                    .runtime
                    .service
                    .lock()
                    .map(|s| s.config().recipes.clone())
                    .ok();
                if let Some(cfg) = recipes_cfg
                    && match_crafted_recipe(&out_id, &missing, &cfg).is_some()
                {
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &7Left-click or Shift-click to craft StonyObelisks items.",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                }
            }
        }
    }
}

/// Snapshot of plain (untagged) items in a player's main inventory + cursor.
///
/// Checks the item's registry key FIRST and only calls `items::identify_item` for candidate
/// StonyObelisks output materials, avoiding ~100 redundant async WIT calls per table open.
async fn snapshot_plain_inventory(
    player: &Player,
) -> (HashMap<String, u32>, Vec<u32>, u32, String) {
    let inv = player.get_inventory();
    let generic = inv.as_inventory();
    let all = generic.get_all_items();
    let mut counts: HashMap<String, u32> = HashMap::new();
    let mut slot_counts: Vec<u32> = Vec::with_capacity(all.len());
    for entry in all {
        if let Some(stack) = entry {
            let id = qualify_item_id(&stack.get_registry_key().await);
            let is_plain =
                !is_candidate_output(&id) || items::identify_item(&stack).await.is_none();
            if is_plain {
                let c = u32::from(stack.get_count().await);
                *counts.entry(id).or_insert(0) += c;
                slot_counts.push(c);
            } else {
                slot_counts.push(0);
            }
        } else {
            slot_counts.push(0);
        }
    }
    let (cursor_plain, cursor_id) = match inv.get_cursor_item() {
        Some(stack) => {
            let id = qualify_item_id(&stack.get_registry_key().await);
            let is_plain =
                !is_candidate_output(&id) || items::identify_item(&stack).await.is_none();
            if is_plain {
                let c = u32::from(stack.get_count().await);
                *counts.entry(id.clone()).or_insert(0) += c;
                (c, id)
            } else {
                (0, String::new())
            }
        }
        None => (0, String::new()),
    };
    (counts, slot_counts, cursor_plain, cursor_id)
}

/// Captures a baseline inventory snapshot whenever a player opens a Crafting Table so
/// freshly crafted StonyObelisks outputs can have their stripped components restored.
pub struct OnInventoryOpen {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<InventoryOpenEvent> for OnInventoryOpen {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryOpenEvent>) {
        let Ok(ev) = event.get() else { return };
        self.runtime.clear_sign_prompt(&ev.player).await;
        if ev.window_type != Some(Screen::Crafting) {
            return;
        }
        let player_uuid = Runtime::uuid_of(&ev.player);
        let (baseline_plain, _, _, _) = snapshot_plain_inventory(&ev.player).await;
        let is_bedrock = ev.player.as_bedrock().is_some();
        if let Ok(mut map) = self.runtime.crafting_sessions.lock() {
            map.insert(
                player_uuid,
                CraftingSession {
                    last_plain: baseline_plain.clone(),
                    baseline_plain,
                    is_bedrock,
                    java_pending_upgrades: 0,
                },
            );
        }
    }
}

/// Reconciles plain candidate output items gained inside an active `CraftingSession`
/// (used for Bedrock crafting where PumpkinMC does not fire `CraftItemEvent`, and as a
/// synchronous fast-close safety net for Java clients).
pub async fn reconcile_crafting_session(runtime: &Runtime, player: &Player) {
    let player_uuid = Runtime::uuid_of(player);
    let (baseline, last_plain, has_pending_java) = {
        let Ok(map) = runtime.crafting_sessions.lock() else {
            return;
        };
        let Some(s) = map.get(&player_uuid) else {
            return;
        };
        (
            s.baseline_plain.clone(),
            s.last_plain.clone(),
            s.java_pending_upgrades > 0,
        )
    };
    if has_pending_java {
        return;
    }

    let (now_counts, _, cursor_plain, cursor_id) = snapshot_plain_inventory(player).await;
    let mut gained_plain: HashMap<String, u32> = HashMap::new();
    for (id, &now_c) in &now_counts {
        if !is_candidate_output(id) {
            continue;
        }
        let prev_c = last_plain.get(id).copied().unwrap_or(0);
        if now_c > prev_c {
            gained_plain.insert(id.clone(), now_c - prev_c);
        }
    }

    // Also ratchet non-candidate ingredients upward if gained while the table is open.
    if gained_plain.is_empty() {
        if let Ok(mut map) = runtime.crafting_sessions.lock()
            && let Some(s) = map.get_mut(&player_uuid)
        {
            ratchet_baseline(&mut s.baseline_plain, &now_counts);
            s.last_plain = now_counts;
        }
        return;
    }

    // Subtract newly gained plain output counts before computing `missing` so self-ingredient
    // recipes (Chiseled Top -> self-ingredient Obelisk, Pressure Plate -> Link Plate, Compass -> Lodestar, etc.)
    // match accurately.
    let mut effective_current = now_counts.clone();
    for (id, &gained) in &gained_plain {
        if let Some(entry) = effective_current.get_mut(id) {
            *entry = entry.saturating_sub(gained);
        }
    }

    let Some(recipes_cfg) = runtime
        .service
        .lock()
        .ok()
        .map(|s| s.config().recipes.clone())
    else {
        return;
    };
    let Some((spec, crafts)) =
        reconcile_crafted_output(&baseline, &effective_current, &gained_plain, &recipes_cfg)
    else {
        if let Ok(mut map) = runtime.crafting_sessions.lock()
            && let Some(s) = map.get_mut(&player_uuid)
        {
            ratchet_baseline(&mut s.baseline_plain, &now_counts);
            s.last_plain = now_counts;
        }
        return;
    };

    let out_id = spec.base_item_id;
    let gained = gained_plain.get(out_id).copied().unwrap_or(0);
    if gained == 0 {
        return;
    }

    let inv = player.get_inventory();
    let generic = inv.as_inventory();
    let mut remaining = gained;

    if cursor_id == out_id && cursor_plain > 0 {
        let take = cursor_plain.min(remaining);
        if take >= cursor_plain {
            inv.set_cursor_item(None).await;
        } else if let Some(cur) = inv.get_cursor_item() {
            cur.set_count((cursor_plain - take) as u8).await;
            inv.set_cursor_item(Some(cur)).await;
        }
        remaining -= take;
    }

    if remaining > 0 {
        let all = generic.get_all_items();
        for (idx, entry) in all.into_iter().enumerate() {
            if remaining == 0 {
                break;
            }
            let Some(stack) = entry else { continue };
            let id = qualify_item_id(&stack.get_registry_key().await);
            if id != out_id || items::identify_item(&stack).await.is_some() {
                continue;
            }
            let cur_c = u32::from(stack.get_count().await);
            let take = cur_c.min(remaining);
            if take >= cur_c {
                generic.set_item(idx as u32, None).await;
            } else {
                let new_stack =
                    pumpkin_plugin_api::item_stack::ItemStack::new(out_id, (cur_c - take) as u8);
                generic.set_item(idx as u32, Some(new_stack)).await;
            }
            remaining -= take;
        }
    }

    let upgraded_total = gained.saturating_sub(remaining);
    if upgraded_total > 0 {
        let max_stack = match spec.kind {
            TravelItemKind::Lodestar => 1u32,
            _ => 64u32,
        };
        let mut left = upgraded_total;
        while left > 0 {
            let chunk = left.min(max_stack);
            left -= chunk;
            let _ = inv
                .give_item(items::build_item(spec.kind, chunk as u8).await, true)
                .await;
        }
        inv.sync();
    }

    let (updated_plain, _, _, _) = snapshot_plain_inventory(player).await;
    if let Ok(mut map) = runtime.crafting_sessions.lock()
        && let Some(s) = map.get_mut(&player_uuid)
    {
        deduct_ingredients(&mut s.baseline_plain, &spec, crafts);
        s.last_plain = updated_plain;
    }
}

/// Restores custom name, lore, enchantment glint, and PDC tags on freshly crafted
/// StonyObelisks items (PumpkinMC `0.3.1+26.4.1-26.70` strips `DataComponent`s from
/// `OwnedRecipeResult`).
pub struct OnCraftItem {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<CraftItemEvent> for OnCraftItem {
    async fn handle(&self, _server: Server, event: EventRef<'_, CraftItemEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || !is_candidate_output(&ev.recipe_id) {
            return;
        }
        let player_uuid = Runtime::uuid_of(&ev.player);
        let baseline = {
            let Ok(map) = self.runtime.crafting_sessions.lock() else {
                return;
            };
            map.get(&player_uuid).map(|s| s.baseline_plain.clone())
        };
        let Some(baseline) = baseline else {
            return;
        };

        let (now_counts, _, before_cursor_count, before_cursor_id) =
            snapshot_plain_inventory(&ev.player).await;
        let missing = compute_missing_items(&baseline, &now_counts);
        let recipes_cfg = {
            let Ok(svc) = self.runtime.service.lock() else {
                return;
            };
            svc.config().recipes.clone()
        };
        let Some(spec) = match_crafted_recipe(&ev.recipe_id, &missing, &recipes_cfg) else {
            return;
        };

        let out_id = spec.base_item_id;
        let before_total = now_counts.get(out_id).copied().unwrap_or(0);
        let before_cursor_out = if before_cursor_id == out_id {
            before_cursor_count
        } else {
            0
        };
        let inv = ev.player.get_inventory();
        let generic = inv.as_inventory();
        let mut before_slots = Vec::with_capacity(36);
        for slot in generic.get_all_items() {
            if let Some(stack) = slot
                && items::identify_item(&stack).await.is_none()
                && qualify_item_id(&stack.get_registry_key().await) == out_id
            {
                before_slots.push(u32::from(stack.get_count().await));
            } else {
                before_slots.push(0);
            }
        }

        let rt = self.runtime.clone();
        if let Ok(mut map) = rt.crafting_sessions.lock()
            && let Some(session) = map.get_mut(&player_uuid)
        {
            session.java_pending_upgrades = session.java_pending_upgrades.saturating_add(1);
        }
        let wit_id = monument::to_wit_uuid(player_uuid);
        scheduler::schedule_delayed_task(1, move |server| async move {
            let Some(p) = server.get_player_by_uuid(wit_id) else {
                return;
            };
            let inv = p.get_inventory();
            let generic = inv.as_inventory();
            let mut after_total = 0u32;
            let mut increased_slots: Vec<(u32, u32, u32)> = Vec::new();
            let mut all_plain_slots: Vec<(u32, u32)> = Vec::new();

            for (idx, entry) in generic.get_all_items().into_iter().enumerate() {
                let Some(stack) = entry else { continue };
                if qualify_item_id(&stack.get_registry_key().await) != out_id {
                    continue;
                }
                if items::identify_item(&stack).await.is_some() {
                    continue;
                }
                let c = u32::from(stack.get_count().await);
                after_total += c;
                all_plain_slots.push((idx as u32, c));
                let prev = before_slots.get(idx).copied().unwrap_or(0);
                if c > prev {
                    increased_slots.push((idx as u32, c, c - prev));
                }
            }

            let after_cursor_out = match inv.get_cursor_item() {
                Some(ref stack)
                    if qualify_item_id(&stack.get_registry_key().await) == out_id
                        && items::identify_item(stack).await.is_none() =>
                {
                    u32::from(stack.get_count().await)
                }
                _ => 0,
            };
            after_total += after_cursor_out;

            if after_total <= before_total {
                if let Ok(mut map) = rt.crafting_sessions.lock()
                    && let Some(session) = map.get_mut(&player_uuid)
                {
                    session.java_pending_upgrades = session.java_pending_upgrades.saturating_sub(1);
                }
                return;
            }
            let gained = after_total - before_total;
            let yield_u32 = u32::from(spec.yield_count.max(1));
            let crafts = (gained / yield_u32).max(1);
            let mut remaining = gained;

            // Prefer replacing directly on the cursor (normal left-click craft).
            let cursor_gained = after_cursor_out.saturating_sub(before_cursor_out);
            if cursor_gained > 0 {
                let take = cursor_gained.min(remaining);
                if take == after_cursor_out {
                    let mut left = take;
                    let max_stack = match spec.kind {
                        TravelItemKind::GildedEye
                        | TravelItemKind::RecallShard
                        | TravelItemKind::BoundPearl => 64u32,
                        TravelItemKind::Lodestar => 1u32,
                        _ => 64u32,
                    };
                    let first = left.min(max_stack);
                    left -= first;
                    inv.set_cursor_item(Some(items::build_item(spec.kind, first as u8).await))
                        .await;
                    while left > 0 {
                        let chunk = left.min(max_stack);
                        left -= chunk;
                        let _ = inv
                            .give_item(items::build_item(spec.kind, chunk as u8).await, true)
                            .await;
                    }
                } else {
                    if let Some(cur) = inv.get_cursor_item() {
                        let new_c = after_cursor_out - take;
                        if new_c == 0 {
                            inv.set_cursor_item(None).await;
                        } else {
                            cur.set_count(new_c as u8).await;
                            inv.set_cursor_item(Some(cur)).await;
                        }
                    }
                    let mut left = take;
                    while left > 0 {
                        let chunk = left.min(64);
                        left -= chunk;
                        let _ = inv
                            .give_item(items::build_item(spec.kind, chunk as u8).await, true)
                            .await;
                    }
                }
                remaining -= take;
            }

            // Remove any shift-clicked/merged plain outputs from main inventory.
            for (slot_idx, cur_c, inc) in increased_slots {
                if remaining == 0 {
                    break;
                }
                let take = inc.min(remaining);
                if take >= cur_c {
                    generic.set_item(slot_idx, None).await;
                } else {
                    let new_stack = pumpkin_plugin_api::item_stack::ItemStack::new(
                        out_id,
                        (cur_c - take) as u8,
                    );
                    generic.set_item(slot_idx, Some(new_stack)).await;
                }
                remaining -= take;
            }
            if remaining > 0 {
                for (slot_idx, cur_c) in all_plain_slots {
                    if remaining == 0 {
                        break;
                    }
                    let take = cur_c.min(remaining);
                    if take >= cur_c {
                        generic.set_item(slot_idx, None).await;
                    } else {
                        let new_stack = pumpkin_plugin_api::item_stack::ItemStack::new(
                            out_id,
                            (cur_c - take) as u8,
                        );
                        generic.set_item(slot_idx, Some(new_stack)).await;
                    }
                    remaining -= take;
                }
            }

            let give_main = gained.saturating_sub(cursor_gained.min(gained));
            let mut left = give_main;
            while left > 0 {
                let chunk = left.min(64);
                left -= chunk;
                let _ = inv
                    .give_item(items::build_item(spec.kind, chunk as u8).await, true)
                    .await;
            }
            inv.sync();

            // Deduct consumed ingredients from baseline so subsequent crafts in the same
            // open Crafting Table continue matching accurately.
            let (updated_plain, _, _, _) = snapshot_plain_inventory(&p).await;
            if let Ok(mut map) = rt.crafting_sessions.lock()
                && let Some(session) = map.get_mut(&player_uuid)
            {
                deduct_ingredients(&mut session.baseline_plain, &spec, crafts);
                session.last_plain = updated_plain;
                session.java_pending_upgrades = session.java_pending_upgrades.saturating_sub(1);
            }
        });
    }
}

/// Cleans up Chest GUI session state when the player closes the screen.
pub struct OnInventoryClose {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<InventoryCloseEvent> for OnInventoryClose {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let player_uuid = Runtime::uuid_of(&ev.player);
        // Reconcile any newly crafted plain StonyObelisks outputs synchronously before dropping
        // the crafting session (handles Bedrock clients and Java fast-Esc closes).
        reconcile_crafting_session(&self.runtime, &ev.player).await;
        if let Ok(mut crafting) = self.runtime.crafting_sessions.lock() {
            crafting.remove(&player_uuid);
        }
        // Do not wipe the session if `open_java_chest_gui` is actively replacing the screen in place.
        if self
            .runtime
            .opening_gui
            .lock()
            .ok()
            .is_some_and(|opening| opening.contains(&player_uuid))
        {
            return;
        }
        if let Ok(mut guis) = self.runtime.guis.lock() {
            guis.remove(&player_uuid);
        }
    }
}

/// Handles Bedrock Form submissions.
pub struct OnBedrockFormResponse {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<BedrockFormResponseEvent> for OnBedrockFormResponse {
    async fn handle(&self, _server: Server, event: EventRef<'_, BedrockFormResponseEvent>) {
        let Ok(ev) = event.get() else { return };
        ui::handle_bedrock_form_response(&self.runtime, &ev.player, ev.form_id, ev.response_data)
            .await;
    }
}

/// Parsed operation from a Share Sign Editor submission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShareOp {
    /// Add a player username to `shared_with`.
    Add(String),
    /// Remove a player username from `shared_with`.
    Remove(String),
}

/// Joins non-empty trimmed sign lines with a single space for Obelisk renaming.
pub(crate) fn parse_sign_rename(lines: [&str; 4]) -> Option<String> {
    let joined = lines
        .into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

/// Extracts share add/remove operations from all four sign lines (one per line or comma-separated).
pub(crate) fn parse_sign_share_tokens(lines: [&str; 4]) -> Vec<ShareOp> {
    let mut ops = Vec::new();
    for line in lines {
        for raw in line.split(',') {
            let token = raw.trim();
            if token.is_empty() {
                continue;
            }
            if let Some(target) = token.strip_prefix('-') {
                let name = target.trim();
                if !name.is_empty() {
                    ops.push(ShareOp::Remove(name.to_owned()));
                }
            } else {
                ops.push(ShareOp::Add(token.to_owned()));
            }
        }
    }
    ops
}

/// Intercepts `SUpdateSign` packets for active client-only Sign Editor prompts (Rename / Share).
pub struct OnPacketReceived {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PacketReceivedEvent> for OnPacketReceived {
    async fn handle(&self, _server: Server, event: EventRef<'_, PacketReceivedEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let ServerboundPacket::Java(JavaServerboundPacket::SUpdateSign(sign)) = ev.packet.clone()
        else {
            return;
        };

        let player_uuid = Runtime::uuid_of(&ev.player);
        let now = Runtime::now_epoch();
        let (prompt, expired) = {
            let Ok(mut map) = self.runtime.sign_prompts.lock() else {
                return;
            };
            match map.get(&player_uuid) {
                Some(p) if now > p.expires_at => (None, map.remove(&player_uuid)),
                Some(p)
                    if p.fake_pos.x == sign.location.0
                        && p.fake_pos.y == sign.location.1
                        && p.fake_pos.z == sign.location.2 =>
                {
                    (map.remove(&player_uuid), None)
                }
                _ => (None, None),
            }
        };

        if let Some(stale) = expired {
            self.runtime
                .restore_sign_prompt_block(&stale.world_key, stale.fake_pos)
                .await;
            ev.player.reset_block_change(stale.fake_pos);
            return;
        }
        let Some(prompt) = prompt else { return };

        self.runtime
            .restore_sign_prompt_block(&prompt.world_key, prompt.fake_pos)
            .await;
        ev.player.reset_block_change(prompt.fake_pos);

        let lines = [
            sign.line_1.as_str(),
            sign.line_2.as_str(),
            sign.line_3.as_str(),
            sign.line_4.as_str(),
        ];
        let is_manager = self.runtime.is_manager(&ev.player).await;

        match prompt.action {
            SignPromptAction::Rename => match parse_sign_rename(lines) {
                None => {
                    Runtime::send_actionbar(&ev.player, "");
                    Runtime::send_player(&ev.player, "&6[SO]&r &7Rename cancelled.");
                }
                Some(new_name) => {
                    let res = self.runtime.service.lock().ok().map(|mut svc| {
                        svc.rename_obelisk(
                            prompt.obelisk_id,
                            Some(player_uuid),
                            is_manager,
                            &new_name,
                        )
                    });
                    match res {
                        Some(Ok(ws)) => {
                            ui::refresh_obelisk_nameplate(&self.runtime, &ws).await;
                            ui::refresh_plates_targeting_obelisk(&self.runtime, ws.id).await;
                            Runtime::send_actionbar(
                                &ev.player,
                                &format!("&aRenamed to &f{}", ws.name),
                            );
                            Runtime::send_player(
                                &ev.player,
                                &format!("&6[SO]&r &aRenamed Obelisk to &f{}&a.", ws.name),
                            );
                        }
                        Some(Err(err)) => {
                            Runtime::send_actionbar(&ev.player, "");
                            Runtime::send_player(
                                &ev.player,
                                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                            );
                        }
                        None => Runtime::send_actionbar(&ev.player, ""),
                    }
                }
            },
            SignPromptAction::Share => {
                if !self.runtime.can_edit_share(&ev.player).await {
                    Runtime::send_actionbar(&ev.player, "");
                    Runtime::send_player(
                        &ev.player,
                        "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.share).",
                    );
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    return;
                }
                let ops = parse_sign_share_tokens(lines);
                if ops.is_empty() {
                    Runtime::send_actionbar(&ev.player, "");
                    Runtime::send_player(&ev.player, "&6[SO]&r &7No share list changes were made.");
                } else {
                    let mut added = Vec::new();
                    let mut removed = Vec::new();
                    let mut last_err = None;
                    let share_benefits = self.runtime.effective_benefits_for(&ev.player).await;
                    let bypass_share_limit = self.runtime.bypasses_share_limit(&ev.player).await;
                    if let Ok(mut svc) = self.runtime.service.lock() {
                        for op in ops {
                            match op {
                                ShareOp::Remove(name) => {
                                    match svc.share_remove(
                                        prompt.obelisk_id,
                                        Some(player_uuid),
                                        is_manager,
                                        &name,
                                    ) {
                                        Ok(true) => removed.push(name),
                                        Ok(false) => {}
                                        Err(err) => last_err = Some(err),
                                    }
                                }
                                ShareOp::Add(name) => {
                                    match svc.share_add(
                                        prompt.obelisk_id,
                                        Some(player_uuid),
                                        is_manager,
                                        &name,
                                        share_benefits.max_shared_per_obelisk,
                                        bypass_share_limit,
                                    ) {
                                        Ok(true) => added.push(name),
                                        Ok(false) => {}
                                        Err(err) => last_err = Some(err),
                                    }
                                }
                            }
                        }
                    }
                    Runtime::send_actionbar(&ev.player, "");
                    if !added.is_empty() {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &aShared with: &f{}&a.", added.join(", ")),
                        );
                    }
                    if !removed.is_empty() {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &eUnshared: &f{}&e.", removed.join(", ")),
                        );
                    }
                    if let Some(err) = last_err {
                        Runtime::send_player(
                            &ev.player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        );
                    } else if added.is_empty() && removed.is_empty() {
                        Runtime::send_player(
                            &ev.player,
                            "&6[SO]&r &7No share list changes were made.",
                        );
                    }
                }
            }
        }

        ev.cancelled = true;
        let _ = event.set(ev);
    }
}

/// Clears any stale/expired Sign Editor prompt when a player sends a chat message.
pub struct OnPlayerChat {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PlayerChatEvent> for OnPlayerChat {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerChatEvent>) {
        let Ok(ev) = event.get() else { return };
        self.runtime.clear_sign_prompt(&ev.player).await;
    }
}

/// Tracks combat tags and cancels active warmups if a player takes damage.
pub struct OnEntityDamage {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<EntityDamageEvent> for OnEntityDamage {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        for player in server.get_all_players() {
            if player.as_entity().get_id() as i32 == ev.entity_id {
                let uuid = Runtime::uuid_of(&player);
                self.runtime.mark_combat(uuid);
                let cancelled_warmup = self
                    .runtime
                    .warmups
                    .lock()
                    .ok()
                    .and_then(|mut w| w.remove(&uuid))
                    .is_some();
                if cancelled_warmup {
                    Runtime::send_player(&player, "&6[SO]&r &cWarp cancelled — you took damage!");
                }
                break;
            }
        }
    }
}

/// Sends a one-time recipe discovery message when a player picks up a core StonyObelisks ingredient
/// (or an Obelisk/Link Plate base block while already carrying a tagged item).
pub struct OnEntityPickupItem {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

fn is_monument_or_plate_material(item_id: &str) -> bool {
    let q = qualify_item_id(item_id);
    ObeliskVariant::ALL
        .iter()
        .any(|v| v.item_material() == q || v.base_block() == q)
        || LinkPlateVariant::ALL
            .iter()
            .any(|v| v.item_material() == q || v.block_id() == q)
}

async fn player_holds_tagged_item(player: &Player) -> bool {
    let inv = player.get_inventory();
    for slot in [inv.get_main_hand(), inv.get_off_hand()]
        .into_iter()
        .flatten()
    {
        let id = qualify_item_id(&slot.get_registry_key().await);
        if is_candidate_output(&id) && items::identify_item(&slot).await.is_some() {
            return true;
        }
    }
    false
}

impl EventHandler<EntityPickupItemEvent> for OnEntityPickupItem {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityPickupItemEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let Some(player) = server
            .get_all_players()
            .into_iter()
            .find(|p| p.as_entity().get_id() as i32 == ev.entity_id)
        else {
            return;
        };
        let uuid = Runtime::uuid_of(&player);
        let already_discovered = self
            .runtime
            .service
            .lock()
            .ok()
            .and_then(|s| s.player_profile(uuid).map(|p| p.recipes_discovered))
            .unwrap_or(false);
        if already_discovered {
            return;
        }
        let should_trigger = is_discovery_trigger_item(&ev.item_name)
            || (is_monument_or_plate_material(&ev.item_name)
                && player_holds_tagged_item(&player).await);
        if !should_trigger {
            return;
        }
        let name = player.get_name();
        let newly_discovered = self
            .runtime
            .service
            .lock()
            .ok()
            .and_then(|mut s| s.mark_recipes_discovered(uuid, &name).ok())
            .unwrap_or(false);
        if newly_discovered {
            let pos = player.get_position();
            player.play_sound_at(
                pos,
                Sound::BlockAmethystBlockChime,
                SoundCategory::Players,
                0.7,
                1.25,
            );
            Runtime::send_player(
                &player,
                "&6[SO]&r &aNew StonyObelisks recipes discovered! &7Craft them in a Crafting Table or run &b/so recipes&7 to view every recipe.",
            );
        }
    }
}

/// Cancels stand-still warmups on movement and triggers linked Link Plates when stepped on.
pub struct OnPlayerMove {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PlayerMoveEvent> for OnPlayerMove {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerMoveEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let player_uuid = Runtime::uuid_of(&ev.player);
        let to = ev.to_position;

        let moved_warmup = {
            let Ok(mut warmups) = self.runtime.warmups.lock() else {
                return;
            };
            if let Some(w) = warmups.get(&player_uuid) {
                let dx = to.0 - w.origin_pos.0;
                let dy = to.1 - w.origin_pos.1;
                let dz = to.2 - w.origin_pos.2;
                if dx * dx + dy * dy + dz * dz > 1.5 {
                    warmups.remove(&player_uuid).is_some()
                } else {
                    false
                }
            } else {
                false
            }
        };
        if moved_warmup {
            Runtime::send_player(&ev.player, "&6[SO]&r &cWarp cancelled — you moved!");
        }

        let world_key = monument::world_key(&ev.player.get_world());
        let feet_coord = BlockCoord::new(
            world_key,
            to.0.floor() as i32,
            to.1.floor() as i32,
            to.2.floor() as i32,
        );

        let (plate_target, plate_cd_secs) = {
            let Ok(svc) = self.runtime.service.lock() else {
                return;
            };
            let target = svc
                .link_plate_at(&feet_coord)
                .and_then(|p| p.target_obelisk);
            (target, svc.config().travel.link_plate_cooldown_seconds)
        };

        let Some(target_id) = plate_target else {
            return;
        };

        let now = Runtime::now_epoch();
        {
            let Ok(mut cds) = self.runtime.plate_cooldowns.lock() else {
                return;
            };
            if let Some(&last) = cds.get(&player_uuid)
                && (now.saturating_sub(last) as u64) < plate_cd_secs
            {
                return;
            }
            cds.insert(player_uuid, now);
        }

        if !self.runtime.can_use(&ev.player, USE_LINK_PLATES_PERM).await {
            Runtime::send_actionbar(
                &ev.player,
                "&cYou do not have permission to use Link Plates.",
            );
            return;
        }

        if let Err(err) = self
            .runtime
            .execute_warp_now(
                &ev.player,
                target_id,
                false,
                !self.runtime.link_plates_cost_xp(),
            )
            .await
        {
            Runtime::send_actionbar(&ev.player, &format!("&c{}", Runtime::format_error(&err)));
        }
    }
}

/// Keeps player username records fresh on join.
pub struct OnPlayerJoin {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PlayerJoinEvent> for OnPlayerJoin {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = Runtime::uuid_of(&ev.player);
        let name = ev.player.get_name();
        if let Ok(mut svc) = self.runtime.service.lock() {
            let _ = svc.touch_player(uuid, &name);
        }
        // Prime every permission node once so observation-based catalogs discover them all.
        self.runtime.prime_permissions(&ev.player).await;
    }
}

/// Cleans up transient session data when a player leaves.
pub struct OnPlayerLeave {
    /// Shared runtime.
    pub runtime: Arc<Runtime>,
}

impl EventHandler<PlayerLeaveEvent> for OnPlayerLeave {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        if let Some(prompt) = self
            .runtime
            .clear_player_sessions(Runtime::uuid_of(&ev.player))
        {
            self.runtime
                .restore_sign_prompt_block(&prompt.world_key, prompt.fake_pos)
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ShareOp, parse_sign_rename, parse_sign_share_tokens};

    #[test]
    fn sign_rename_joins_non_empty_lines_and_cancels_when_blank() {
        assert_eq!(parse_sign_rename(["", "  ", "", "\t"]), None);
        assert_eq!(
            parse_sign_rename(["  Starfall ", "Spire  ", "", ""]),
            Some("Starfall Spire".to_owned())
        );
        assert_eq!(
            parse_sign_rename(["", "North", "", "Outpost"]),
            Some("North Outpost".to_owned())
        );
    }

    #[test]
    fn sign_share_parses_multiline_and_comma_separated_tokens() {
        assert!(parse_sign_share_tokens(["", "  ", ",", "-"]).is_empty());
        assert_eq!(
            parse_sign_share_tokens(["Alice", "Bob, -Charlie", "  - Dave  ", ""]),
            vec![
                ShareOp::Add("Alice".to_owned()),
                ShareOp::Add("Bob".to_owned()),
                ShareOp::Remove("Charlie".to_owned()),
                ShareOp::Remove("Dave".to_owned()),
            ]
        );
    }
}
