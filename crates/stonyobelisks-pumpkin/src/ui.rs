//! Dual native UI: item-safe Chest GUI (+ private chat prompts) for Java, command-driven Forms for Bedrock.

use std::sync::Arc;

use pumpkin_plugin_api::TextComponent;
use pumpkin_plugin_api::common::{BlockPos, ClickType};
use pumpkin_plugin_api::forms::{CustomFormBuilder, FormResponse, SimpleFormBuilder, path_image};
use pumpkin_plugin_api::gui::Gui;
use pumpkin_plugin_api::item_stack::ItemStack;
use pumpkin_plugin_api::player::Player;
use pumpkin_plugin_api::scheduler;
use pumpkin_plugin_api::screens_wit::Screen;
use pumpkin_plugin_api::world::BlockFlags;
use stonyobelisks_core::{
    BlockCoord, LinkPlate, LinkPlateVariant, Obelisk, ObeliskService, ObeliskVariant,
    TravelItemKind, Visibility,
};
use uuid::Uuid;

use crate::items;
use crate::monument;
use crate::runtime::{
    BedrockFormKind, BedrockListView, BedrockSession, GuiSession, RecipePage, Runtime, SignPrompt,
    SignPromptAction,
};

/// Number of Obelisk destination slots per Chest GUI page (3 rows of 9).
pub const SLOTS_PER_PAGE: usize = 27;

// Symmetrical toolbar slot indices on row 4 (slots 27..36)
/// Previous page button slot.
pub const SLOT_PREV: u32 = 27;
/// Current obelisk custom icon button slot (owners/managers).
pub const SLOT_ICON: u32 = 28;
/// Current obelisk visibility toggle slot (owners/managers).
pub const SLOT_VISIBILITY: u32 = 29;
/// Current obelisk protection toggle slot (owners/managers).
pub const SLOT_PROTECTION: u32 = 30;
/// Centered page info indicator slot.
pub const SLOT_INFO: u32 = 31;
/// Current obelisk rename prompt button slot (owners/managers).
pub const SLOT_RENAME: u32 = 32;
/// Current obelisk share-with-players prompt button slot (owners/managers).
pub const SLOT_SHARE: u32 = 33;
/// Current obelisk or link plate floating hologram toggle slot (owners/managers).
pub const SLOT_HOLOGRAM: u32 = 34;
/// Next page button slot.
pub const SLOT_NEXT: u32 = 35;

/// Total number of recipe pages in `/so recipes`.
pub const RECIPE_TOTAL_PAGES: usize = 6;

/// Opens the interactive StonyObelisks recipe viewer (`Java` 4-row Chest GUI / `Bedrock` SimpleForm).
pub async fn open_recipes_menu(
    runtime: &Arc<Runtime>,
    player: &Player,
    page: usize,
    variant_idx: usize,
) {
    if player.as_bedrock().is_some() {
        open_bedrock_recipes_page(runtime, player, RecipePage::Categories).await;
    } else {
        open_java_recipes_gui(runtime, player, page, variant_idx).await;
    }
}

