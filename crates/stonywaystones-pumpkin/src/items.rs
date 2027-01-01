//! Craftable Obelisk monuments, Lodestar/Gilded Eye/Recall Shard/Bound Pearl, Link Plates, PDC tags, and recipes.

use pumpkin_plugin_api::TextComponent;
use pumpkin_plugin_api::common::{NbtTag, NbtTree};
use pumpkin_plugin_api::item_stack::ItemStack;
use pumpkin_plugin_api::persistent_data::string_tree;
use pumpkin_plugin_api::recipe::{Ingredient, RecipeCategory, RecipeManager, ShapedRecipeBuilder};
use stonywaystones_core::config::RecipesConfig;
use stonywaystones_core::{TravelItemKind, WarpPlateVariant, WaystoneVariant};
use tracing::{info, warn};
use uuid::Uuid;

/// PDC namespace shared across all StonyWaystones custom items.
pub const PDC_NAMESPACE: &str = "stonywaystones";
/// PDC key identifying the item kind (`waystone`, `warp_stone`, `warp_scroll`, etc.).
pub const PDC_KEY_KIND: &str = "kind";
/// PDC key storing the `WaystoneVariant` key for waystone items.
pub const PDC_KEY_VARIANT: &str = "variant";
/// PDC key storing the target Waystone UUID for Bound Pearls.
pub const PDC_KEY_BOUND_ID: &str = "bound_id";
/// PDC key storing the cached target Waystone name for Bound Pearls.
pub const PDC_KEY_BOUND_NAME: &str = "bound_name";

/// Parsed custom StonyWaystones metadata extracted from an `ItemStack`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedItem {
    /// Kind of travel or monument item.
    pub kind: TravelItemKind,
    /// Bound target Waystone UUID (for `BoundScroll`).
    pub bound_id: Option<Uuid>,
    /// Bound target Waystone name (for `BoundScroll`).
    pub bound_name: Option<String>,
    /// Optional Anvil custom name when different from the default item title.
    pub custom_name: Option<String>,
}

