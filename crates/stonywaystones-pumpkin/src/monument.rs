//! Physical 2-block Waystone monuments, Warp Plates, TextDisplay nameplates, safe landing, and FX.

use pumpkin_plugin_api::common::{BlockPos, Position};
use pumpkin_plugin_api::host::sounds::{Sound, SoundCategory};
use pumpkin_plugin_api::particles::Particle;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::uuid::Uuid as WitUuid;
use pumpkin_plugin_api::world::{BlockFlags, World};
use pumpkin_plugin_api::{
    BillboardMode, EntityDisplayExt, EntityType, Server, TextAlignment, TextComponent,
};
use stonywaystones_core::{BlockCoord, Visibility, WarpPlate, Waystone};
use tracing::warn;
use uuid::Uuid;

/// Standard block update flags (notify neighbors + client listeners).
fn notify_all() -> BlockFlags {
    BlockFlags::NOTIFY_NEIGHBORS | BlockFlags::NOTIFY_LISTENERS
}

/// Converts a core `BlockCoord` to Pumpkin's `BlockPos`.
#[must_use]
pub const fn to_block_pos(coord: &BlockCoord) -> BlockPos {
    BlockPos {
        x: coord.x,
        y: coord.y,
        z: coord.z,
    }
}

/// Converts a Pumpkin WIT UUID into a standard `uuid::Uuid`.
#[must_use]
pub const fn from_wit_uuid(id: WitUuid) -> Uuid {
    Uuid::from_u64_pair(id.high, id.low)
}

/// Converts a standard `uuid::Uuid` into a Pumpkin WIT UUID.
#[must_use]
pub const fn to_wit_uuid(id: Uuid) -> WitUuid {
    let (high, low) = id.as_u64_pair();
    WitUuid { high, low }
}

/// Resolves a Pumpkin `World` by either its name (`world`) or dimension string (`minecraft:overworld`).
#[must_use]
pub fn find_world(server: &Server, world_key: &str) -> Option<World> {
    if let Some(w) = server.get_world_by_name(world_key) {
        return Some(w);
    }
    server.get_all_worlds().into_iter().find(|w| {
        w.get_name().eq_ignore_ascii_case(world_key)
            || w.get_dimension().eq_ignore_ascii_case(world_key)
    })
}

/// Canonical world identifier stored in `BlockCoord.world`.
#[must_use]
pub fn world_key(world: &World) -> String {
    let dim = world.get_dimension();
    if !dim.is_empty() {
        dim
    } else {
        world.get_name()
    }
}

/// Checks whether the space directly above `base` is clear enough to place the monument crown block.
#[must_use]
pub fn top_space_is_clear(world: &World, base: &BlockCoord) -> bool {
    let state = world.get_block_state(to_block_pos(&base.above()));
    state.is_air || state.replaceable
}

/// Reads the pedestal block directly underneath `base` to choose an automatic GUI icon.
#[must_use]
pub fn detect_pedestal_icon(world: &World, base: &BlockCoord) -> Option<String> {
    let state = world.get_block_state(to_block_pos(&base.below()));
    if state.is_air || state.is_liquid {
        return None;
    }
    let name = state.block_name;
    if name.is_empty() || name == "minecraft:air" {
        return None;
    }
    Some(if name.contains(':') {
        name
    } else {
        format!("minecraft:{name}")
    })
}

/// Builds (or repairs) both blocks of a 2-block-tall Waystone monument in `world`.
pub async fn build_monument_blocks(world: &World, ws: &Waystone) {
    let base_pos = to_block_pos(&ws.pos.coord);
    let top_pos = to_block_pos(&ws.pos.coord.above());
    let _ = world
        .set_block_by_name(base_pos, ws.variant.base_block().to_owned(), notify_all())
        .await;
    let _ = world
        .set_block_by_name(top_pos, ws.variant.top_block().to_owned(), notify_all())
        .await;
}

/// Clears both blocks of a Waystone monument cleanly without vanilla double-drops.
pub async fn clear_monument_blocks(world: &World, ws: &Waystone) {
    let flags = notify_all() | BlockFlags::SKIP_DROPS;
    let top_pos = to_block_pos(&ws.pos.coord.above());
    let base_pos = to_block_pos(&ws.pos.coord);
    let _ = world
        .set_block_by_name(top_pos, "minecraft:air".to_owned(), flags)
        .await;
    let _ = world
        .set_block_by_name(base_pos, "minecraft:air".to_owned(), flags)
        .await;
}

/// Places (or repairs) a Warp Plate block matching its variant in `world`.
pub async fn build_warp_plate_block(world: &World, plate: &WarpPlate) {
    let _ = world
        .set_block_by_name(
            to_block_pos(&plate.pos.coord),
            plate.variant.block_id().to_owned(),
            notify_all(),
        )
        .await;
}

