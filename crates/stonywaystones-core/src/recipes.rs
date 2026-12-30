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

/// Returns `true` if picking up `item_id` should trigger the one-time StonyWaystones recipe
/// discovery notification for a player who hasn't discovered them yet.
#[must_use]
pub fn is_discovery_trigger_item(item_id: &str) -> bool {
    let qualified = qualify_item_id(item_id);
    matches!(
        qualified.as_str(),
        "minecraft:lodestone"
            | "minecraft:amethyst_shard"
            | "minecraft:ender_eye"
            | "minecraft:ender_pearl"
    )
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

/// Ratchets `baseline` upward for all non-candidate ingredient items so newly gained,
/// picked-up, `/give`n, or Creative-spawned ingredients while a Crafting Table is open never
/// cause `compute_missing_items` to undercount.
pub fn ratchet_baseline(baseline: &mut HashMap<String, u32>, current: &HashMap<String, u32>) {
    for (id, &now_count) in current {
        if is_candidate_output(id) {
            continue;
        }
        let entry = baseline.entry(id.clone()).or_insert(0);
        if now_count > *entry {
            *entry = now_count;
        }
    }
}

/// Deducts `crafts * per_craft` for every ingredient in `spec` from `baseline`.
pub fn deduct_ingredients(
    baseline: &mut HashMap<String, u32>,
    spec: &CraftedRecipeSpec,
    crafts: u32,
) {
    for (ing_id, per_craft) in &spec.ingredients {
        let total_used = per_craft.saturating_mul(crafts);
        if let Some(entry) = baseline.get_mut(*ing_id) {
            *entry = entry.saturating_sub(total_used);
        }
    }
}

/// Matches newly gained plain candidate output items against the missing-ingredient delta
/// from `baseline` -> `current`.
///
/// Used both on Bedrock clients (where PumpkinMC does not fire `CraftItemEvent`) and as a
/// synchronous fast-close safety net for Java clients closing a Crafting Table right after
/// clicking a result slot.
///
/// Returns `(matched_spec, craft_count)` where `craft_count >= 1` is bounded by both the gained
/// plain output count and the missing ingredients.
#[must_use]
pub fn reconcile_crafted_output(
    baseline: &HashMap<String, u32>,
    current: &HashMap<String, u32>,
    gained_plain_counts: &HashMap<String, u32>,
    cfg: &RecipesConfig,
) -> Option<(CraftedRecipeSpec, u32)> {
    let missing = compute_missing_items(baseline, current);
    let mut keys: Vec<&String> = gained_plain_counts.keys().collect();
    keys.sort();
    for out_id in keys {
        let gained = gained_plain_counts.get(out_id).copied().unwrap_or(0);
        if gained == 0 || !is_candidate_output(out_id) {
            continue;
        }
        let Some(spec) = match_crafted_recipe(out_id, &missing, cfg) else {
            continue;
        };
        let max_affordable = spec
            .ingredients
            .iter()
            .map(|(ing, need)| missing.get(*ing).copied().unwrap_or(0) / (*need).max(1))
            .min()
            .unwrap_or(0);
        if max_affordable == 0 {
            continue;
        }
        let yield_u32 = u32::from(spec.yield_count.max(1));
        let crafts = (gained / yield_u32).max(1).min(max_affordable);
        return Some((spec, crafts));
    }
    None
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

    #[test]
    fn ratchet_baseline_raises_non_candidate_ingredients_only() {
        let mut baseline = delta(&[
            ("minecraft:copper_block", 3),
            ("minecraft:ender_eye", 2),
            ("minecraft:amethyst_shard", 1),
            ("minecraft:lodestone", 1),
        ]);
        let current = delta(&[
            ("minecraft:copper_block", 9),
            ("minecraft:ender_eye", 6),
            // Candidate outputs must not ratchet upward (could be a freshly crafted plain item).
            ("minecraft:amethyst_shard", 4),
            ("minecraft:waxed_chiseled_copper", 1),
        ]);
        ratchet_baseline(&mut baseline, &current);
        assert_eq!(baseline.get("minecraft:copper_block").copied(), Some(9));
        assert_eq!(baseline.get("minecraft:ender_eye").copied(), Some(6));
        assert_eq!(baseline.get("minecraft:amethyst_shard").copied(), Some(1));
        assert_eq!(
            baseline.get("minecraft:waxed_chiseled_copper").copied(),
            None
        );
    }

    #[test]
    fn consecutive_multi_variant_crafts_track_baseline_accurately() {
        let cfg = RecipesConfig::default();
        let mut baseline = delta(&[
            ("minecraft:amethyst_shard", 2),
            ("minecraft:ender_eye", 4),
            ("minecraft:lodestone", 2),
            ("minecraft:copper_block", 3),
            ("minecraft:tuff", 3),
        ]);

        // Craft #1: Copper Waystone (items moved into grid).
        let after_grid_1 = delta(&[
            ("minecraft:amethyst_shard", 1),
            ("minecraft:ender_eye", 2),
            ("minecraft:lodestone", 1),
            ("minecraft:tuff", 3),
        ]);
        let missing_1 = compute_missing_items(&baseline, &after_grid_1);
        let spec_1 = match_crafted_recipe("minecraft:waxed_chiseled_copper", &missing_1, &cfg)
            .expect("copper waystone");
        assert_eq!(
            spec_1.kind,
            TravelItemKind::Waystone(WaystoneVariant::Copper)
        );
        deduct_ingredients(&mut baseline, &spec_1, 1);

        // Craft #2: Tuff Waystone right afterward in the same open Crafting Table.
        let after_grid_2 = delta(&[]);
        let missing_2 = compute_missing_items(&baseline, &after_grid_2);
        let spec_2 = match_crafted_recipe("minecraft:chiseled_tuff_bricks", &missing_2, &cfg)
            .expect("tuff waystone");
        assert_eq!(spec_2.kind, TravelItemKind::Waystone(WaystoneVariant::Tuff));
        deduct_ingredients(&mut baseline, &spec_2, 1);

        assert_eq!(baseline.get("minecraft:amethyst_shard").copied(), Some(0));
        assert_eq!(baseline.get("minecraft:ender_eye").copied(), Some(0));
        assert_eq!(baseline.get("minecraft:lodestone").copied(), Some(0));
        assert_eq!(baseline.get("minecraft:copper_block").copied(), Some(0));
        assert_eq!(baseline.get("minecraft:tuff").copied(), Some(0));
    }

    #[test]
    fn shift_click_multi_craft_deducts_exact_ingredient_multiples() {
        let cfg = RecipesConfig::default();
        let mut baseline = delta(&[
            ("minecraft:amethyst_shard", 3),
            ("minecraft:ender_eye", 6),
            ("minecraft:lodestone", 3),
            ("minecraft:copper_block", 9),
        ]);
        // Player shift-crafts 2 Copper Waystones at once (2 plain output gained, 2x ingredients gone).
        let current = delta(&[
            ("minecraft:amethyst_shard", 1),
            ("minecraft:ender_eye", 2),
            ("minecraft:lodestone", 1),
            ("minecraft:copper_block", 3),
            ("minecraft:waxed_chiseled_copper", 2),
        ]);
        let gained = delta(&[("minecraft:waxed_chiseled_copper", 2)]);
        let (spec, crafts) =
            reconcile_crafted_output(&baseline, &current, &gained, &cfg).expect("2x copper");
        assert_eq!(spec.kind, TravelItemKind::Waystone(WaystoneVariant::Copper));
        assert_eq!(crafts, 2);
        deduct_ingredients(&mut baseline, &spec, crafts);
        assert_eq!(baseline.get("minecraft:copper_block").copied(), Some(3));
        assert_eq!(baseline.get("minecraft:ender_eye").copied(), Some(2));
        assert_eq!(baseline.get("minecraft:lodestone").copied(), Some(1));
        assert_eq!(baseline.get("minecraft:amethyst_shard").copied(), Some(1));
    }

    #[test]
    fn reconcile_crafted_output_matches_bedrock_and_rejects_vanilla() {
        let cfg = RecipesConfig::default();
        // Bedrock Warp Scroll (x3)
        let baseline = delta(&[
            ("minecraft:gold_nugget", 4),
            ("minecraft:amethyst_shard", 2),
            ("minecraft:paper", 6),
            ("minecraft:ender_pearl", 2),
        ]);
        let current = delta(&[
            ("minecraft:gold_nugget", 2),
            ("minecraft:amethyst_shard", 1),
            ("minecraft:paper", 6), // 3 consumed, 3 plain output gained
            ("minecraft:ender_pearl", 1),
        ]);
        // Even with self-ingredient `paper`, when baseline has 6 and 3 were consumed + 3 gained,
        // wait: if all 6 were moved or only 3 remain, missing `paper` is 3:
        let current_with_gained_in_diff = delta(&[
            ("minecraft:gold_nugget", 2),
            ("minecraft:amethyst_shard", 1),
            ("minecraft:paper", 3),
            ("minecraft:ender_pearl", 1),
        ]);
        let gained = delta(&[("minecraft:paper", 3)]);
        let (spec, crafts) =
            reconcile_crafted_output(&baseline, &current_with_gained_in_diff, &gained, &cfg)
                .expect("bedrock warp scroll");
        assert_eq!(spec.kind, TravelItemKind::WarpScroll);
        assert_eq!(crafts, 1);
        // Zero gained plain output returns None.
        assert!(reconcile_crafted_output(&baseline, &current, &delta(&[]), &cfg).is_none());

        // Vanilla stone brick pressure plate (2x stone -> 1x stone_pressure_plate) must NOT match.
        let vanilla_base = delta(&[("minecraft:stone", 2)]);
        let vanilla_cur = delta(&[("minecraft:stone_pressure_plate", 1)]);
        let vanilla_gained = delta(&[("minecraft:stone_pressure_plate", 1)]);
        assert!(
            reconcile_crafted_output(&vanilla_base, &vanilla_cur, &vanilla_gained, &cfg).is_none()
        );
    }

    #[test]
    fn discovery_trigger_items_match_core_ingredients() {
        assert!(is_discovery_trigger_item("lodestone"));
        assert!(is_discovery_trigger_item("minecraft:amethyst_shard"));
        assert!(is_discovery_trigger_item("ender_eye"));
        assert!(is_discovery_trigger_item("minecraft:ender_pearl"));
        assert!(!is_discovery_trigger_item("minecraft:dirt"));
        assert!(!is_discovery_trigger_item("minecraft:stone"));
    }
}