fn read_pdc_string(tree: Option<NbtTree>) -> Option<String> {
    let tree = tree?;
    match tree.tags.get(tree.root as usize)? {
        NbtTag::StringTag(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn legacy(s: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(s, '&')
}

/// Builds a properly tagged, named, and lore-annotated `ItemStack` for any `TravelItemKind`.
pub async fn build_item(kind: TravelItemKind, count: u8) -> ItemStack {
    let count = count.max(1);
    match kind {
        TravelItemKind::Waystone(variant) => {
            let item = ItemStack::new(variant.item_material(), count);
            item.set_custom_name(Some(legacy(&format!("&b{}", variant.display_name()))))
                .await;
            item.set_lore(vec![
                legacy("&7Place on any block to build a 2-block Obelisk."),
                legacy("&7Tip: Rename in an Anvil before placing to set its name."),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_VARIANT.to_owned(),
                string_tree(variant.key()),
            )
            .await;
            item
        }
        TravelItemKind::WarpStone => {
            let item = ItemStack::new("minecraft:compass", count);
            item.set_custom_name(Some(legacy("&dLodestar"))).await;
            item.set_lore(vec![
                legacy("&7Right-click anywhere to open your Obelisks."),
                legacy("&7Reusable — recharges on a cooldown after warping."),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item
        }
        TravelItemKind::WarpScroll => {
            let item = ItemStack::new("minecraft:ender_eye", count);
            item.set_custom_name(Some(legacy("&eGilded Eye"))).await;
            item.set_lore(vec![
                legacy("&7Right-click to warp to any Obelisk at zero XP cost."),
                legacy("&7Consumed upon teleportation."),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item
        }
        TravelItemKind::ReturnScroll => {
            let item = ItemStack::new("minecraft:amethyst_shard", count);
            item.set_custom_name(Some(legacy("&aRecall Shard"))).await;
            item.set_lore(vec![
                legacy("&7Right-click to warp directly back to your last used Obelisk."),
                legacy("&7Zero XP cost — consumed on use."),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item
        }
        TravelItemKind::BoundScroll => {
            let item = ItemStack::new("minecraft:ender_pearl", count);
            item.set_custom_name(Some(legacy("&bBound Pearl &7(Unbound)")))
                .await;
            item.set_lore(vec![
                legacy("&7Sneak + right-click an Obelisk to bind this pearl."),
                legacy("&7Right-click anywhere once bound to warp there."),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item
        }
        TravelItemKind::WarpPlate(variant) => {
            let item = ItemStack::new(variant.item_material(), count);
            item.set_custom_name(Some(legacy(&format!("&d{}", variant.display_name()))))
                .await;
            item.set_lore(vec![
                legacy("&7Place on the ground, then sneak + right-click to link"),
                legacy("&7it to any Obelisk. Step on it to warp automatically!"),
                legacy("&8StonyWaystones"),
            ])
            .await;
            item.set_enchantment_glint_override(Some(true)).await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_KIND.to_owned(),
                string_tree(kind.pdc_kind()),
            )
            .await;
            item.set_custom_data(
                PDC_NAMESPACE.to_owned(),
                PDC_KEY_VARIANT.to_owned(),
                string_tree(variant.key()),
            )
            .await;
            item
        }
    }
}

/// Builds a named Waystone drop item when a placed Waystone is broken cleanly.
pub async fn build_named_waystone_drop(variant: WaystoneVariant, name: &str) -> ItemStack {
    let item = build_item(TravelItemKind::Waystone(variant), 1).await;
    item.set_custom_name(Some(TextComponent::text(name))).await;
    item
}

/// Binds a `Bound Pearl` item in place to a destination Obelisk.
pub async fn bind_scroll_item(item: &ItemStack, target_id: Uuid, target_name: &str) {
    item.set_custom_data(
        PDC_NAMESPACE.to_owned(),
        PDC_KEY_BOUND_ID.to_owned(),
        string_tree(&target_id.to_string()),
    )
    .await;
    item.set_custom_data(
        PDC_NAMESPACE.to_owned(),
        PDC_KEY_BOUND_NAME.to_owned(),
        string_tree(target_name),
    )
    .await;
    item.set_custom_name(Some(legacy(&format!("&bBound Pearl &7({target_name})"))))
        .await;
    item.set_lore(vec![
        legacy(&format!("&7Bound to: &f{target_name}")),
        legacy("&7Right-click anywhere to warp directly (0 XP)."),
        legacy("&8StonyWaystones"),
    ])
    .await;
}

/// Inspects an `ItemStack` to determine whether it is a StonyWaystones item.
pub async fn identify_item(item: &ItemStack) -> Option<IdentifiedItem> {
    let kind_raw = read_pdc_string(
        item.get_custom_data(PDC_NAMESPACE.to_owned(), PDC_KEY_KIND.to_owned())
            .await,
    )?;
    let kind = match kind_raw.as_str() {
        "waystone" => {
            let var_raw = read_pdc_string(
                item.get_custom_data(PDC_NAMESPACE.to_owned(), PDC_KEY_VARIANT.to_owned())
                    .await,
            )
            .unwrap_or_else(|| "stone_brick".to_owned());
            let variant = var_raw
                .parse::<WaystoneVariant>()
                .unwrap_or(WaystoneVariant::StoneBrick);
            TravelItemKind::Waystone(variant)
        }
        "warp_stone" => TravelItemKind::WarpStone,
        "warp_scroll" => TravelItemKind::WarpScroll,
        "return_scroll" => TravelItemKind::ReturnScroll,
        "bound_scroll" => TravelItemKind::BoundScroll,
        "warp_plate" => {
            let var_raw = read_pdc_string(
                item.get_custom_data(PDC_NAMESPACE.to_owned(), PDC_KEY_VARIANT.to_owned())
                    .await,
            )
            .unwrap_or_else(|| "blackstone".to_owned());
            let variant = var_raw
                .parse::<WarpPlateVariant>()
                .unwrap_or(WarpPlateVariant::Blackstone);
            TravelItemKind::WarpPlate(variant)
        }
        _ => return None,
    };

    let bound_id = read_pdc_string(
        item.get_custom_data(PDC_NAMESPACE.to_owned(), PDC_KEY_BOUND_ID.to_owned())
            .await,
    )
    .and_then(|s| Uuid::parse_str(&s).ok());
    let bound_name = read_pdc_string(
        item.get_custom_data(PDC_NAMESPACE.to_owned(), PDC_KEY_BOUND_NAME.to_owned())
            .await,
    );

    let custom_name = item.get_custom_name().await.and_then(|comp| {
        let plain = comp.get_text().trim().to_owned();
        if plain.is_empty() {
            return None;
        }
        if let TravelItemKind::Waystone(v) = kind
            && plain.eq_ignore_ascii_case(v.display_name())
        {
            return None;
        }
        if let TravelItemKind::WarpPlate(v) = kind
            && (plain.eq_ignore_ascii_case(v.display_name())
                || plain.eq_ignore_ascii_case("Link Plate")
                || plain.eq_ignore_ascii_case("Warp Plate"))
        {
            return None;
        }
        Some(plain)
    });

    Some(IdentifiedItem {
        kind,
        bound_id,
        bound_name,
        custom_name,
    })
}

/// Registers all enabled clean-room crafting recipes with Pumpkin's `RecipeManager`.
pub async fn register_recipes(recipes: &RecipeManager, cfg: &RecipesConfig) {
    let mut registered = 0usize;

    if cfg.enable_waystone_recipes {
        for variant in WaystoneVariant::ALL {
            let output = build_item(TravelItemKind::Waystone(variant), 1).await;
            let recipe_id = format!("stonywaystones:waystone_{}", variant.key());
            let builder = ShapedRecipeBuilder::new(&recipe_id, output)
                .shape([" T ", "BPB", "OLO"])
                .key('T', Ingredient::item(variant.item_material()))
                .key('B', Ingredient::item(variant.base_block()))
                .key('P', Ingredient::item("minecraft:ender_pearl"))
                .key('O', Ingredient::item("minecraft:obsidian"))
                .key('L', Ingredient::item("minecraft:lodestone"))
                .category(RecipeCategory::Building)
                .group("stonywaystones:waystones")
                .show_notification(true);
            match recipes.register_shaped_recipe(builder).await {
                Ok(()) => registered += 1,
                Err(err) => warn!(%recipe_id, ?err, "failed to register obelisk recipe"),
            }
        }
    }

    if cfg.enable_warp_stone {
        let output = build_item(TravelItemKind::WarpStone, 1).await;
        let builder = ShapedRecipeBuilder::new("stonywaystones:warp_stone", output)
            .shape(["GEG", "ACA", "GOG"])
            .key('G', Ingredient::item("minecraft:gold_ingot"))
            .key('E', Ingredient::item("minecraft:ender_eye"))
            .key('A', Ingredient::item("minecraft:amethyst_shard"))
            .key('C', Ingredient::item("minecraft:compass"))
            .key('O', Ingredient::item("minecraft:obsidian"))
            .category(RecipeCategory::Misc)
            .show_notification(true);
        match recipes.register_shaped_recipe(builder).await {
            Ok(()) => registered += 1,
            Err(err) => warn!(?err, "failed to register lodestar recipe"),
        }
    }

    if cfg.enable_scrolls {
        let gilded_eye = build_item(TravelItemKind::WarpScroll, 1).await;
        let builder = ShapedRecipeBuilder::new("stonywaystones:warp_scroll", gilded_eye)
            .shape(["LGL", "GEG", "LGL"])
            .key('L', Ingredient::item("minecraft:lapis_lazuli"))
            .key('G', Ingredient::item("minecraft:gold_ingot"))
            .key('E', Ingredient::item("minecraft:ender_eye"))
            .category(RecipeCategory::Misc)
            .group("stonywaystones:scrolls")
            .show_notification(true);
        match recipes.register_shaped_recipe(builder).await {
            Ok(()) => registered += 1,
            Err(err) => warn!(?err, "failed to register gilded eye recipe"),
        }

        let recall_shard = build_item(TravelItemKind::ReturnScroll, 2).await;
        let builder = ShapedRecipeBuilder::new("stonywaystones:return_scroll", recall_shard)
            .shape([" A ", "APA", " A "])
            .key('A', Ingredient::item("minecraft:amethyst_shard"))
            .key('P', Ingredient::item("minecraft:ender_pearl"))
            .category(RecipeCategory::Misc)
            .group("stonywaystones:scrolls")
            .show_notification(true);
        match recipes.register_shaped_recipe(builder).await {
            Ok(()) => registered += 1,
            Err(err) => warn!(?err, "failed to register recall shard recipe"),
        }

        let bound_pearl = build_item(TravelItemKind::BoundScroll, 2).await;
        let builder = ShapedRecipeBuilder::new("stonywaystones:bound_scroll", bound_pearl)
            .shape([" C ", "CPC", " C "])
            .key('C', Ingredient::item("minecraft:copper_ingot"))
            .key('P', Ingredient::item("minecraft:ender_pearl"))
            .category(RecipeCategory::Misc)
            .group("stonywaystones:scrolls")
            .show_notification(true);
        match recipes.register_shaped_recipe(builder).await {
            Ok(()) => registered += 1,
            Err(err) => warn!(?err, "failed to register bound pearl recipe"),
        }
    }

    if cfg.enable_warp_plates {
        for variant in WarpPlateVariant::ALL {
            let plate = build_item(TravelItemKind::WarpPlate(variant), 1).await;
            let recipe_id = format!("stonywaystones:warp_plate_{}", variant.key());
            let builder = ShapedRecipeBuilder::new(&recipe_id, plate)
                .shape([" E ", "RPR"])
                .key('E', Ingredient::item("minecraft:ender_pearl"))
                .key('R', Ingredient::item("minecraft:redstone"))
                .key('P', Ingredient::item(variant.item_material()))
                .category(RecipeCategory::Redstone)
                .group("stonywaystones:warp_plates")
                .show_notification(true);
            match recipes.register_shaped_recipe(builder).await {
                Ok(()) => registered += 1,
                Err(err) => warn!(%recipe_id, ?err, "failed to register link plate recipe"),
            }
        }
    }

    info!(registered, "registered StonyWaystones crafting recipes");
}