/// Clears a Warp Plate block cleanly.
pub async fn clear_warp_plate_block(world: &World, plate: &WarpPlate) {
    let flags = notify_all() | BlockFlags::SKIP_DROPS;
    let _ = world
        .set_block_by_name(
            to_block_pos(&plate.pos.coord),
            "minecraft:air".to_owned(),
            flags,
        )
        .await;
}

/// Renders the floating nameplate `TextComponent` for a Warp Plate.
#[must_use]
pub fn warp_plate_nameplate_text(plate: &WarpPlate, target_name: Option<&str>) -> TextComponent {
    let subtitle = match target_name {
        Some(target) => format!("&b→ &f{target}"),
        None => "&7Unlinked".to_owned(),
    };
    TextComponent::from_legacy_string_with_code(&format!("&d&l{}\n{subtitle}", plate.name), '&')
}

/// Removes any existing floating nameplate entity associated with `plate`.
pub fn remove_warp_plate_nameplate(world: &World, plate: &WarpPlate) {
    let cx = f64::from(plate.pos.coord.x) + 0.5;
    let cy = f64::from(plate.pos.coord.y) + 1.15;
    let cz = f64::from(plate.pos.coord.z) + 0.5;
    let min: Position = (cx - 0.8, cy - 0.8, cz - 0.8);
    let max: Position = (cx + 0.8, cy + 0.8, cz + 0.8);
    for entity in world.get_entities_in_box(min, max) {
        let matches_uuid = plate
            .nameplate_entity_uuid
            .is_some_and(|id| from_wit_uuid(entity.get_uuid()) == id);
        if matches_uuid || entity.get_type() == EntityType::TextDisplay {
            entity.remove();
        }
    }
}

/// Spawns or refreshes a floating `TextDisplay` nameplate above `plate` when enabled.
pub async fn sync_warp_plate_nameplate(
    world: &World,
    plate: &WarpPlate,
    target_name: Option<&str>,
    enabled: bool,
) -> Option<Uuid> {
    remove_warp_plate_nameplate(world, plate);
    if !enabled {
        return None;
    }
    let pos: Position = (
        f64::from(plate.pos.coord.x) + 0.5,
        f64::from(plate.pos.coord.y) + 1.15,
        f64::from(plate.pos.coord.z) + 0.5,
    );
    let entity = world.spawn_entity(EntityType::TextDisplay, pos).await;
    if let Some(text_display) = entity.as_text_display() {
        text_display.set_text(warp_plate_nameplate_text(plate, target_name));
        text_display.set_shadow(true);
        text_display.set_see_through(false);
        text_display.set_alignment(TextAlignment::Center);
        text_display.set_line_width(220);
        text_display.set_background(0x6600_0000_u32 as i32);
        let base_display = text_display.get_display();
        base_display.set_billboard(BillboardMode::Center);
        base_display.set_view_range(0.5);
        base_display.set_brightness((15 << 4) | (15 << 20));
    } else {
        warn!(warp_plate = %plate.name, "spawned TextDisplay did not cast to TextDisplayEntity");
    }
    Some(from_wit_uuid(entity.get_uuid()))
}

/// Renders the floating nameplate `TextComponent` for a Waystone.
#[must_use]
pub fn nameplate_text(ws: &Waystone) -> TextComponent {
    let vis = match ws.visibility {
        Visibility::Public => "&aPublic",
        Visibility::Discoverable => "&bDiscoverable",
        Visibility::Private => "&cPrivate",
    };
    let subtitle = if ws.protected {
        format!("{vis} &8• &eProtected")
    } else {
        vis.to_owned()
    };
    TextComponent::from_legacy_string_with_code(&format!("&f&l{}\n{subtitle}", ws.name), '&')
}

/// Removes any existing floating nameplate entity associated with `ws` (by recorded UUID or proximity).
pub fn remove_nameplate(world: &World, ws: &Waystone) {
    let cx = f64::from(ws.pos.coord.x) + 0.5;
    let cy = f64::from(ws.pos.coord.y) + 2.30;
    let cz = f64::from(ws.pos.coord.z) + 0.5;
    let min: Position = (cx - 1.0, cy - 1.0, cz - 1.0);
    let max: Position = (cx + 1.0, cy + 1.0, cz + 1.0);
    for entity in world.get_entities_in_box(min, max) {
        let matches_uuid = ws
            .nameplate_entity_uuid
            .is_some_and(|id| from_wit_uuid(entity.get_uuid()) == id);
        if matches_uuid || entity.get_type() == EntityType::TextDisplay {
            entity.remove();
        }
    }
}