/// Opens the read-only 4-row Chest GUI displaying real 3x3 recipes for all StonyObelisks items.
pub async fn open_java_recipes_gui(
    runtime: &Arc<Runtime>,
    player: &Player,
    page: usize,
    variant_idx: usize,
) {
    let player_uuid = Runtime::uuid_of(player);
    runtime.clear_sign_prompt(player).await;
    let page = page.clamp(1, RECIPE_TOTAL_PAGES);

    let (title, recipe_label, is_shaped, grid, output_kind, yield_count, cycle_info) = match page {
        1 => {
            let v_idx = variant_idx % ObeliskVariant::ALL.len();
            let v = ObeliskVariant::ALL[v_idx];
            let base = v.base_block();
            let grid: [Option<&str>; 9] = [
                None,
                Some(v.item_material()),
                None,
                Some(base),
                Some("minecraft:ender_pearl"),
                Some(base),
                Some("minecraft:obsidian"),
                Some("minecraft:lodestone"),
                Some("minecraft:obsidian"),
            ];
            (
                format!("&8&lRecipes: Obelisks &8({page}/{RECIPE_TOTAL_PAGES})"),
                format!("&b{}", v.display_name()),
                true,
                grid,
                TravelItemKind::Obelisk(v),
                1u8,
                Some((v_idx, ObeliskVariant::ALL.len(), v.key())),
            )
        }
        2 => {
            let v_idx = variant_idx % LinkPlateVariant::ALL.len();
            let v = LinkPlateVariant::ALL[v_idx];
            let plate = v.item_material();
            let grid: [Option<&str>; 9] = [
                None,
                Some("minecraft:ender_pearl"),
                None,
                Some("minecraft:redstone"),
                Some(plate),
                Some("minecraft:redstone"),
                None,
                None,
                None,
            ];
            (
                format!("&8&lRecipes: Link Plates &8({page}/{RECIPE_TOTAL_PAGES})"),
                format!("&d{}", v.display_name()),
                true,
                grid,
                TravelItemKind::LinkPlate(v),
                1u8,
                Some((v_idx, LinkPlateVariant::ALL.len(), v.key())),
            )
        }
        3 => (
            format!("&8&lRecipes: Lodestar &8({page}/{RECIPE_TOTAL_PAGES})"),
            "&dLodestar".to_owned(),
            true,
            [
                Some("minecraft:gold_ingot"),
                Some("minecraft:ender_eye"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:amethyst_shard"),
                Some("minecraft:compass"),
                Some("minecraft:amethyst_shard"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:obsidian"),
                Some("minecraft:gold_ingot"),
            ],
            TravelItemKind::Lodestar,
            1u8,
            None,
        ),
        4 => (
            format!("&8&lRecipes: Gilded Eye &8({page}/{RECIPE_TOTAL_PAGES})"),
            "&eGilded Eye".to_owned(),
            true,
            [
                Some("minecraft:lapis_lazuli"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:lapis_lazuli"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:ender_eye"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:lapis_lazuli"),
                Some("minecraft:gold_ingot"),
                Some("minecraft:lapis_lazuli"),
            ],
            TravelItemKind::GildedEye,
            1u8,
            None,
        ),
        5 => (
            format!("&8&lRecipes: Recall Shard &8({page}/{RECIPE_TOTAL_PAGES})"),
            "&aRecall Shard (x2)".to_owned(),
            true,
            [
                None,
                Some("minecraft:amethyst_shard"),
                None,
                Some("minecraft:amethyst_shard"),
                Some("minecraft:ender_pearl"),
                Some("minecraft:amethyst_shard"),
                None,
                Some("minecraft:amethyst_shard"),
                None,
            ],
            TravelItemKind::RecallShard,
            2u8,
            None,
        ),
        _ => (
            format!("&8&lRecipes: Bound Pearl &8({page}/{RECIPE_TOTAL_PAGES})"),
            "&bBound Pearl (x2)".to_owned(),
            true,
            [
                None,
                Some("minecraft:copper_ingot"),
                None,
                Some("minecraft:copper_ingot"),
                Some("minecraft:ender_pearl"),
                Some("minecraft:copper_ingot"),
                None,
                Some("minecraft:copper_ingot"),
                None,
            ],
            TravelItemKind::BoundPearl,
            2u8,
            None,
        ),
    };

    let gui = Gui::new(
        Screen::Generic9x4,
        TextComponent::from_legacy_string_with_code(&title, '&'),
    );
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    for slot in 0..36 {
        let filler = build_button("minecraft:gray_stained_glass_pane", "&8 ", &[]).await;
        gui.set_item(slot, filler).await;
    }

    const GRID_SLOTS: [u32; 9] = [1, 2, 3, 10, 11, 12, 19, 20, 21];
    for (slot, maybe_item) in GRID_SLOTS.into_iter().zip(grid) {
        if let Some(mat) = maybe_item {
            gui.set_item(slot, ItemStack::new(mat, 1)).await;
        } else {
            let empty =
                build_button("minecraft:light_gray_stained_glass_pane", "&8Empty", &[]).await;
            gui.set_item(slot, empty).await;
        }
    }

    let kind_label = if is_shaped {
        "&7Pattern: &aShaped (3×3)"
    } else {
        "&7Pattern: &eShapeless (any slots)"
    };
    let indicator = build_button(
        "minecraft:crafting_table",
        &recipe_label,
        &[
            kind_label,
            "&7Craft this in a real Crafting Table.",
            "&7Tip: Left-click or Shift-click the result!",
        ],
    )
    .await;
    gui.set_item(14, indicator).await;

    let output_item = items::build_item(output_kind, yield_count).await;
    gui.set_item(15, output_item).await;

    if page > 1 {
        let prev = build_button(
            "minecraft:arrow",
            "&b◀ Previous Recipe",
            &[&format!("&7Go to recipe {}/{RECIPE_TOTAL_PAGES}", page - 1)],
        )
        .await;
        gui.set_item(SLOT_PREV, prev).await;
    }
    if page < RECIPE_TOTAL_PAGES {
        let next = build_button(
            "minecraft:arrow",
            "&bNext Recipe ▶",
            &[&format!("&7Go to recipe {}/{RECIPE_TOTAL_PAGES}", page + 1)],
        )
        .await;
        gui.set_item(SLOT_NEXT, next).await;
    }

    let stored_var_idx = cycle_info.map(|(i, _, _)| i).unwrap_or(0);
    let info_item = if let Some((idx, total, key)) = cycle_info {
        build_button(
            "minecraft:compass",
            &format!("&eCycle Variant &7({}/{total})", idx + 1),
            &[
                &format!("&7Current: &f{key}"),
                "&eClick to preview the next variant!",
            ],
        )
        .await
    } else {
        build_button(
            "minecraft:book",
            &format!("&6Recipe {page}/{RECIPE_TOTAL_PAGES}"),
            &[&recipe_label, "&7Use arrows to browse all 6 recipe groups."],
        )
        .await
    };
    gui.set_item(SLOT_INFO, info_item).await;

    let new_session = GuiSession {
        source_obelisk: None,
        linking_plate: None,
        used_lodestar: false,
        used_gilded_eye: false,
        page,
        total_pages: RECIPE_TOTAL_PAGES,
        slot_targets: Vec::new(),
        can_manage_source: false,
        can_edit_visibility: false,
        can_edit_protection: false,
        can_edit_share: false,
        recipe_view: Some((page, stored_var_idx)),
    };

    if let Ok(mut opening) = runtime.opening_gui.lock() {
        opening.insert(player_uuid);
    }
    if let Ok(mut guis) = runtime.guis.lock() {
        guis.insert(player_uuid, new_session.clone());
    }
    let inv = player.get_inventory();
    if let Some(carried) = inv.get_cursor_item() {
        inv.set_cursor_item(None).await;
        let _ = inv.give_item(carried, true).await;
    }
    player.open_gui(gui).await;
    inv.set_cursor_item(None).await;
    if let Ok(mut guis) = runtime.guis.lock() {
        guis.insert(player_uuid, new_session);
    }
    if let Ok(mut opening) = runtime.opening_gui.lock() {
        opening.remove(&player_uuid);
    }
}

/// Opens a native Bedrock `SimpleForm` summarizing all 6 StonyObelisks recipe groups.
/// Human-readable item name from a registry key
/// (`minecraft:chiseled_stone_bricks` -> `Chiseled Stone Bricks`).
fn pretty_item(id: &str) -> String {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    name.split('_')
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Renders a 3x3 recipe grid as readable text rows (Bedrock forms have no item icons).
fn recipe_grid_text(grid: &[Option<&str>; 9], yield_count: u8) -> String {
    let row = |cells: &[Option<&str>]| -> String {
        cells
            .iter()
            .map(|c| c.map(pretty_item).unwrap_or_else(|| "-".to_owned()))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    format!(
        "Top:    {}\nMiddle: {}\nBottom: {}\nYields: {}",
        row(&grid[0..3]),
        row(&grid[3..6]),
        row(&grid[6..9]),
        yield_count
    )
}

/// 3x3 grid for an obelisk variant (mirrors the Java recipe GUI).
fn obelisk_grid(v: ObeliskVariant) -> [Option<&'static str>; 9] {
    [
        None,
        Some(v.item_material()),
        None,
        Some(v.base_block()),
        Some("minecraft:ender_pearl"),
        Some(v.base_block()),
        Some("minecraft:obsidian"),
        Some("minecraft:lodestone"),
        Some("minecraft:obsidian"),
    ]
}

/// 3x3 grid for a link plate variant (mirrors the Java recipe GUI).
fn plate_grid(v: LinkPlateVariant) -> [Option<&'static str>; 9] {
    [
        None,
        Some("minecraft:ender_pearl"),
        None,
        Some("minecraft:redstone"),
        Some(v.item_material()),
        Some("minecraft:redstone"),
        None,
        None,
        None,
    ]
}

const LODESTAR_GRID: [Option<&str>; 9] = [
    Some("minecraft:gold_ingot"),
    Some("minecraft:ender_eye"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:amethyst_shard"),
    Some("minecraft:compass"),
    Some("minecraft:amethyst_shard"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:obsidian"),
    Some("minecraft:gold_ingot"),
];

const GILDED_EYE_GRID: [Option<&str>; 9] = [
    Some("minecraft:lapis_lazuli"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:lapis_lazuli"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:ender_eye"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:lapis_lazuli"),
    Some("minecraft:gold_ingot"),
    Some("minecraft:lapis_lazuli"),
];

const RECALL_SHARD_GRID: [Option<&str>; 9] = [
    None,
    Some("minecraft:amethyst_shard"),
    None,
    Some("minecraft:amethyst_shard"),
    Some("minecraft:ender_pearl"),
    Some("minecraft:amethyst_shard"),
    None,
    Some("minecraft:amethyst_shard"),
    None,
];

const BOUND_PEARL_GRID: [Option<&str>; 9] = [
    None,
    Some("minecraft:copper_ingot"),
    None,
    Some("minecraft:copper_ingot"),
    Some("minecraft:ender_pearl"),
    Some("minecraft:copper_ingot"),
    None,
    Some("minecraft:copper_ingot"),
    None,
];

const BACK_TO_CATEGORIES: &str = "<< Back to Categories";
const BACK_TO_VARIANTS: &str = "<< Back to Variants";

/// Opens one page of the Bedrock recipe browser and registers its session.
/// Every button navigates: categories -> variant lists -> per-item detail pages.
async fn open_bedrock_recipes_page(runtime: &Arc<Runtime>, player: &Player, page: RecipePage) {
    let Some(bedrock) = player.as_bedrock() else {
        return;
    };
    let player_uuid = Runtime::uuid_of(player);

    let (title, content, buttons): (String, String, Vec<(String, Option<&'static str>)>) =
        match page {
            RecipePage::Categories => (
                "StonyObelisks Recipes".to_owned(),
                "Pick a category to browse its recipes:".to_owned(),
                vec![
                    (
                        "Obelisks (20 Variants)".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:chiseled_stone_bricks"),
                    ),
                    (
                        "Link Plates (17 Variants)".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:stone_pressure_plate"),
                    ),
                    (
                        "Lodestar (Reusable)".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:compass"),
                    ),
                    (
                        "Gilded Eye".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:ender_eye"),
                    ),
                    (
                        "Recall Shard (x2)".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:amethyst_shard"),
                    ),
                    (
                        "Bound Pearl (x2)".to_owned(),
                        crate::bedrock_icons::icon_path("minecraft:ender_pearl"),
                    ),
                ],
            ),
            RecipePage::ObeliskVariants => {
                let mut buttons: Vec<(String, Option<&'static str>)> = ObeliskVariant::ALL
                    .iter()
                    .map(|v| {
                        (
                            format!(
                                "{}\nBase: {} | Cap: {}",
                                v.display_name(),
                                pretty_item(v.base_block()),
                                pretty_item(v.top_block())
                            ),
                            crate::bedrock_icons::icon_path(v.top_block()),
                        )
                    })
                    .collect();
                buttons.push((BACK_TO_CATEGORIES.to_owned(), None));
                (
                    "Obelisk Recipes (20 Variants)".to_owned(),
                    "Pick a variant to see its full recipe:".to_owned(),
                    buttons,
                )
            }
            RecipePage::PlateVariants => {
                let mut buttons: Vec<(String, Option<&'static str>)> = LinkPlateVariant::ALL
                    .iter()
                    .map(|v| {
                        (
                            format!("{}\nPlate: {}", v.display_name(), pretty_item(v.block_id())),
                            crate::bedrock_icons::icon_path(v.block_id()),
                        )
                    })
                    .collect();
                buttons.push((BACK_TO_CATEGORIES.to_owned(), None));
                (
                    "Link Plate Recipes (17 Variants)".to_owned(),
                    "Pick a variant to see its full recipe:".to_owned(),
                    buttons,
                )
            }
            RecipePage::ObeliskDetail(idx) => {
                let v = ObeliskVariant::ALL[idx % ObeliskVariant::ALL.len()];
                let content = format!(
                    "Recipe (Crafting Table):\n{}\n\nBuild: place the Obelisk item on the ground.\nBase block: {}\nCap block (item icon): {}",
                    recipe_grid_text(&obelisk_grid(v), 1),
                    pretty_item(v.base_block()),
                    pretty_item(v.top_block())
                );
                (
                    v.display_name().to_owned(),
                    content,
                    vec![(BACK_TO_VARIANTS.to_owned(), None)],
                )
            }
            RecipePage::PlateDetail(idx) => {
                let v = LinkPlateVariant::ALL[idx % LinkPlateVariant::ALL.len()];
                let content = format!(
                    "Recipe (Crafting Table):\n{}\n\nUse: place the Link Plate item on the ground, then link it to an Obelisk. Step on the plate to teleport.",
                    recipe_grid_text(&plate_grid(v), 1)
                );
                (
                    v.display_name().to_owned(),
                    content,
                    vec![(BACK_TO_VARIANTS.to_owned(), None)],
                )
            }
            RecipePage::LodestarDetail => (
                "Lodestar".to_owned(),
                format!(
                    "Recipe (Crafting Table):\n{}\n\nUse: hold and right-click to open the Obelisk menu from anywhere. Reusable; has a cooldown.",
                    recipe_grid_text(&LODESTAR_GRID, 1)
                ),
                vec![(BACK_TO_CATEGORIES.to_owned(), None)],
            ),
            RecipePage::GildedEyeDetail => (
                "Gilded Eye".to_owned(),
                format!(
                    "Recipe (Crafting Table):\n{}\n\nUse: hold and right-click to open the Obelisk menu; the eye is consumed on use.",
                    recipe_grid_text(&GILDED_EYE_GRID, 1)
                ),
                vec![(BACK_TO_CATEGORIES.to_owned(), None)],
            ),
            RecipePage::RecallShardDetail => (
                "Recall Shard (x2)".to_owned(),
                format!(
                    "Recipe (Crafting Table):\n{}\n\nUse: hold and right-click to return to your last Obelisk. Consumed on use.",
                    recipe_grid_text(&RECALL_SHARD_GRID, 2)
                ),
                vec![(BACK_TO_CATEGORIES.to_owned(), None)],
            ),
            RecipePage::BoundPearlDetail => (
                "Bound Pearl (x2)".to_owned(),
                format!(
                    "Recipe (Crafting Table):\n{}\n\nUse: sneak + right-click an Obelisk while holding to bind it, then right-click anywhere to teleport back. Consumed on use.",
                    recipe_grid_text(&BOUND_PEARL_GRID, 2)
                ),
                vec![(BACK_TO_CATEGORIES.to_owned(), None)],
            ),
        };

    let mut form =
        SimpleFormBuilder::new(TextComponent::text(&title), TextComponent::text(&content));
    for (label, icon) in &buttons {
        form = form.button(TextComponent::text(label), icon.map(path_image));
    }
    let form_id = bedrock.open_form(form.build()).await;
    if let Ok(mut forms) = runtime.bedrock_forms.lock() {
        forms.insert(
            form_id,
            BedrockSession {
                player_uuid,
                kind: BedrockFormKind::RecipeViewer { page },
            },
        );
    }
}

/// Opens the best native UI for `player` (Bedrock Form for Bedrock clients, Chest GUI for Java clients).
pub async fn open_obelisk_menu(
    runtime: &Arc<Runtime>,
    player: &Player,
    source_obelisk: Option<Uuid>,
    linking_plate: Option<Uuid>,
    used_lodestar: bool,
    used_gilded_eye: bool,
    page: usize,
) {
    if player.as_bedrock().is_some() {
        let view = BedrockListView {
            source_obelisk,
            linking_plate,
            used_lodestar,
            used_gilded_eye,
            page: page.saturating_sub(1),
            pin_mode: false,
        };
        open_bedrock_obelisk_form(runtime, player, view).await;
    } else {
        open_java_chest_gui(
            runtime,
            player,
            source_obelisk,
            linking_plate,
            used_lodestar,
            used_gilded_eye,
            page,
        )
        .await;
    }
}

/// Opens the paginated 4-row Chest GUI (`Generic9x4`) for Java players.
pub async fn open_java_chest_gui(
    runtime: &Arc<Runtime>,
    player: &Player,
    source_obelisk: Option<Uuid>,
    linking_plate: Option<Uuid>,
    used_lodestar: bool,
    used_gilded_eye: bool,
    page: usize,
) {
    let player_uuid = Runtime::uuid_of(player);
    runtime.clear_sign_prompt(player).await;
    let player_name = player.get_name();
    let is_manager = runtime.is_manager(player).await;
    let can_edit_visibility = runtime.can_edit_visibility(player).await;
    let can_set_public = runtime.can_public_visibility(player).await;
    let can_edit_protection = runtime.can_edit_protection(player).await;
    let can_edit_share = runtime.can_edit_share(player).await;
    let bypass = runtime
        .travel_bypass_for(player, used_gilded_eye && runtime.activators_waive_xp())
        .await;
    let benefits = runtime.effective_benefits_for(player).await;
    let origin_pos = player.get_position();
    let origin_coord = BlockCoord::new(
        monument::world_key(&player.get_world()),
        origin_pos.0.floor() as i32,
        origin_pos.1.floor() as i32,
        origin_pos.2.floor() as i32,
    );

    let (
        slice,
        source_ws,
        linking_plate_obj,
        can_manage_source,
        can_manage_plate,
        show_coords,
        global_ws_holo,
        global_plate_holo,
        pinned_ids,
        xp_costs,
    ) = {
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        let visible =
            svc.visible_obelisks_for(player_uuid, &player_name, is_manager, source_obelisk, false);
        let slice = ObeliskService::paginate(&visible, page, SLOTS_PER_PAGE);
        let src = source_obelisk.and_then(|id| svc.get_obelisk(id).cloned());
        let plate_obj = linking_plate.and_then(|id| svc.get_link_plate(id).cloned());
        let can_manage = src
            .as_ref()
            .is_some_and(|w| svc.can_edit(w, player_uuid, is_manager));
        let can_manage_pl = plate_obj
            .as_ref()
            .is_some_and(|p| svc.can_edit_plate(p, player_uuid, is_manager));
        let pinned: Vec<Uuid> = svc
            .player_profile(player_uuid)
            .map(|p| p.pinned.clone())
            .unwrap_or_default();
        let costs: Vec<(u32, bool, Option<u32>)> = slice
            .items
            .iter()
            .map(|w| {
                let cross = !origin_coord.world.eq_ignore_ascii_case(&w.pos.coord.world);
                let dist = origin_coord
                    .horizontal_distance(&w.pos.coord)
                    .map(|d| d.round() as u32);
                let xp =
                    svc.compute_xp_cost_with(cross, dist, &bypass, benefits.xp_cost_multiplier);
                (xp, cross, dist)
            })
            .collect();
        (
            slice,
            src,
            plate_obj,
            can_manage,
            can_manage_pl,
            svc.config().general.show_coordinates_in_gui,
            svc.config().general.display_nameplates,
            svc.config().general.display_link_plate_nameplates,
            pinned,
            costs,
        )
    };

    let title = if linking_plate.is_some() {
        format!("&5&lLink Plate &8({}/{})", slice.page, slice.total_pages)
    } else if let Some(ref src) = source_ws {
        format!("&8&l{} &8({}/{})", src.name, slice.page, slice.total_pages)
    } else {
        format!("&8&lStonyObelisks &8({}/{})", slice.page, slice.total_pages)
    };

    let gui = Gui::new(
        Screen::Generic9x4,
        TextComponent::from_legacy_string_with_code(&title, '&'),
    );
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let mut slot_targets = Vec::with_capacity(slice.items.len());
    for (idx, (ws, (xp, cross, dist))) in slice.items.iter().zip(xp_costs).enumerate() {
        let is_pinned = pinned_ids.contains(&ws.id);
        let item = build_obelisk_gui_item(
            ws,
            is_pinned,
            show_coords,
            xp,
            cross,
            dist,
            linking_plate.is_some(),
        )
        .await;
        gui.set_item(idx as u32, item).await;
        slot_targets.push(ws.id);
    }

    for slot in 27..36 {
        let filler = build_button("minecraft:gray_stained_glass_pane", "&8 ", &[]).await;
        gui.set_item(slot, filler).await;
    }

    if slice.page > 1 {
        let prev = build_button(
            "minecraft:arrow",
            "&b◀ Previous Page",
            &[&format!("&7Go to page {}", slice.page - 1)],
        )
        .await;
        gui.set_item(SLOT_PREV, prev).await;
    }
    if slice.page < slice.total_pages {
        let next = build_button(
            "minecraft:arrow",
            "&bNext Page ▶",
            &[&format!("&7Go to page {}", slice.page + 1)],
        )
        .await;
        gui.set_item(SLOT_NEXT, next).await;
    }

    if let Some(ref src) = source_ws
        && can_manage_source
        && linking_plate.is_none()
    {
        let icon_btn = build_button(
            &src.icon_item,
            "&aObelisk Icon",
            &[
                &format!("&7Current: &f{}", src.icon_item),
                "&ePick up an item from your inventory",
                "&eand click here to set this Obelisk's icon.",
                "&7Right-click (empty hand) to reset icon.",
            ],
        )
        .await;
        gui.set_item(SLOT_ICON, icon_btn).await;

        if can_edit_visibility {
            let (vis_mat, vis_color) = match src.visibility {
                Visibility::Public => ("minecraft:ender_eye", "&a"),
                Visibility::Discoverable => ("minecraft:compass", "&b"),
                Visibility::Private => ("minecraft:iron_door", "&c"),
            };
            let cycle_lore = if can_set_public {
                "&bDiscoverable &7-> &aPublic &7-> &cPrivate"
            } else {
                "&bDiscoverable &7↔ &cPrivate"
            };
            let vis_btn = build_button(
                vis_mat,
                &format!("&eVisibility: {vis_color}{}", src.visibility.label()),
                &["&7Click to cycle:", cycle_lore],
            )
            .await;
            gui.set_item(SLOT_VISIBILITY, vis_btn).await;
        }

        if can_edit_protection {
            let (prot_mat, prot_label) = if src.protected {
                ("minecraft:shield", "&aProtected")
            } else {
                ("minecraft:barrier", "&cUnprotected")
            };
            let prot_btn = build_button(
                prot_mat,
                &format!("&eProtection: {prot_label}"),
                &[
                    "&7When protected, only the owner or a manager",
                    "&7can break this obelisk (and explosions cannot).",
                    "&eClick to toggle.",
                ],
            )
            .await;
            gui.set_item(SLOT_PROTECTION, prot_btn).await;
        }

        let rename_btn = build_button(
            "minecraft:name_tag",
            "&bRename Obelisk",
            &[
                &format!("&7Current: &f{}", src.name),
                "&eClick to open the Sign Editor.",
            ],
        )
        .await;
        gui.set_item(SLOT_RENAME, rename_btn).await;

        if can_edit_share {
            let share_summary = if src.shared_with.is_empty() {
                "&7Shared with: &8(none)".to_owned()
            } else {
                format!("&7Shared with: &f{}", src.shared_with.join(", "))
            };
            let share_btn = build_button(
                "minecraft:writable_book",
                "&dManage Shared Players",
                &[
                    &share_summary,
                    "&eClick to edit via Sign Editor (&fplayer&e / &c-player&e).",
                ],
            )
            .await;
            gui.set_item(SLOT_SHARE, share_btn).await;
        }

        let (holo_mat, holo_title) = if src.show_hologram {
            ("minecraft:glow_ink_sac", "&aHologram: Shown")
        } else {
            ("minecraft:ink_sac", "&7Hologram: Hidden")
        };
        let mut holo_lore = vec!["&7Toggle this Obelisk's floating nameplate."];
        if !global_ws_holo {
            holo_lore.push("&cNote: Globally disabled in config.toml.");
        }
        holo_lore.push("&eClick to toggle.");
        let holo_btn = build_button(holo_mat, holo_title, &holo_lore).await;
        gui.set_item(SLOT_HOLOGRAM, holo_btn).await;
    } else if let Some(ref plate) = linking_plate_obj
        && can_manage_plate
    {
        let (holo_mat, holo_title) = if plate.show_hologram {
            ("minecraft:glow_ink_sac", "&aHologram: Shown")
        } else {
            ("minecraft:ink_sac", "&7Hologram: Hidden")
        };
        let mut holo_lore = vec!["&7Toggle this Link Plate's floating nameplate."];
        if !global_plate_holo {
            holo_lore.push("&cNote: Globally disabled in config.toml.");
        }
        holo_lore.push("&eClick to toggle.");
        let holo_btn = build_button(holo_mat, holo_title, &holo_lore).await;
        gui.set_item(SLOT_HOLOGRAM, holo_btn).await;
    }

    let info_item = build_button(
        "minecraft:lodestone",
        &format!("&6Page {}/{}", slice.page, slice.total_pages),
        &[
            &format!("&7Visible Obelisks: &f{}", slice.total_items),
            "&7Left-click an Obelisk to warp.",
            "&7Right-click an Obelisk to pin/unpin.",
        ],
    )
    .await;
    gui.set_item(SLOT_INFO, info_item).await;

    let new_session = GuiSession {
        source_obelisk,
        linking_plate,
        used_lodestar,
        used_gilded_eye,
        page: slice.page,
        total_pages: slice.total_pages,
        slot_targets,
        can_manage_source,
        can_edit_visibility,
        can_edit_protection,
        can_edit_share,
        recipe_view: None,
    };

    // Guard against `OnInventoryClose` fired by replacing an already-open screen:
    // mark player as transitioning, open the new GUI, then store the active session.
    if let Ok(mut opening) = runtime.opening_gui.lock() {
        opening.insert(player_uuid);
    }
    if let Ok(mut guis) = runtime.guis.lock() {
        guis.insert(player_uuid, new_session.clone());
    }

    // Safely return any real item held on the player's cursor before replacing the screen so
    // drag-and-replace icon changes never lose or duplicate items.
    let inv = player.get_inventory();
    if let Some(carried) = inv.get_cursor_item() {
        inv.set_cursor_item(None).await;
        let _ = inv.give_item(carried, true).await;
    }

    player.open_gui(gui).await;
    inv.set_cursor_item(None).await;

    if let Ok(mut guis) = runtime.guis.lock() {
        guis.insert(player_uuid, new_session);
    }
    if let Ok(mut opening) = runtime.opening_gui.lock() {
        opening.remove(&player_uuid);
    }
}

/// Handles a click inside an open StonyObelisks Chest GUI.
pub async fn handle_gui_click(
    runtime: &Arc<Runtime>,
    player: &Player,
    raw_slot: i16,
    click_type: ClickType,
) -> bool {
    let player_uuid = Runtime::uuid_of(player);
    let session = {
        let Ok(guis) = runtime.guis.lock() else {
            return false;
        };
        guis.get(&player_uuid).cloned()
    };
    let Some(session) = session else {
        return false;
    };

    if let Some((recipe_page, var_idx)) = session.recipe_view {
        if !(0..36).contains(&raw_slot) {
            return true;
        }
        if click_type != ClickType::Left {
            return true;
        }
        match raw_slot as u32 {
            SLOT_PREV if recipe_page > 1 => {
                open_java_recipes_gui(runtime, player, recipe_page - 1, 0).await;
            }
            SLOT_NEXT if recipe_page < RECIPE_TOTAL_PAGES => {
                open_java_recipes_gui(runtime, player, recipe_page + 1, 0).await;
            }
            SLOT_INFO if recipe_page == 1 || recipe_page == 2 => {
                open_java_recipes_gui(runtime, player, recipe_page, var_idx.wrapping_add(1)).await;
            }
            _ => {}
        }
        return true;
    }

    if raw_slot < 0 {
        return true;
    }
    // Allow ONLY plain left-click inside the player's own bottom inventory (slots >= 36) so
    // players can pick up/put back an item to drag onto an Obelisk icon slot.
    // Every other click type (shift-click, drop, number-key, double-click, right-click) is
    // cancelled to keep the Chest GUI 100% tamper-proof.
    if raw_slot >= 36 {
        return click_type != ClickType::Left;
    }
    let slot = raw_slot as u32;
    let is_plain_left = click_type == ClickType::Left;
    let is_plain_right = click_type == ClickType::Right;

    // Ignore shift-clicks, drop keys, number keys, etc. (still cancelled to preserve anti-theft).
    if !is_plain_left && !is_plain_right {
        return true;
    }

    let carried = player.get_inventory().get_cursor_item();

    if (slot as usize) < session.slot_targets.len() {
        let target_id = session.slot_targets[slot as usize];

        // Drag-and-replace icon on a destination Obelisk slot when carrying a real item.
        if is_plain_left && let Some(cur) = carried {
            let is_manager = runtime.is_manager(player).await;
            let icon_key = cur.get_registry_key().await;
            let res = {
                let Ok(mut svc) = runtime.service.lock() else {
                    return true;
                };
                svc.set_icon(target_id, Some(player_uuid), is_manager, &icon_key)
            };
            match res {
                Ok(ws) => {
                    Runtime::send_actionbar(
                        player,
                        &format!("&aUpdated icon for &f{}&a!", ws.name),
                    );
                    open_java_chest_gui(
                        runtime,
                        player,
                        session.source_obelisk,
                        session.linking_plate,
                        session.used_lodestar,
                        session.used_gilded_eye,
                        session.page,
                    )
                    .await;
                }
                Err(_) => Runtime::send_player(
                    player,
                    "&6[SO]&r &cOnly the owner or a manager can change this Obelisk's icon.",
                ),
            }
            return true;
        }

        if let Some(plate_id) = session.linking_plate {
            if !is_plain_left {
                return true;
            }
            let is_manager = runtime.is_manager(player).await;
            let res = {
                let Ok(mut svc) = runtime.service.lock() else {
                    return true;
                };
                svc.link_link_plate(plate_id, target_id, Some(player_uuid), is_manager)
                    .map(|p| {
                        let target_name = svc
                            .get_obelisk(target_id)
                            .map(|w| w.name.clone())
                            .unwrap_or_else(|| target_id.to_string());
                        (p, target_name)
                    })
            };
            if let Ok(mut guis) = runtime.guis.lock() {
                guis.remove(&player_uuid);
            }
            player.close_inventory().await;
            match res {
                Ok((plate, target_name)) => {
                    refresh_link_plate_nameplate(runtime, &plate).await;
                    Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &aLinked &f{}&a -> &f{target_name}&a.", plate.name),
                    );
                }
                Err(err) => Runtime::send_player(
                    player,
                    &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                ),
            }
            return true;
        }

        if is_plain_right {
            let player_name = player.get_name();
            let toggle = {
                let Ok(mut svc) = runtime.service.lock() else {
                    return true;
                };
                svc.toggle_pin(player_uuid, &player_name, target_id)
            };
            if let Ok(pinned) = toggle {
                let verb = if pinned { "Pinned" } else { "Unpinned" };
                Runtime::send_actionbar(player, &format!("&e{verb} obelisk"));
                open_java_chest_gui(
                    runtime,
                    player,
                    session.source_obelisk,
                    session.linking_plate,
                    session.used_lodestar,
                    session.used_gilded_eye,
                    session.page,
                )
                .await;
                player.get_inventory().set_cursor_item(None).await;
            }
            return true;
        }

        if let Ok(mut guis) = runtime.guis.lock() {
            guis.remove(&player_uuid);
        }
        player.close_inventory().await;

        let warp_res = runtime
            .start_warp(
                player,
                target_id,
                session.used_lodestar,
                session.used_gilded_eye && runtime.activators_waive_xp(),
            )
            .await;
        match warp_res {
            Ok(()) => {
                if session.used_gilded_eye {
                    consume_one_matching_hand_item(player, "gilded_eye").await;
                }
            }
            Err(err) => Runtime::send_player(
                player,
                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
            ),
        }
        return true;
    }

    // Handle SLOT_ICON right-click reset before restricting remaining toolbar slots to left-click.
    if slot == SLOT_ICON && session.can_manage_source && session.linking_plate.is_none() {
        if let Some(src_id) = session.source_obelisk {
            if is_plain_right && carried.is_none() {
                let is_manager = runtime.is_manager(player).await;
                let Some(reset_target) = default_obelisk_icon(runtime, src_id) else {
                    return true;
                };
                let res = {
                    let Ok(mut svc) = runtime.service.lock() else {
                        return true;
                    };
                    svc.set_icon(src_id, Some(player_uuid), is_manager, &reset_target)
                };
                match res {
                    Ok(ws) => {
                        Runtime::send_actionbar(
                            player,
                            &format!("&eReset icon for &f{}&e.", ws.name),
                        );
                        open_java_chest_gui(
                            runtime,
                            player,
                            session.source_obelisk,
                            None,
                            session.used_lodestar,
                            session.used_gilded_eye,
                            session.page,
                        )
                        .await;
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
                return true;
            }
            if is_plain_left {
                if let Some(cur) = carried {
                    let is_manager = runtime.is_manager(player).await;
                    let icon_key = cur.get_registry_key().await;
                    let res = {
                        let Ok(mut svc) = runtime.service.lock() else {
                            return true;
                        };
                        svc.set_icon(src_id, Some(player_uuid), is_manager, &icon_key)
                    };
                    match res {
                        Ok(ws) => {
                            Runtime::send_actionbar(
                                player,
                                &format!("&aUpdated icon for &f{}&a!", ws.name),
                            );
                            open_java_chest_gui(
                                runtime,
                                player,
                                session.source_obelisk,
                                None,
                                session.used_lodestar,
                                session.used_gilded_eye,
                                session.page,
                            )
                            .await;
                        }
                        Err(err) => Runtime::send_player(
                            player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        ),
                    }
                } else {
                    Runtime::send_actionbar(
                        player,
                        "&ePick up an item from your inventory and click here to set the icon.",
                    );
                }
                return true;
            }
        }
        return true;
    }

    // Toolbar slots respond only to plain left-click.
    if !is_plain_left {
        return true;
    }

    match slot {
        SLOT_PREV if session.page > 1 => {
            open_java_chest_gui(
                runtime,
                player,
                session.source_obelisk,
                session.linking_plate,
                session.used_lodestar,
                session.used_gilded_eye,
                session.page - 1,
            )
            .await;
        }
        SLOT_NEXT if session.page < session.total_pages => {
            open_java_chest_gui(
                runtime,
                player,
                session.source_obelisk,
                session.linking_plate,
                session.used_lodestar,
                session.used_gilded_eye,
                session.page + 1,
            )
            .await;
        }
        SLOT_VISIBILITY if session.can_manage_source && session.can_edit_visibility => {
            if let Some(src_id) = session.source_obelisk {
                if !runtime.can_edit_visibility(player).await {
                    Runtime::send_player(
                        player,
                        "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.visibility).",
                    );
                    return true;
                }
                let is_manager = runtime.is_manager(player).await;
                let can_public = runtime.can_public_visibility(player).await;
                let updated = {
                    let Ok(mut svc) = runtime.service.lock() else {
                        return true;
                    };
                    let current = svc
                        .get_obelisk(src_id)
                        .map(|w| w.visibility)
                        .unwrap_or(Visibility::Discoverable);
                    let next = if can_public {
                        current.next()
                    } else {
                        match current {
                            Visibility::Discoverable | Visibility::Public => Visibility::Private,
                            Visibility::Private => Visibility::Discoverable,
                        }
                    };
                    svc.set_visibility(src_id, Some(player_uuid), is_manager, next)
                };
                match updated {
                    Ok(ws) => {
                        refresh_obelisk_nameplate(runtime, &ws).await;
                        Runtime::send_actionbar(
                            player,
                            &format!("&eVisibility set to &f{}", ws.visibility.label()),
                        );
                        open_java_chest_gui(
                            runtime,
                            player,
                            session.source_obelisk,
                            None,
                            session.used_lodestar,
                            session.used_gilded_eye,
                            session.page,
                        )
                        .await;
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
            }
        }
        SLOT_PROTECTION if session.can_manage_source && session.can_edit_protection => {
            if let Some(src_id) = session.source_obelisk {
                if !runtime.can_edit_protection(player).await {
                    Runtime::send_player(
                        player,
                        "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.protection).",
                    );
                    return true;
                }
                let is_manager = runtime.is_manager(player).await;
                let updated = {
                    let Ok(mut svc) = runtime.service.lock() else {
                        return true;
                    };
                    let next = svc.get_obelisk(src_id).is_some_and(|w| !w.protected);
                    svc.set_protected(src_id, Some(player_uuid), is_manager, next)
                };
                match updated {
                    Ok(ws) => {
                        refresh_obelisk_nameplate(runtime, &ws).await;
                        let label = if ws.protected { "ON" } else { "OFF" };
                        Runtime::send_actionbar(player, &format!("&eProtection: &f{label}"));
                        open_java_chest_gui(
                            runtime,
                            player,
                            session.source_obelisk,
                            None,
                            session.used_lodestar,
                            session.used_gilded_eye,
                            session.page,
                        )
                        .await;
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
            }
        }
        SLOT_RENAME if session.can_manage_source => {
            if let Some(src_id) = session.source_obelisk {
                open_sign_prompt(runtime, player, src_id, SignPromptAction::Rename).await;
            }
        }
        SLOT_SHARE if session.can_manage_source && session.can_edit_share => {
            if let Some(src_id) = session.source_obelisk {
                if !runtime.can_edit_share(player).await {
                    Runtime::send_player(
                        player,
                        "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.share).",
                    );
                    return true;
                }
                open_sign_prompt(runtime, player, src_id, SignPromptAction::Share).await;
            }
        }
        SLOT_HOLOGRAM => {
            if let Some(plate_id) = session.linking_plate {
                let is_manager = runtime.is_manager(player).await;
                let updated = {
                    let Ok(mut svc) = runtime.service.lock() else {
                        return true;
                    };
                    let next = svc
                        .get_link_plate(plate_id)
                        .is_some_and(|p| !p.show_hologram);
                    svc.set_link_plate_show_hologram(plate_id, Some(player_uuid), is_manager, next)
                };
                match updated {
                    Ok(plate) => {
                        refresh_link_plate_nameplate(runtime, &plate).await;
                        let label = if plate.show_hologram {
                            "Shown"
                        } else {
                            "Hidden"
                        };
                        Runtime::send_actionbar(player, &format!("&eHologram: &f{label}"));
                        open_java_chest_gui(
                            runtime,
                            player,
                            None,
                            Some(plate_id),
                            false,
                            false,
                            session.page,
                        )
                        .await;
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
            } else if session.can_manage_source
                && let Some(src_id) = session.source_obelisk
            {
                let is_manager = runtime.is_manager(player).await;
                let updated = {
                    let Ok(mut svc) = runtime.service.lock() else {
                        return true;
                    };
                    let next = svc.get_obelisk(src_id).is_some_and(|w| !w.show_hologram);
                    svc.set_show_hologram(src_id, Some(player_uuid), is_manager, next)
                };
                match updated {
                    Ok(ws) => {
                        refresh_obelisk_nameplate(runtime, &ws).await;
                        let label = if ws.show_hologram { "Shown" } else { "Hidden" };
                        Runtime::send_actionbar(player, &format!("&eHologram: &f{label}"));
                        open_java_chest_gui(
                            runtime,
                            player,
                            session.source_obelisk,
                            None,
                            session.used_lodestar,
                            session.used_gilded_eye,
                            session.page,
                        )
                        .await;
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
            }
        }
        _ => {}
    }

    true
}

/// Picks a nearby `air` coordinate inside the player's loaded chunk for the transient Sign Editor block.
fn pick_sign_prompt_pos(
    runtime: &Arc<Runtime>,
    player: &Player,
    world_key: &str,
) -> Option<BlockPos> {
    let world = player.get_world();
    let pos = player.get_position();
    let px = pos.0.floor() as i32;
    let py = pos.1.floor() as i32;
    let pz = pos.2.floor() as i32;
    let (min_y, max_y) = if world_key.eq_ignore_ascii_case("minecraft:overworld") {
        (-60, 310)
    } else {
        (4, 248)
    };
    let candidates = [
        BlockPos {
            x: px,
            y: (py + 4).clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px,
            y: (py + 3).clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px,
            y: (py + 5).clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px,
            y: (py - 3).clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px + 1,
            y: py.clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px - 1,
            y: py.clamp(min_y, max_y),
            z: pz,
        },
        BlockPos {
            x: px,
            y: py.clamp(min_y, max_y),
            z: pz + 1,
        },
        BlockPos {
            x: px,
            y: py.clamp(min_y, max_y),
            z: pz - 1,
        },
    ];
    for candidate in candidates {
        if !world.get_block_state(candidate).is_air {
            continue;
        }
        let coord = BlockCoord::new(world_key.to_owned(), candidate.x, candidate.y, candidate.z);
        let occupied = runtime.service.lock().ok().is_some_and(|svc| {
            svc.obelisk_at(&coord).is_some() || svc.link_plate_at(&coord).is_some()
        }) || runtime.is_sign_prompt_block(&coord);
        if !occupied {
            return Some(candidate);
        }
    }
    None
}

/// Opens a native Minecraft Sign Editor backed by a transient `oak_sign` placed in a nearby `air`
/// block (break-protected and restored immediately to `air` on submit, cancel, chat, GUI open,
/// disconnect, timeout, or unload).
///
/// Pumpkin `0.3.1+26.4.1-26.70` + Horizon `nightly-2026-12-29-fbf1ec3` keeps the Sign Editor closed
/// on pure client-only `send_block_change` + `CBlockEntityData` signs and immediately closes it if
/// the block reverts to `air` while open, so a transient server-backed block is required for live
/// Sign Editor support.
async fn open_sign_prompt(
    runtime: &Arc<Runtime>,
    player: &Player,
    obelisk_id: Uuid,
    action: SignPromptAction,
) {
    let player_uuid = Runtime::uuid_of(player);
    runtime.clear_sign_prompt(player).await;

    let world = player.get_world();
    let world_key = monument::world_key(&world);
    let Some(fake_pos) = pick_sign_prompt_pos(runtime, player, &world_key) else {
        Runtime::send_player(
            player,
            "&6[SO]&r &cNo empty space nearby to open the Sign Editor — use &f/so rename&c or &f/so share&c.",
        );
        return;
    };
    let expires_at = Runtime::now_epoch() + 60;

    if let Ok(mut guis) = runtime.guis.lock() {
        guis.remove(&player_uuid);
    }
    if let Ok(mut prompts) = runtime.sign_prompts.lock() {
        prompts.insert(
            player_uuid,
            SignPrompt {
                obelisk_id,
                action,
                world_key,
                fake_pos,
                expires_at,
            },
        );
    }

    player.close_inventory().await;
    let _ = world
        .set_block_by_name(
            fake_pos,
            "minecraft:oak_sign".to_owned(),
            BlockFlags::NOTIFY_LISTENERS,
        )
        .await;

    match action {
        SignPromptAction::Rename => {
            Runtime::send_player(
                player,
                "&6[SO]&r &eType the new Obelisk name on the sign and click &fDone&e (leave blank to cancel).",
            );
            Runtime::send_actionbar(player, "&eType the new name and click Done");
        }
        SignPromptAction::Share => {
            Runtime::send_player(
                player,
                "&6[SO]&r &eType usernames on the sign (one per line or comma-separated; &c-name&e to remove). Leave blank to cancel.",
            );
            Runtime::send_actionbar(player, "&eType player names and click Done");
        }
    }

    // Open the editor on tick +1 so the client processes CCloseScreen and the transient sign block first.
    let rt = runtime.clone();
    let wit_id = monument::to_wit_uuid(player_uuid);
    scheduler::schedule_delayed_task(1, move |server| async move {
        let still_active = rt
            .sign_prompts
            .lock()
            .ok()
            .and_then(|map| map.get(&player_uuid).cloned())
            .is_some_and(|p| {
                p.fake_pos.x == fake_pos.x
                    && p.fake_pos.y == fake_pos.y
                    && p.fake_pos.z == fake_pos.z
                    && p.expires_at == expires_at
            });
        if !still_active {
            return;
        }
        if let Some(p) = server.get_player_by_uuid(wit_id) {
            p.open_sign_editor(fake_pos, true);
        }
    });
}

/// Destination buttons per Bedrock list page before Prev/Next navigation appears.
const BEDROCK_LIST_PAGE_SIZE: usize = 8;

/// Text of one destination button: pin star and name, then dimension, location, distance and cost
/// (the details the Java Chest GUI shows as item lore).
fn bedrock_destination_label(
    ws: &Obelisk,
    is_pinned: bool,
    show_coords: bool,
    distance: Option<u32>,
    xp_cost: Option<u32>,
) -> String {
    let star = if is_pinned { "★ " } else { "" };
    let mut details = short_world_name(&ws.pos.coord.world).to_owned();
    if show_coords {
        details.push_str(&format!(
            " ({}, {}, {})",
            ws.pos.coord.x, ws.pos.coord.y, ws.pos.coord.z
        ));
    }
    if let Some(d) = distance {
        details.push_str(&format!(" • {d}m"));
    }
    match xp_cost {
        Some(0) => details.push_str(" • Free"),
        Some(xp) => details.push_str(&format!(" • {xp} XP")),
        None => {}
    }
    format!("{star}{}\n{details}", ws.name)
}

/// Opens a native Bedrock `SimpleForm` listing visible Obelisks (+ optional Pin / Manage buttons).
async fn open_bedrock_obelisk_form(runtime: &Arc<Runtime>, player: &Player, view: BedrockListView) {
    let BedrockListView {
        source_obelisk,
        linking_plate,
        used_gilded_eye,
        page,
        pin_mode,
        ..
    } = view;
    let Some(bedrock) = player.as_bedrock() else {
        return;
    };
    let player_uuid = Runtime::uuid_of(player);
    runtime.clear_sign_prompt(player).await;
    let player_name = player.get_name();
    let is_manager = runtime.is_manager(player).await;
    let bypass = runtime
        .travel_bypass_for(player, used_gilded_eye && runtime.activators_waive_xp())
        .await;
    let benefits = runtime.effective_benefits_for(player).await;
    let origin_pos = player.get_position();
    let origin_coord = BlockCoord::new(
        monument::world_key(&player.get_world()),
        origin_pos.0.floor() as i32,
        origin_pos.1.floor() as i32,
        origin_pos.2.floor() as i32,
    );

    let (
        visible,
        source_ws,
        linking_plate_obj,
        can_manage,
        can_manage_plate,
        show_coords,
        global_plate_holo,
        pinned_ids,
        travel_info,
    ) = {
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        // Same order as the Java GUI: pins first, then the player's `/so reorder` order.
        let visible =
            svc.visible_obelisks_for(player_uuid, &player_name, is_manager, source_obelisk, false);
        let src = source_obelisk.and_then(|id| svc.get_obelisk(id).cloned());
        let plate_obj = linking_plate.and_then(|id| svc.get_link_plate(id).cloned());
        let can_manage = src
            .as_ref()
            .is_some_and(|w| svc.can_edit(w, player_uuid, is_manager));
        let can_manage_plate = plate_obj
            .as_ref()
            .is_some_and(|p| svc.can_edit_plate(p, player_uuid, is_manager));
        let pinned: Vec<Uuid> = svc
            .player_profile(player_uuid)
            .map(|p| p.pinned.clone())
            .unwrap_or_default();
        let travel: Vec<(Option<u32>, u32)> = visible
            .iter()
            .map(|w| {
                let cross = !origin_coord.world.eq_ignore_ascii_case(&w.pos.coord.world);
                let dist = origin_coord
                    .horizontal_distance(&w.pos.coord)
                    .map(|d| d.round() as u32);
                let xp =
                    svc.compute_xp_cost_with(cross, dist, &bypass, benefits.xp_cost_multiplier);
                (dist, xp)
            })
            .collect();
        (
            visible,
            src,
            plate_obj,
            can_manage,
            can_manage_plate,
            svc.config().general.show_coordinates_in_gui,
            svc.config().general.display_link_plate_nameplates,
            pinned,
            travel,
        )
    };

    let base_title = if linking_plate.is_some() {
        "Link Plate".to_owned()
    } else if let Some(ref src) = source_ws {
        format!("Obelisk: {}", src.name)
    } else {
        "StonyObelisks".to_owned()
    };
    let pin_mode = pin_mode && linking_plate.is_none();
    let subtitle = if visible.is_empty() {
        "No other Obelisks available yet. Discover or place more Obelisks!".to_owned()
    } else if linking_plate.is_some() {
        "Select a destination Obelisk for this Link Plate:".to_owned()
    } else if pin_mode {
        "Select an Obelisk to pin or unpin it:".to_owned()
    } else {
        "Select an Obelisk to teleport:".to_owned()
    };

    // Paginate long lists so 30+ destinations stay navigable on a phone screen.
    let total = visible.len();
    let max_page = total.saturating_sub(1) / BEDROCK_LIST_PAGE_SIZE;
    let page = page.min(max_page);
    let start = page * BEDROCK_LIST_PAGE_SIZE;
    let has_prev_button = page > 0;
    let has_next_button = start + BEDROCK_LIST_PAGE_SIZE < total;
    let title = if max_page > 0 {
        format!("{} ({}/{})", base_title, page + 1, max_page + 1)
    } else {
        base_title
    };

    let mut form =
        SimpleFormBuilder::new(TextComponent::text(&title), TextComponent::text(&subtitle));

    let mut targets = Vec::with_capacity(BEDROCK_LIST_PAGE_SIZE);
    for (ws, (dist, xp)) in visible
        .iter()
        .zip(travel_info.iter())
        .skip(start)
        .take(BEDROCK_LIST_PAGE_SIZE)
    {
        let label = bedrock_destination_label(
            ws,
            pinned_ids.contains(&ws.id),
            show_coords,
            *dist,
            linking_plate.is_none().then_some(*xp),
        );
        let image = crate::bedrock_icons::icon_path(&ws.icon_item).map(path_image);
        form = form.button(TextComponent::text(&label), image);
        targets.push(ws.id);
    }

    if has_prev_button {
        form = form.button(TextComponent::text("<< Prev Page"), None);
    }
    if has_next_button {
        form = form.button(TextComponent::text("Next Page >>"), None);
    }

    let has_pin_button = total > 0 && linking_plate.is_none();
    if has_pin_button {
        let label = if pin_mode {
            "Done Pinning"
        } else {
            "Pin / Unpin Obelisks"
        };
        form = form.button(TextComponent::text(label), None);
    }

    let has_manage_button =
        source_ws.is_some() && can_manage && linking_plate.is_none() && !pin_mode;
    if has_manage_button {
        form = form.button(TextComponent::text("Manage This Obelisk"), None);
    }

    let has_plate_hologram_button = linking_plate_obj.is_some() && can_manage_plate;
    if let Some(ref plate) = linking_plate_obj
        && has_plate_hologram_button
    {
        let mut label = if plate.show_hologram {
            "Toggle Hologram (Shown)".to_owned()
        } else {
            "Toggle Hologram (Hidden)".to_owned()
        };
        if !global_plate_holo {
            label.push_str("\nGlobally disabled in config.toml");
        }
        form = form.button(TextComponent::text(&label), None);
    }

    let form_id = bedrock.open_form(form.build()).await;
    if let Ok(mut forms) = runtime.bedrock_forms.lock() {
        forms.insert(
            form_id,
            BedrockSession {
                player_uuid,
                kind: BedrockFormKind::ObeliskList {
                    view: BedrockListView {
                        page,
                        pin_mode,
                        ..view
                    },
                    targets,
                    has_prev_button,
                    has_next_button,
                    has_pin_button,
                    has_manage_button,
                    has_plate_hologram_button,
                },
            },
        );
    }
}

/// Opens a native Bedrock `CustomForm` for owners/managers to edit an Obelisk's settings.
async fn open_bedrock_manage_form(runtime: &Arc<Runtime>, player: &Player, obelisk_id: Uuid) {
    let Some(bedrock) = player.as_bedrock() else {
        return;
    };
    let player_uuid = Runtime::uuid_of(player);
    let is_manager = runtime.is_manager(player).await;
    let ws = {
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        let Some(ws) = svc.get_obelisk(obelisk_id) else {
            return;
        };
        if !svc.can_edit(ws, player_uuid, is_manager) {
            Runtime::send_player(
                player,
                "&6[SO]&r &cOnly the obelisk owner or a manager can manage it.",
            );
            return;
        }
        ws.clone()
    };
    // Only show the controls this player is allowed to use, like the Java toolbar.
    let fields = BedrockManageFields {
        visibility: runtime.can_edit_visibility(player).await,
        protection: runtime.can_edit_protection(player).await,
        share: runtime.can_edit_share(player).await,
        offered_public: runtime.can_public_visibility(player).await
            || ws.visibility == Visibility::Public,
    };
    let global_holo = runtime
        .service
        .lock()
        .map(|s| s.config().general.display_nameplates)
        .unwrap_or(true);

    let mut form = CustomFormBuilder::new(TextComponent::text(&format!("Manage: {}", ws.name)))
        .input(
            TextComponent::text("Obelisk Name"),
            "Enter name",
            ws.name.clone(),
        );
    if fields.visibility {
        let (options, index): (&[&str], u32) = if fields.offered_public {
            let index = match ws.visibility {
                Visibility::Discoverable => 0,
                Visibility::Public => 1,
                Visibility::Private => 2,
            };
            (&["Discoverable", "Public", "Private"], index)
        } else {
            let index = u32::from(ws.visibility == Visibility::Private);
            (&["Discoverable", "Private"], index)
        };
        let options = options.iter().map(|o| (*o).to_owned()).collect();
        form = form.dropdown(TextComponent::text("Visibility"), options, index);
    }
    if fields.protection {
        form = form.toggle(TextComponent::text("Protected"), ws.protected);
    }
    let holo_label = if global_holo {
        "Show Hologram"
    } else {
        "Show Hologram (globally disabled in config.toml)"
    };
    form = form.toggle(TextComponent::text(holo_label), ws.show_hologram);
    if fields.share {
        form = form.input(
            TextComponent::text("Shared Players (comma-separated)"),
            "Alice, Bob",
            ws.shared_with.join(", "),
        );
    }
    let form = form
        .input(
            TextComponent::text("GUI Icon Item (e.g. beacon)"),
            "minecraft:beacon",
            ws.icon_item.clone(),
        )
        .toggle(TextComponent::text("Reset Icon to Default"), false)
        .build();

    let form_id = bedrock.open_form(form).await;
    if let Ok(mut forms) = runtime.bedrock_forms.lock() {
        forms.insert(
            form_id,
            BedrockSession {
                player_uuid,
                kind: BedrockFormKind::ManageObelisk { obelisk_id, fields },
            },
        );
    }
}

/// Default GUI icon for an Obelisk: the pedestal block under it (if enabled), else its variant item.
fn default_obelisk_icon(runtime: &Arc<Runtime>, obelisk_id: Uuid) -> Option<String> {
    let svc = runtime.service.lock().ok()?;
    let ws = svc.get_obelisk(obelisk_id)?;
    let pedestal = if svc.config().general.pedestal_block_icon {
        monument::find_world(&runtime.server, &ws.pos.coord.world)
            .and_then(|w| monument::detect_pedestal_icon(&w, &ws.pos.coord))
    } else {
        None
    };
    Some(pedestal.unwrap_or_else(|| ws.variant.item_material().to_owned()))
}

/// Splits an edited comma-separated share list into `(to_remove, to_add)` against `existing`, so
/// untouched entries are never removed and re-added (which could hit the share limit).
fn share_changes(existing: &[String], raw: &str) -> (Vec<String>, Vec<String>) {
    let mut wanted: Vec<&str> = Vec::new();
    for name in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !wanted.iter().any(|w| w.eq_ignore_ascii_case(name)) {
            wanted.push(name);
        }
    }
    let to_remove = existing
        .iter()
        .filter(|old| !wanted.iter().any(|w| w.eq_ignore_ascii_case(old)))
        .cloned()
        .collect();
    let to_add = wanted
        .into_iter()
        .filter(|w| !existing.iter().any(|old| old.eq_ignore_ascii_case(w)))
        .map(ToOwned::to_owned)
        .collect();
    (to_remove, to_add)
}

/// Parsed action from a Bedrock `ObeliskList` `SimpleForm` submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BedrockListAction {
    SelectTarget(usize),
    PrevPage,
    NextPage,
    TogglePinMode,
    OpenManage,
    TogglePlateHologram,
    Ignored,
}

/// Parses a Bedrock `ObeliskList` form response cleanly.
///
/// Button order on the form: page targets, then optional Prev, optional Next,
/// optional Pin mode, optional Manage, optional plate hologram toggle.
pub(crate) fn parse_bedrock_list_action(
    response_data: Option<String>,
    targets_len: usize,
    has_prev_button: bool,
    has_next_button: bool,
    has_pin_button: bool,
    has_manage_button: bool,
    has_plate_hologram_button: bool,
) -> BedrockListAction {
    let FormResponse::Simple(idx) = FormResponse::parse(response_data) else {
        return BedrockListAction::Ignored;
    };
    let mut idx = idx as usize;
    if idx < targets_len {
        return BedrockListAction::SelectTarget(idx);
    }
    idx -= targets_len;
    if has_prev_button {
        if idx == 0 {
            return BedrockListAction::PrevPage;
        }
        idx -= 1;
    }
    if has_next_button {
        if idx == 0 {
            return BedrockListAction::NextPage;
        }
        idx -= 1;
    }
    if has_pin_button {
        if idx == 0 {
            return BedrockListAction::TogglePinMode;
        }
        idx -= 1;
    }
    if has_manage_button {
        if idx == 0 {
            return BedrockListAction::OpenManage;
        }
        idx -= 1;
    }
    if has_plate_hologram_button && idx == 0 {
        return BedrockListAction::TogglePlateHologram;
    }
    BedrockListAction::Ignored
}

/// Which optional controls a `ManageObelisk` form showed (permission dependent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockManageFields {
    /// Visibility dropdown.
    pub visibility: bool,
    /// Protection toggle.
    pub protection: bool,
    /// Shared players input.
    pub share: bool,
    /// Whether the dropdown offered the `Public` option.
    pub offered_public: bool,
}

/// Parsed fields from a Bedrock `ManageObelisk` `CustomForm` submission.
///
/// `None` means the control was not shown or was left blank, so nothing changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BedrockManageInput {
    pub new_name: Option<String>,
    pub visibility: Option<Visibility>,
    pub protected: Option<bool>,
    pub show_hologram: Option<bool>,
    pub shared_raw: Option<String>,
    pub icon_item: Option<String>,
    pub reset_icon: bool,
}

/// Parses a Bedrock `ManageObelisk` `CustomForm` response cleanly.
pub(crate) fn parse_bedrock_manage_form(
    response_data: Option<String>,
    fields: BedrockManageFields,
) -> Option<BedrockManageInput> {
    let FormResponse::Custom(values) = FormResponse::parse(response_data) else {
        return None;
    };
    // Values arrive in the order the controls were added.
    let mut values = values.into_iter();
    let non_blank = |v: Option<serde_json::Value>| {
        v.as_ref()
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };
    let new_name = non_blank(values.next());
    let visibility = if fields.visibility {
        let index = values.next().and_then(|v| v.as_u64());
        match (fields.offered_public, index) {
            (_, Some(0)) => Some(Visibility::Discoverable),
            (true, Some(1)) => Some(Visibility::Public),
            (true, Some(2)) | (false, Some(1)) => Some(Visibility::Private),
            _ => None,
        }
    } else {
        None
    };
    let protected = if fields.protection {
        values.next().and_then(|v| v.as_bool())
    } else {
        None
    };
    let show_hologram = values.next().and_then(|v| v.as_bool());
    let shared_raw = if fields.share {
        values
            .next()
            .and_then(|v| v.as_str().map(ToOwned::to_owned))
    } else {
        None
    };
    let icon_item = non_blank(values.next());
    let reset_icon = values.next().and_then(|v| v.as_bool()).unwrap_or(false);
    Some(BedrockManageInput {
        new_name,
        visibility,
        protected,
        show_hologram,
        shared_raw,
        icon_item,
        reset_icon,
    })
}

/// Applies a submitted `ManageObelisk` form, re-checking permissions at submit time.
async fn apply_bedrock_manage_input(
    runtime: &Arc<Runtime>,
    player: &Player,
    obelisk_id: Uuid,
    parsed: BedrockManageInput,
) {
    let player_uuid = Runtime::uuid_of(player);
    let is_manager = runtime.is_manager(player).await;
    let can_edit_vis = runtime.can_edit_visibility(player).await;
    let can_public = runtime.can_public_visibility(player).await;
    let can_edit_prot = runtime.can_edit_protection(player).await;
    let can_edit_share = runtime.can_edit_share(player).await;
    let share_benefits = runtime.effective_benefits_for(player).await;
    let bypass_share_limit = runtime.bypasses_share_limit(player).await;
    let icon = if parsed.reset_icon {
        default_obelisk_icon(runtime, obelisk_id)
    } else {
        parsed.icon_item.clone()
    };

    let fail = |err: &stonyobelisks_core::Error| {
        Runtime::send_player(
            player,
            &format!("&6[SO]&r &c{}", Runtime::format_error(err)),
        );
    };
    let mut added = Vec::new();
    let mut removed = Vec::new();

    let updated = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        let Some(current) = svc.get_obelisk(obelisk_id).cloned() else {
            return;
        };
        if !svc.can_edit(&current, player_uuid, is_manager) {
            Runtime::send_player(
                player,
                "&6[SO]&r &cOnly the obelisk owner or a manager can manage it.",
            );
            return;
        }
        let visibility = parsed
            .visibility
            .filter(|v| can_edit_vis && *v != current.visibility);
        if visibility == Some(Visibility::Public) && !can_public {
            Runtime::send_player(
                player,
                "&6[SO]&r &cYou do not have permission (requires stonyobelisks:visibility.public).",
            );
            return;
        }
        if let Some(ref name) = parsed.new_name
            && *name != current.name
            && let Err(err) = svc.rename_obelisk(obelisk_id, Some(player_uuid), is_manager, name)
        {
            fail(&err);
            return;
        }
        // Past this point a failure is reported but the remaining fields still apply, so the
        // nameplates below always match what was saved.
        if let Some(next) = visibility
            && let Err(err) = svc.set_visibility(obelisk_id, Some(player_uuid), is_manager, next)
        {
            fail(&err);
        }
        if let Some(next) = parsed.protected.filter(|_| can_edit_prot)
            && let Err(err) = svc.set_protected(obelisk_id, Some(player_uuid), is_manager, next)
        {
            fail(&err);
        }
        if let Some(next) = parsed.show_hologram
            && let Err(err) = svc.set_show_hologram(obelisk_id, Some(player_uuid), is_manager, next)
        {
            fail(&err);
        }
        if let Some(ref icon) = icon
            && !icon.eq_ignore_ascii_case(&current.icon_item)
            && let Err(err) = svc.set_icon(obelisk_id, Some(player_uuid), is_manager, icon)
        {
            fail(&err);
        }
        if let Some(ref raw) = parsed.shared_raw
            && can_edit_share
        {
            let (to_remove, to_add) = share_changes(&current.shared_with, raw);
            for name in to_remove {
                match svc.share_remove(obelisk_id, Some(player_uuid), is_manager, &name) {
                    Ok(true) => removed.push(name),
                    Ok(false) => {}
                    Err(err) => fail(&err),
                }
            }
            for name in to_add {
                match svc.share_add(
                    obelisk_id,
                    Some(player_uuid),
                    is_manager,
                    &name,
                    share_benefits.max_shared_per_obelisk,
                    bypass_share_limit,
                ) {
                    Ok(true) => added.push(name),
                    Ok(false) => {}
                    Err(err) => fail(&err),
                }
            }
        }
        svc.get_obelisk(obelisk_id).cloned()
    };

    let Some(ws) = updated else {
        return;
    };
    refresh_obelisk_nameplate(runtime, &ws).await;
    refresh_plates_targeting_obelisk(runtime, ws.id).await;
    Runtime::send_player(
        player,
        &format!("&6[SO]&r &aUpdated Obelisk &f{}&a.", ws.name),
    );
    if !added.is_empty() {
        Runtime::send_player(
            player,
            &format!("&6[SO]&r &aShared with: &f{}&a.", added.join(", ")),
        );
    }
    if !removed.is_empty() {
        Runtime::send_player(
            player,
            &format!("&6[SO]&r &eUnshared: &f{}&e.", removed.join(", ")),
        );
    }
}

/// Routes a `BedrockFormResponseEvent` back to the owning `BedrockSession`.
pub async fn handle_bedrock_form_response(
    runtime: &Arc<Runtime>,
    player: &Player,
    form_id: u32,
    response_data: Option<String>,
) {
    let session = {
        let Ok(mut forms) = runtime.bedrock_forms.lock() else {
            return;
        };
        forms.remove(&form_id)
    };
    let Some(session) = session else {
        return;
    };
    let player_uuid = Runtime::uuid_of(player);
    if session.player_uuid != player_uuid {
        return;
    }

    match session.kind {
        BedrockFormKind::ObeliskList {
            view,
            targets,
            has_prev_button,
            has_next_button,
            has_pin_button,
            has_manage_button,
            has_plate_hologram_button,
        } => match parse_bedrock_list_action(
            response_data,
            targets.len(),
            has_prev_button,
            has_next_button,
            has_pin_button,
            has_manage_button,
            has_plate_hologram_button,
        ) {
            BedrockListAction::PrevPage => {
                let page = view.page.saturating_sub(1);
                open_bedrock_obelisk_form(runtime, player, BedrockListView { page, ..view }).await;
            }
            BedrockListAction::NextPage => {
                let page = view.page + 1;
                open_bedrock_obelisk_form(runtime, player, BedrockListView { page, ..view }).await;
            }
            BedrockListAction::TogglePinMode => {
                let pin_mode = !view.pin_mode;
                open_bedrock_obelisk_form(runtime, player, BedrockListView { pin_mode, ..view })
                    .await;
            }
            BedrockListAction::SelectTarget(idx) => {
                let Some(&target_id) = targets.get(idx) else {
                    return;
                };
                if view.pin_mode {
                    let player_name = player.get_name();
                    let toggled = {
                        let Ok(mut svc) = runtime.service.lock() else {
                            return;
                        };
                        svc.toggle_pin(player_uuid, &player_name, target_id)
                    };
                    match toggled {
                        Ok(pinned) => {
                            let verb = if pinned { "Pinned" } else { "Unpinned" };
                            Runtime::send_actionbar(player, &format!("&e{verb} obelisk"));
                        }
                        Err(err) => Runtime::send_player(
                            player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        ),
                    }
                    open_bedrock_obelisk_form(runtime, player, view).await;
                    return;
                }
                if let Some(plate_id) = view.linking_plate {
                    let is_manager = runtime.is_manager(player).await;
                    let res = {
                        let Ok(mut svc) = runtime.service.lock() else {
                            return;
                        };
                        svc.link_link_plate(plate_id, target_id, Some(player_uuid), is_manager)
                            .map(|p| {
                                let target_name = svc
                                    .get_obelisk(target_id)
                                    .map(|w| w.name.clone())
                                    .unwrap_or_else(|| target_id.to_string());
                                (p, target_name)
                            })
                    };
                    match res {
                        Ok((p, target_name)) => {
                            refresh_link_plate_nameplate(runtime, &p).await;
                            Runtime::send_player(
                                player,
                                &format!("&6[SO]&r &aLinked &f{}&a -> &f{target_name}&a.", p.name),
                            );
                        }
                        Err(err) => Runtime::send_player(
                            player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        ),
                    }
                    return;
                }
                match runtime
                    .start_warp(
                        player,
                        target_id,
                        view.used_lodestar,
                        view.used_gilded_eye && runtime.activators_waive_xp(),
                    )
                    .await
                {
                    Ok(()) => {
                        if view.used_gilded_eye {
                            consume_one_matching_hand_item(player, "gilded_eye").await;
                        }
                    }
                    Err(err) => Runtime::send_player(
                        player,
                        &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                    ),
                }
            }
            BedrockListAction::OpenManage => {
                if let Some(src_id) = view.source_obelisk {
                    open_bedrock_manage_form(runtime, player, src_id).await;
                }
            }
            BedrockListAction::TogglePlateHologram => {
                if let Some(plate_id) = view.linking_plate {
                    let is_manager = runtime.is_manager(player).await;
                    let updated = {
                        let Ok(mut svc) = runtime.service.lock() else {
                            return;
                        };
                        let next = svc
                            .get_link_plate(plate_id)
                            .is_some_and(|p| !p.show_hologram);
                        svc.set_link_plate_show_hologram(
                            plate_id,
                            Some(player_uuid),
                            is_manager,
                            next,
                        )
                    };
                    match updated {
                        Ok(plate) => {
                            refresh_link_plate_nameplate(runtime, &plate).await;
                            let state = if plate.show_hologram {
                                "Shown"
                            } else {
                                "Hidden"
                            };
                            Runtime::send_player(
                                player,
                                &format!(
                                    "&6[SO]&r &eLink Plate &f{}&e hologram: &f{state}&e.",
                                    plate.name
                                ),
                            );
                            open_bedrock_obelisk_form(runtime, player, view).await;
                        }
                        Err(err) => Runtime::send_player(
                            player,
                            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                        ),
                    }
                }
            }
            BedrockListAction::Ignored => {}
        },
        BedrockFormKind::ManageObelisk { obelisk_id, fields } => {
            let Some(parsed) = parse_bedrock_manage_form(response_data, fields) else {
                return;
            };
            apply_bedrock_manage_input(runtime, player, obelisk_id, parsed).await;
        }
        BedrockFormKind::RecipeViewer { page } => {
            let FormResponse::Simple(idx) = FormResponse::parse(response_data) else {
                return;
            };
            let idx = idx as usize;
            let next = match page {
                RecipePage::Categories => match idx {
                    0 => Some(RecipePage::ObeliskVariants),
                    1 => Some(RecipePage::PlateVariants),
                    2 => Some(RecipePage::LodestarDetail),
                    3 => Some(RecipePage::GildedEyeDetail),
                    4 => Some(RecipePage::RecallShardDetail),
                    5 => Some(RecipePage::BoundPearlDetail),
                    _ => None,
                },
                RecipePage::ObeliskVariants => {
                    if idx < ObeliskVariant::ALL.len() {
                        Some(RecipePage::ObeliskDetail(idx))
                    } else if idx == ObeliskVariant::ALL.len() {
                        Some(RecipePage::Categories)
                    } else {
                        None
                    }
                }
                RecipePage::PlateVariants => {
                    if idx < LinkPlateVariant::ALL.len() {
                        Some(RecipePage::PlateDetail(idx))
                    } else if idx == LinkPlateVariant::ALL.len() {
                        Some(RecipePage::Categories)
                    } else {
                        None
                    }
                }
                RecipePage::ObeliskDetail(_) => (idx == 0).then_some(RecipePage::ObeliskVariants),
                RecipePage::PlateDetail(_) => (idx == 0).then_some(RecipePage::PlateVariants),
                RecipePage::LodestarDetail
                | RecipePage::GildedEyeDetail
                | RecipePage::RecallShardDetail
                | RecipePage::BoundPearlDetail => (idx == 0).then_some(RecipePage::Categories),
            };
            if let Some(next) = next {
                open_bedrock_recipes_page(runtime, player, next).await;
            }
        }
    }
}

/// Refreshes a single obelisk's floating TextDisplay nameplate in the world.
pub async fn refresh_obelisk_nameplate(runtime: &Arc<Runtime>, ws: &Obelisk) {
    let global_enabled = runtime
        .service
        .lock()
        .map(|s| s.config().general.display_nameplates)
        .unwrap_or(true);
    let Some(world) = monument::find_world(&runtime.server, &ws.pos.coord.world) else {
        return;
    };
    let np = monument::sync_nameplate(&world, ws, global_enabled && ws.show_hologram).await;
    if let Ok(mut svc) = runtime.service.lock() {
        let _ = svc.set_nameplate_uuid(ws.id, np);
    }
}

/// Refreshes a single Link Plate's floating TextDisplay nameplate in the world.
pub async fn refresh_link_plate_nameplate(runtime: &Arc<Runtime>, plate: &LinkPlate) {
    let (global_enabled, target_name) = runtime
        .service
        .lock()
        .map(|s| {
            let target = plate
                .target_obelisk
                .and_then(|id| s.get_obelisk(id).map(|w| w.name.clone()));
            (s.config().general.display_link_plate_nameplates, target)
        })
        .unwrap_or((true, None));
    let Some(world) = monument::find_world(&runtime.server, &plate.pos.coord.world) else {
        return;
    };
    let np = monument::sync_link_plate_nameplate(
        &world,
        plate,
        target_name.as_deref(),
        global_enabled && plate.show_hologram,
    )
    .await;
    if let Ok(mut svc) = runtime.service.lock() {
        let _ = svc.set_link_plate_nameplate_uuid(plate.id, np);
    }
}

/// Refreshes the floating holograms of all Link Plates currently linked to `obelisk_id`.
pub async fn refresh_plates_targeting_obelisk(runtime: &Arc<Runtime>, obelisk_id: Uuid) {
    let plates = runtime
        .service
        .lock()
        .map(|s| s.link_plates_targeting(obelisk_id))
        .unwrap_or_default();
    for plate in plates {
        refresh_link_plate_nameplate(runtime, &plate).await;
    }
}

/// Consumes 1 item from main or off hand if it matches `expected_kind` in PDC.
pub async fn consume_one_matching_hand_item(player: &Player, expected_kind: &str) {
    let inv = player.get_inventory();
    for is_main in [true, false] {
        let stack = if is_main {
            inv.get_main_hand()
        } else {
            inv.get_off_hand()
        };
        let Some(item) = stack else { continue };
        let Some(id) = crate::items::identify_item(&item).await else {
            continue;
        };
        if id.kind.pdc_kind() != expected_kind {
            continue;
        }
        let count = item.get_count().await;
        if count <= 1 {
            if is_main {
                inv.set_main_hand(None).await;
            } else {
                inv.set_off_hand(None).await;
            }
        } else {
            item.set_count(count - 1).await;
            if is_main {
                inv.set_main_hand(Some(item)).await;
            } else {
                inv.set_off_hand(Some(item)).await;
            }
        }
        return;
    }
}

async fn build_obelisk_gui_item(
    ws: &Obelisk,
    is_pinned: bool,
    show_coords: bool,
    xp_cost: u32,
    cross_dimension: bool,
    distance: Option<u32>,
    is_linking_plate: bool,
) -> ItemStack {
    let item = ItemStack::new(&ws.icon_item, 1);
    let pin_prefix = if is_pinned { "&e★ " } else { "" };
    let color = match ws.visibility {
        Visibility::Public => "&a",
        Visibility::Discoverable => "&b",
        Visibility::Private => "&d",
    };
    item.set_custom_name(Some(TextComponent::from_legacy_string_with_code(
        &format!("{pin_prefix}{color}&l{}", ws.name),
        '&',
    )))
    .await;
    if is_pinned {
        item.set_enchantment_glint_override(Some(true)).await;
    }

    let mut lore_lines = Vec::new();
    lore_lines.push(format!(
        "&7Dimension: &f{}",
        short_world_name(&ws.pos.coord.world)
    ));
    if show_coords {
        lore_lines.push(format!(
            "&7Location: &f{}, {}, {}",
            ws.pos.coord.x, ws.pos.coord.y, ws.pos.coord.z
        ));
    }
    if let Some(d) = distance {
        lore_lines.push(format!("&7Distance: &f{d} blocks"));
    } else if cross_dimension {
        lore_lines.push("&7Distance: &eCross-dimension".to_owned());
    }
    lore_lines.push(format!(
        "&7Visibility: &f{} &8| &7Owner: &f{}",
        ws.visibility.label(),
        ws.owner_name
    ));
    if is_linking_plate {
        lore_lines.push("&dLeft-click to link Link Plate here".to_owned());
    } else {
        if xp_cost > 0 {
            lore_lines.push(format!("&7Cost: &a{xp_cost} XP level(s)"));
        } else {
            lore_lines.push("&7Cost: &aFree".to_owned());
        }
        lore_lines.push("&eLeft-click to warp &8| &7Right-click to pin".to_owned());
    }

    let components: Vec<TextComponent> = lore_lines
        .iter()
        .map(|l| TextComponent::from_legacy_string_with_code(l, '&'))
        .collect();
    item.set_lore(components).await;
    item
}

async fn build_button(material: &str, title: &str, lore: &[&str]) -> ItemStack {
    let item = ItemStack::new(material, 1);
    item.set_custom_name(Some(TextComponent::from_legacy_string_with_code(
        title, '&',
    )))
    .await;
    if !lore.is_empty() {
        let components: Vec<TextComponent> = lore
            .iter()
            .map(|l| TextComponent::from_legacy_string_with_code(l, '&'))
            .collect();
        item.set_lore(components).await;
    }
    item
}

/// Short human-friendly dimension label.
#[must_use]
pub fn short_world_name(world: &str) -> &str {
    match world {
        "minecraft:overworld" | "world" => "Overworld",
        "minecraft:the_nether" | "world_nether" => "The Nether",
        "minecraft:the_end" | "world_the_end" => "The End",
        other => other.strip_prefix("minecraft:").unwrap_or(other),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BedrockListAction, BedrockManageFields, BedrockManageInput, FormResponse,
        parse_bedrock_list_action, parse_bedrock_manage_form, pretty_item, recipe_grid_text,
        share_changes,
    };
    use stonyobelisks_core::Visibility;

    #[test]
    fn pretty_item_humanizes_registry_keys() {
        assert_eq!(
            pretty_item("minecraft:chiseled_stone_bricks"),
            "Chiseled Stone Bricks"
        );
        assert_eq!(pretty_item("minecraft:ender_pearl"), "Ender Pearl");
        assert_eq!(pretty_item("stone_bricks"), "Stone Bricks");
        assert_eq!(pretty_item("minecraft:obsidian"), "Obsidian");
    }

    #[test]
    fn recipe_grid_text_renders_rows_and_yield() {
        let grid: [Option<&str>; 9] = [
            None,
            Some("minecraft:chiseled_stone_bricks"),
            None,
            Some("minecraft:stone_bricks"),
            Some("minecraft:ender_pearl"),
            Some("minecraft:stone_bricks"),
            Some("minecraft:obsidian"),
            Some("minecraft:lodestone"),
            Some("minecraft:obsidian"),
        ];
        let text = recipe_grid_text(&grid, 1);
        assert!(text.contains("Top:    - | Chiseled Stone Bricks | -"));
        assert!(text.contains("Middle: Stone Bricks | Ender Pearl | Stone Bricks"));
        assert!(text.contains("Bottom: Obsidian | Lodestone | Obsidian"));
        assert!(text.contains("Yields: 1"));
    }

    #[test]
    fn bedrock_list_action_handles_targets_nav_manage_and_plate_hologram() {
        // targets=3, prev+next+manage all present: buttons are [t0,t1,t2,Prev,Next,Manage]
        assert_eq!(
            parse_bedrock_list_action(Some("1".to_owned()), 3, true, true, false, true, false),
            BedrockListAction::SelectTarget(1)
        );
        assert_eq!(
            parse_bedrock_list_action(Some("3".to_owned()), 3, true, true, false, true, false),
            BedrockListAction::PrevPage
        );
        assert_eq!(
            parse_bedrock_list_action(Some("4".to_owned()), 3, true, true, false, true, false),
            BedrockListAction::NextPage
        );
        assert_eq!(
            parse_bedrock_list_action(Some("5".to_owned()), 3, true, true, false, true, false),
            BedrockListAction::OpenManage
        );
        assert_eq!(
            parse_bedrock_list_action(Some("6".to_owned()), 3, true, true, false, true, false),
            BedrockListAction::Ignored
        );
        // no prev on first page: [t0,t1,t2,Next,Manage]
        assert_eq!(
            parse_bedrock_list_action(Some("3".to_owned()), 3, false, true, false, true, false),
            BedrockListAction::NextPage
        );
        assert_eq!(
            parse_bedrock_list_action(Some("4".to_owned()), 3, false, true, false, true, false),
            BedrockListAction::OpenManage
        );
        // plate hologram after manage: [t0,t1,t2,Manage,Hologram]
        assert_eq!(
            parse_bedrock_list_action(Some("4".to_owned()), 3, false, false, false, true, true),
            BedrockListAction::TogglePlateHologram
        );
        assert_eq!(
            parse_bedrock_list_action(Some("5".to_owned()), 3, false, false, false, true, true),
            BedrockListAction::Ignored
        );
        assert_eq!(
            parse_bedrock_list_action(None, 3, true, true, false, true, false),
            BedrockListAction::Ignored
        );
    }

    #[test]
    fn bedrock_manage_form_parses_all_fields_including_custom_icon() {
        let all = BedrockManageFields {
            visibility: true,
            protection: true,
            share: true,
            offered_public: true,
        };
        let json = r#"["Starfall Spire", 1, false, true, "Alice, Bob", "minecraft:beacon", false]"#;
        assert_eq!(
            parse_bedrock_manage_form(Some(json.to_owned()), all),
            Some(BedrockManageInput {
                new_name: Some("Starfall Spire".to_owned()),
                visibility: Some(Visibility::Public),
                protected: Some(false),
                show_hologram: Some(true),
                shared_raw: Some("Alice, Bob".to_owned()),
                icon_item: Some("minecraft:beacon".to_owned()),
                reset_icon: false,
            })
        );

        let private_only = BedrockManageFields {
            offered_public: false,
            ..all
        };
        let restricted = r#"["", 1, true, false, "", "", true]"#;
        assert_eq!(
            parse_bedrock_manage_form(Some(restricted.to_owned()), private_only),
            Some(BedrockManageInput {
                new_name: None,
                visibility: Some(Visibility::Private),
                protected: Some(true),
                show_hologram: Some(false),
                shared_raw: Some(String::new()),
                icon_item: None,
                reset_icon: true,
            })
        );
    }

    #[test]
    fn bedrock_manage_form_skips_controls_that_were_not_shown() {
        let none = BedrockManageFields {
            visibility: false,
            protection: false,
            share: false,
            offered_public: false,
        };
        let json = r#"["Spire", false, "beacon", false]"#;
        assert_eq!(
            parse_bedrock_manage_form(Some(json.to_owned()), none),
            Some(BedrockManageInput {
                new_name: Some("Spire".to_owned()),
                visibility: None,
                protected: None,
                show_hologram: Some(false),
                shared_raw: None,
                icon_item: Some("beacon".to_owned()),
                reset_icon: false,
            })
        );
    }

    #[test]
    fn bedrock_list_action_handles_pin_mode_button() {
        // [t0,t1,Next,Pin,Manage]
        for (response, expected) in [
            ("2", BedrockListAction::NextPage),
            ("3", BedrockListAction::TogglePinMode),
            ("4", BedrockListAction::OpenManage),
        ] {
            assert_eq!(
                parse_bedrock_list_action(
                    Some(response.to_owned()),
                    2,
                    false,
                    true,
                    true,
                    true,
                    false
                ),
                expected
            );
        }
    }

    #[test]
    fn share_changes_only_touches_edited_entries() {
        let existing = vec!["Alice".to_owned(), "Bob".to_owned()];
        assert_eq!(
            share_changes(&existing, "alice, Bob"),
            (Vec::new(), Vec::new())
        );
        assert_eq!(
            share_changes(&existing, "Bob, Carol, carol, "),
            (vec!["Alice".to_owned()], vec!["Carol".to_owned()])
        );
    }

    #[test]
    fn bedrock_recipe_viewer_parses_simple_and_closed_responses() {
        assert!(matches!(
            FormResponse::parse(Some("0".to_owned())),
            FormResponse::Simple(0)
        ));
        assert!(matches!(FormResponse::parse(None), FormResponse::Closed));
    }
}
