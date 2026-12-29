//! Clean-room crafting recipe signature matching.
//!
//! PumpkinMC `0.3.1+26.4.1-26.70` strips `DataComponent`s (including custom names, lore,
//! enchantment glint, and PDC tags) when registering custom plugin recipes via
//! `OwnedRecipeResult { item_id, count }`. This module matches the exact ingredient delta
//! removed from a player's inventory while using a Crafting Table so the adapter can upgrade
//! freshly crafted plain output items into their full StonyWaystones items with zero false
//! positives against vanilla recipes.

use std::collections::HashMap;

use crate::config::RecipesConfig;
use crate::model::{TravelItemKind, WarpPlateVariant, WaystoneVariant};

/// A matched StonyWaystones crafting recipe and its exact per-craft ingredient costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftedRecipeSpec {
    /// Custom travel or monument item to produce.
    pub kind: TravelItemKind,
    /// Fully qualified vanilla base item ID emitted by Pumpkin's recipe manager.
    pub base_item_id: &'static str,
    /// Number of items produced per single craft action.
    pub yield_count: u8,
    /// Exact `(qualified_item_id, count)` consumed per single craft action.
    pub ingredients: Vec<(&'static str, u32)>,
}

/// Ensures an item registry key carries the `minecraft:` namespace.
#[must_use]
pub fn qualify_item_id(id: &str) -> String {
    let trimmed = id.trim().to_ascii_lowercase();
    if trimmed.contains(':') {
        trimmed
    } else {
        format!("minecraft:{trimmed}")
    }
}

/// Returns `true` if `output_item_id` is one of the vanilla base items produced by any
/// StonyWaystones recipe.
#[must_use]
pub fn is_candidate_output(output_item_id: &str) -> bool {
    let out = qualify_item_id(output_item_id);
    matches!(out.as_str(), "minecraft:amethyst_shard" | "minecraft:paper")
        || WaystoneVariant::ALL
            .iter()
            .any(|v| v.item_material() == out)
        || WarpPlateVariant::ALL
            .iter()
            .any(|v| v.item_material() == out)
}

fn has_all(missing: &HashMap<String, u32>, reqs: &[(&str, u32)]) -> bool {
    reqs.iter()
        .all(|(id, need)| missing.get(*id).copied().unwrap_or(0) >= *need)
}