/// Spawns or refreshes a floating `TextDisplay` nameplate above `ws` when enabled in config.
pub async fn sync_nameplate(world: &World, ws: &Waystone, enabled: bool) -> Option<Uuid> {
    remove_nameplate(world, ws);
    if !enabled {
        return None;
    }
    let pos: Position = (
        f64::from(ws.pos.coord.x) + 0.5,
        f64::from(ws.pos.coord.y) + 2.30,
        f64::from(ws.pos.coord.z) + 0.5,
    );
    let entity = world.spawn_entity(EntityType::TextDisplay, pos).await;
    if let Some(text_display) = entity.as_text_display() {
        text_display.set_text(nameplate_text(ws));
        text_display.set_shadow(true);
        text_display.set_see_through(false);
        text_display.set_alignment(TextAlignment::Center);
        text_display.set_line_width(220);
        text_display.set_background(0x6600_0000_u32 as i32);
        let base_display = text_display.get_display();
        base_display.set_billboard(BillboardMode::Center);
        base_display.set_view_range(0.5);
        // Fullbright packed light `(block << 4) | (sky << 20)` so nameplates stay crisp in The Nether and caves.
        base_display.set_brightness((15 << 4) | (15 << 20));
    } else {
        warn!(waystone = %ws.name, "spawned TextDisplay did not cast to TextDisplayEntity");
    }
    Some(from_wit_uuid(entity.get_uuid()))
}

/// Ensures the destination chunk and all adjacent neighbor chunks needed by
/// `safe_landing_position` are loaded from disk before inspecting block states.
pub async fn ensure_landing_chunks_loaded(world: &World, ws: &Waystone) {
    let base = &ws.pos.coord;
    let mut chunks: Vec<(i32, i32)> = Vec::with_capacity(4);
    for dx in -1..=1 {
        for dz in -1..=1 {
            let cx = (base.x + dx).div_euclid(16);
            let cz = (base.z + dz).div_euclid(16);
            if !chunks.contains(&(cx, cz)) {
                chunks.push((cx, cz));
            }
        }
    }
    for (cx, cz) in chunks {
        if !world.is_chunk_loaded(cx, cz) {
            let _ = world.load_chunk(cx, cz, true).await;
        }
    }
}

/// Finds a safe standing landing position adjacent to (or directly atop) a destination Waystone.
///
/// The preferred side is the one the placer stood on: opposite their look direction recorded in
/// `ws.pos.yaw`, so looking north lands on the south side and looking south lands on the north
/// side. Adjacent offsets fan out from there when the preferred spot is blocked.
#[must_use]
pub fn safe_landing_position(world: &World, ws: &Waystone) -> Position {
    let base = &ws.pos.coord;
    let offsets = stonywaystones_core::landing_offsets_for_yaw(ws.pos.yaw);
    for (dx, dz) in offsets {
        let feet = BlockPos {
            x: base.x + dx,
            y: base.y,
            z: base.z + dz,
        };
        let head = BlockPos {
            x: base.x + dx,
            y: base.y + 1,
            z: base.z + dz,
        };
        let floor = BlockPos {
            x: base.x + dx,
            y: base.y - 1,
            z: base.z + dz,
        };
        let floor_state = world.get_block_state(floor);
        let feet_state = world.get_block_state(feet);
        let head_state = world.get_block_state(head);
        if floor_state.is_solid
            && !floor_state.is_liquid
            && (feet_state.is_air || feet_state.replaceable)
            && !feet_state.is_liquid
            && (head_state.is_air || head_state.replaceable)
            && !head_state.is_liquid
        {
            return (
                f64::from(feet.x) + 0.5,
                f64::from(feet.y),
                f64::from(feet.z) + 0.5,
            );
        }
    }
    (
        f64::from(base.x) + 0.5,
        f64::from(base.y) + 2.05,
        f64::from(base.z) + 0.5,
    )
}

/// Plays placement/activation chime and amethyst sparkles according to config toggles.
pub fn play_activate_fx(player: &Player, coord: &BlockCoord, particles: bool, sounds: bool) {
    let pos: Position = (
        f64::from(coord.x) + 0.5,
        f64::from(coord.y) + 1.2,
        f64::from(coord.z) + 0.5,
    );
    if sounds {
        player.play_sound_at(
            pos,
            Sound::BlockAmethystBlockChime,
            SoundCategory::Blocks,
            1.0,
            1.15,
        );
    }
    if particles {
        player.spawn_particles(Particle::Enchant, pos, 24, (0.45, 0.7, 0.45), 0.15);
    }
}

/// Plays departure or arrival warp sound and portal particles according to config toggles.
pub fn play_warp_fx(player: &Player, pos: Position, particles: bool, sounds: bool) {
    if sounds {
        player.play_sound_at(
            pos,
            Sound::EntityEndermanTeleport,
            SoundCategory::Players,
            0.9,
            1.05,
        );
    }
    if particles {
        player.spawn_particles(
            Particle::ReversePortal,
            (pos.0, pos.1 + 1.0, pos.2),
            36,
            (0.45, 0.85, 0.45),
            0.12,
        );
    }
}