/// Matches a `CraftItemEvent` base output ID plus the plain ingredients missing from the
/// player's inventory (moved into the Crafting Table grid) against all enabled StonyWaystones
/// crafting recipes.
///
/// Returns `None` for vanilla recipes (such as vanilla Lodestone, vanilla Paper from Sugar Cane,
/// or vanilla Polished Blackstone Pressure Plate).
#[must_use]
pub fn match_crafted_recipe(
    output_item_id: &str,
    missing_from_inventory: &HashMap<String, u32>,
    cfg: &RecipesConfig,
) -> Option<CraftedRecipeSpec> {
    let out = qualify_item_id(output_item_id);
    match out.as_str() {
        "minecraft:amethyst_shard" if cfg.enable_warp_stone => {
            let reqs = [
                ("minecraft:amethyst_shard", 3),
                ("minecraft:ender_eye", 1),
                ("minecraft:diamond", 1),
            ];
            if has_all(missing_from_inventory, &reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::WarpStone,
                    base_item_id: "minecraft:amethyst_shard",
                    yield_count: 1,
                    ingredients: reqs.to_vec(),
                });
            }
            None
        }
        out if cfg.enable_waystone_recipes
            && WaystoneVariant::ALL
                .iter()
                .any(|v| v.item_material() == out) =>
        {
            let variant = WaystoneVariant::ALL
                .into_iter()
                .find(|v| v.item_material() == out)?;
            let reqs = [
                ("minecraft:amethyst_shard", 1),
                ("minecraft:ender_eye", 2),
                ("minecraft:lodestone", 1),
                (variant.craft_ingredient(), 3),
            ];
            if has_all(missing_from_inventory, &reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::Waystone(variant),
                    base_item_id: variant.item_material(),
                    yield_count: 1,
                    ingredients: reqs.to_vec(),
                });
            }
            None
        }
        "minecraft:paper" if cfg.enable_scrolls => {
            // All three scroll recipes have disjoint signature ingredients:
            // Warp Scroll (gold_nugget + amethyst_shard), Bound Scroll (lapis_lazuli + amethyst_shard),
            // Return Scroll (compass).
            let warp_reqs = [
                ("minecraft:gold_nugget", 2),
                ("minecraft:amethyst_shard", 1),
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
            ];
            if has_all(missing_from_inventory, &warp_reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::WarpScroll,
                    base_item_id: "minecraft:paper",
                    yield_count: 3,
                    ingredients: warp_reqs.to_vec(),
                });
            }
            let bound_reqs = [
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
                ("minecraft:amethyst_shard", 1),
                ("minecraft:lapis_lazuli", 1),
            ];
            if has_all(missing_from_inventory, &bound_reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::BoundScroll,
                    base_item_id: "minecraft:paper",
                    yield_count: 3,
                    ingredients: bound_reqs.to_vec(),
                });
            }
            let return_reqs = [
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
                ("minecraft:compass", 1),
            ];
            if has_all(missing_from_inventory, &return_reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::ReturnScroll,
                    base_item_id: "minecraft:paper",
                    yield_count: 3,
                    ingredients: return_reqs.to_vec(),
                });
            }
            None
        }
        out if cfg.enable_warp_plates
            && WarpPlateVariant::ALL
                .iter()
                .any(|v| v.item_material() == out) =>
        {
            let variant = WarpPlateVariant::ALL
                .into_iter()
                .find(|v| v.item_material() == out)?;
            let reqs = [
                ("minecraft:amethyst_shard", 1),
                ("minecraft:ender_pearl", 1),
                (variant.craft_ingredient(), 5),
            ];
            if has_all(missing_from_inventory, &reqs) {
                return Some(CraftedRecipeSpec {
                    kind: TravelItemKind::WarpPlate(variant),
                    base_item_id: variant.item_material(),
                    yield_count: 1,
                    ingredients: reqs.to_vec(),
                });
            }
            None
        }
        _ => None,
    }
}

/// Computes `baseline - current` (keeping only positive deltas).
#[must_use]
pub fn compute_missing_items(
    baseline: &HashMap<String, u32>,
    current: &HashMap<String, u32>,
) -> HashMap<String, u32> {
    let mut missing = HashMap::new();
    for (id, &base_count) in baseline {
        let now = current.get(id).copied().unwrap_or(0);
        if base_count > now {
            missing.insert(id.clone(), base_count - now);
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(items: &[(&str, u32)]) -> HashMap<String, u32> {
        items.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn matches_all_12_waystone_variants() {
        let cfg = RecipesConfig::default();
        for variant in WaystoneVariant::ALL {
            assert!(
                is_candidate_output(variant.item_material()),
                "missing candidate output for {variant:?}: {}",
                variant.item_material()
            );
            let missing = delta(&[
                ("minecraft:amethyst_shard", 1),
                ("minecraft:ender_eye", 2),
                ("minecraft:lodestone", 1),
                (variant.craft_ingredient(), 3),
            ]);
            let spec = match_crafted_recipe(variant.item_material(), &missing, &cfg)
                .unwrap_or_else(|| panic!("variant recipe should match for {variant:?}"));
            assert_eq!(spec.kind, TravelItemKind::Waystone(variant));
            assert_eq!(spec.base_item_id, variant.item_material());
            assert_eq!(spec.yield_count, 1);
            // Wrong output item ID must never match another variant.
            if variant != WaystoneVariant::Andesite {
                assert!(match_crafted_recipe("lodestone", &missing, &cfg).is_none());
            }
        }
    }

    #[test]
    fn matches_warp_stone_scrolls_and_warp_plate() {
        let cfg = RecipesConfig::default();

        let ws = match_crafted_recipe(
            "minecraft:amethyst_shard",
            &delta(&[
                ("minecraft:amethyst_shard", 3),
                ("minecraft:ender_eye", 1),
                ("minecraft:diamond", 1),
            ]),
            &cfg,
        )
        .expect("warp stone");
        assert_eq!(ws.kind, TravelItemKind::WarpStone);
        assert_eq!(ws.yield_count, 1);

        let wscroll = match_crafted_recipe(
            "paper",
            &delta(&[
                ("minecraft:gold_nugget", 2),
                ("minecraft:amethyst_shard", 1),
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
            ]),
            &cfg,
        )
        .expect("warp scroll");
        assert_eq!(wscroll.kind, TravelItemKind::WarpScroll);
        assert_eq!(wscroll.yield_count, 3);

        let rscroll = match_crafted_recipe(
            "paper",
            &delta(&[
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
                ("minecraft:compass", 1),
            ]),
            &cfg,
        )
        .expect("return scroll");
        assert_eq!(rscroll.kind, TravelItemKind::ReturnScroll);
        assert_eq!(rscroll.yield_count, 3);

        let bscroll = match_crafted_recipe(
            "paper",
            &delta(&[
                ("minecraft:paper", 3),
                ("minecraft:ender_pearl", 1),
                ("minecraft:amethyst_shard", 1),
                ("minecraft:lapis_lazuli", 1),
            ]),
            &cfg,
        )
        .expect("bound scroll");
        assert_eq!(bscroll.kind, TravelItemKind::BoundScroll);
        assert_eq!(bscroll.yield_count, 3);

        let plate = match_crafted_recipe(
            "polished_blackstone_pressure_plate",
            &delta(&[
                ("minecraft:amethyst_shard", 1),
                ("minecraft:ender_pearl", 1),
                ("minecraft:polished_blackstone", 5),
            ]),
            &cfg,
        )
        .expect("warp plate");
        assert_eq!(
            plate.kind,
            TravelItemKind::WarpPlate(WarpPlateVariant::Blackstone)
        );
        assert_eq!(plate.yield_count, 1);
    }

    #[test]
    fn matches_all_8_warp_plate_variants() {
        let cfg = RecipesConfig::default();
        for variant in WarpPlateVariant::ALL {
            assert!(
                is_candidate_output(variant.item_material()),
                "missing candidate output for {variant:?}: {}",
                variant.item_material()
            );
            let missing = delta(&[
                ("minecraft:amethyst_shard", 1),
                ("minecraft:ender_pearl", 1),
                (variant.craft_ingredient(), 5),
            ]);
            let spec = match_crafted_recipe(variant.item_material(), &missing, &cfg)
                .unwrap_or_else(|| panic!("warp plate recipe should match for {variant:?}"));
            assert_eq!(spec.kind, TravelItemKind::WarpPlate(variant));
            assert_eq!(spec.base_item_id, variant.item_material());
            assert_eq!(spec.yield_count, 1);

            // Vanilla 2-block pressure plate craft must NEVER match.
            assert!(
                match_crafted_recipe(
                    variant.item_material(),
                    &delta(&[(variant.craft_ingredient(), 2)]),
                    &cfg
                )
                .is_none()
            );

            // Wrong output item ID must never match another variant.
            if variant != WarpPlateVariant::Blackstone {
                assert!(
                    match_crafted_recipe("polished_blackstone_pressure_plate", &missing, &cfg)
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn rejects_vanilla_recipes() {
        let cfg = RecipesConfig::default();
        // Vanilla lodestone
        assert!(
            match_crafted_recipe(
                "lodestone",
                &delta(&[
                    ("minecraft:chiseled_stone_bricks", 8),
                    ("minecraft:iron_ingot", 1),
                ]),
                &cfg
            )
            .is_none()
        );
        // Vanilla chiseled_stone_bricks (2x stone_brick_slab)
        assert!(
            match_crafted_recipe(
                "chiseled_stone_bricks",
                &delta(&[("minecraft:stone_brick_slab", 2)]),
                &cfg
            )
            .is_none()
        );
        // Vanilla mossy_stone_bricks (stone_bricks + vine / moss_block)
        assert!(
            match_crafted_recipe(
                "mossy_stone_bricks",
                &delta(&[("minecraft:stone_bricks", 1), ("minecraft:vine", 1)]),
                &cfg
            )
            .is_none()
        );
        // Vanilla dark_prismarine (8x prismarine_shard + ink_sac)
        assert!(
            match_crafted_recipe(
                "dark_prismarine",
                &delta(&[("minecraft:prismarine_shard", 8), ("minecraft:ink_sac", 1)]),
                &cfg
            )
            .is_none()
        );
        // Vanilla waxed_chiseled_copper (2x waxed_cut_copper_slab)
        assert!(
            match_crafted_recipe(
                "waxed_chiseled_copper",
                &delta(&[("minecraft:waxed_cut_copper_slab", 2)]),
                &cfg
            )
            .is_none()
        );
        // Vanilla paper
        assert!(
            match_crafted_recipe("paper", &delta(&[("minecraft:sugar_cane", 3)]), &cfg).is_none()
        );
        // Vanilla polished blackstone pressure plate
        assert!(
            match_crafted_recipe(
                "polished_blackstone_pressure_plate",
                &delta(&[("minecraft:polished_blackstone", 2)]),
                &cfg
            )
            .is_none()
        );
    }

    #[test]
    fn respects_disabled_config_flags() {
        let cfg = RecipesConfig {
            enable_waystone_recipes: false,
            enable_warp_stone: false,
            enable_scrolls: false,
            enable_warp_plates: false,
        };

        assert!(
            match_crafted_recipe(
                "lodestone",
                &delta(&[
                    ("minecraft:amethyst_shard", 1),
                    ("minecraft:ender_eye", 2),
                    ("minecraft:lodestone", 1),
                    ("minecraft:andesite", 3),
                ]),
                &cfg
            )
            .is_none()
        );
        assert!(
            match_crafted_recipe(
                "chiseled_stone_bricks",
                &delta(&[
                    ("minecraft:amethyst_shard", 1),
                    ("minecraft:ender_eye", 2),
                    ("minecraft:lodestone", 1),
                    ("minecraft:stone_bricks", 3),
                ]),
                &cfg
            )
            .is_none()
        );
        assert!(
            match_crafted_recipe(
                "amethyst_shard",
                &delta(&[
                    ("minecraft:amethyst_shard", 3),
                    ("minecraft:ender_eye", 1),
                    ("minecraft:diamond", 1),
                ]),
                &cfg
            )
            .is_none()
        );
        assert!(
            match_crafted_recipe(
                "paper",
                &delta(&[
                    ("minecraft:paper", 3),
                    ("minecraft:ender_pearl", 1),
                    ("minecraft:compass", 1),
                ]),
                &cfg
            )
            .is_none()
        );
        assert!(
            match_crafted_recipe(
                "polished_blackstone_pressure_plate",
                &delta(&[
                    ("minecraft:amethyst_shard", 1),
                    ("minecraft:ender_pearl", 1),
                    ("minecraft:polished_blackstone", 5),
                ]),
                &cfg
            )
            .is_none()
        );
    }

    #[test]
    fn matches_with_extra_stacked_ingredients_in_grid() {
        let cfg = RecipesConfig::default();
        let missing = delta(&[
            ("minecraft:amethyst_shard", 16),
            ("minecraft:ender_eye", 8),
            ("minecraft:lodestone", 4),
            ("minecraft:sandstone", 12),
        ]);
        let spec =
            match_crafted_recipe("chiseled_sandstone", &missing, &cfg).expect("stacked craft");
        assert_eq!(
            spec.kind,
            TravelItemKind::Waystone(WaystoneVariant::Sandstone)
        );
    }

    #[test]
    fn compute_missing_items_only_reports_decreases() {
        let base = delta(&[
            ("minecraft:paper", 32),
            ("minecraft:ender_pearl", 16),
            ("minecraft:diamond", 4),
        ]);
        let cur = delta(&[
            ("minecraft:paper", 29),
            ("minecraft:ender_pearl", 15),
            ("minecraft:diamond", 5),
        ]);
        assert_eq!(
            compute_missing_items(&base, &cur),
            delta(&[("minecraft:paper", 3), ("minecraft:ender_pearl", 1)])
        );
    }
}
