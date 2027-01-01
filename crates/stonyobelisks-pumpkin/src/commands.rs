//! The `/obelisks`, `/so`, and `/stonyobelisks` Brigadier command trees.
//!
//! Each root alias is registered independently (avoiding Mojang MC-165562 root redirects),
//! and every subcommand uses real Brigadier literal + per-argument nodes so Pumpkin's
//! `builder.start` always aligns with the exact token being completed.

use std::sync::Arc;

use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
    CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
};
use pumpkin_plugin_api::commands::{CommandHandler, CommandSuggestionHandler};
use pumpkin_plugin_api::host::command::Number;
use pumpkin_plugin_api::{Server, TextComponent};
use stonyobelisks_core::{
    BlockCoord, Config, DimensionPos, LinkPlateVariant, ObeliskService, ObeliskVariant, PlaceCheck,
    TravelItemKind, Visibility, service::ReorderAction,
};

use crate::items;
use crate::monument;
use crate::runtime::Runtime;
use crate::ui;
use crate::{ADMIN_PERM, USE_PERM};

/// Curated vanilla item IDs suggested for `/so icon <obelisk> <item>`.
const CURATED_ICONS: &[&str] = &[
    "beacon",
    "diamond_block",
    "emerald_block",
    "gold_block",
    "amethyst_block",
    "ender_pearl",
    "lodestone",
    "compass",
    "nether_star",
    "iron_block",
    "copper_block",
    "quartz_block",
    "obsidian",
    "glowstone",
    "sea_lantern",
    "crying_obsidian",
    "respawn_anchor",
    "end_crystal",
];

/// Builds a standalone Brigadier command tree for a single root name (`obelisks`, `so`, `obelisk`, or `stonyobelisks`).
pub fn build_for_root(runtime: Arc<Runtime>, root_name: &str) -> Command {
    let names = vec![root_name.to_owned()];
    let root = Command::new(&names, "Manage and travel between craftable StonyObelisks").execute(
        HelpExec {
            fixed_page: Some(1),
        },
    );

    // help [page]
    let help = CommandNode::literal("help")
        .execute(HelpExec {
            fixed_page: Some(1),
        })
        .then(
            CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(2))))
                .execute(HelpExec { fixed_page: None }),
        );

    // info
    let info = CommandNode::literal("info").execute(InfoExec {
        runtime: runtime.clone(),
    });

    // menu
    let menu = CommandNode::literal("menu").execute(MenuExec {
        runtime: runtime.clone(),
    });

    // recipes
    let recipes = CommandNode::literal("recipes").execute(RecipesExec {
        runtime: runtime.clone(),
    });

    // list [page]
    let list = CommandNode::literal("list")
        .execute(ListExec {
            runtime: runtime.clone(),
        })
        .then(
            CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(999)))).execute(
                ListExec {
                    runtime: runtime.clone(),
                },
            ),
        );

    // warp <obelisk>
    let warp = CommandNode::literal("warp").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::Visible { quote: false },
            })
            .execute(WarpExec {
                runtime: runtime.clone(),
            }),
    );

    // pin <obelisk>
    let pin = CommandNode::literal("pin").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::Visible { quote: false },
            })
            .execute(PinExec {
                runtime: runtime.clone(),
            }),
    );

    // hide <obelisk>
    let hide = CommandNode::literal("hide").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::NotHidden,
            })
            .execute(HideExec {
                runtime: runtime.clone(),
                hidden: true,
            }),
    );

    // unhide <obelisk>
    let unhide = CommandNode::literal("unhide").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::Hidden,
            })
            .execute(HideExec {
                runtime: runtime.clone(),
                hidden: false,
            }),
    );

    // forget <obelisk>
    let forget = CommandNode::literal("forget").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::Discovered,
            })
            .execute(ForgetExec {
                runtime: runtime.clone(),
            }),
    );

    // remove <obelisk>
    let remove = CommandNode::literal("remove").then(
        CommandNode::argument("obelisk", &ArgumentType::String(StringType::Greedy))
            .suggest(ObeliskSuggest {
                runtime: runtime.clone(),
                mode: ObeliskSuggestMode::Editable {
                    quote: false,
                    include_plates: false,
                },
            })
            .execute(RemoveExec {
                runtime: runtime.clone(),
            }),
    );

    // reorder <obelisk> <up|down|top>
    let reorder_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Visible { quote: true },
        })
        .then(CommandNode::literal("up").execute(ReorderExec {
            runtime: runtime.clone(),
            action: ReorderAction::Up,
        }))
        .then(CommandNode::literal("down").execute(ReorderExec {
            runtime: runtime.clone(),
            action: ReorderAction::Down,
        }))
        .then(CommandNode::literal("top").execute(ReorderExec {
            runtime: runtime.clone(),
            action: ReorderAction::Top,
        }));
    let reorder = CommandNode::literal("reorder").then(reorder_ws);

    // give <player> <item> [variant|amount] [amount]
    let give_player =
        CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
            .suggest(OnlinePlayersSuggest)
            .then(give_variant_item(runtime.clone(), "obelisk", false))
            .then(give_variant_item(runtime.clone(), "link_plate", true))
            .then(give_simple_item(runtime.clone(), "lodestar"))
            .then(give_simple_item(runtime.clone(), "gilded_eye"))
            .then(give_simple_item(runtime.clone(), "recall_shard"))
            .then(give_simple_item(runtime.clone(), "bound_pearl"));
    let give = CommandNode::literal("give").then(give_player);

    // place <name> [variant]
    let place_name = CommandNode::argument("name", &ArgumentType::String(StringType::Quotable))
        .execute(PlaceExec {
            runtime: runtime.clone(),
        })
        .then(
            CommandNode::argument("variant", &ArgumentType::String(StringType::SingleWord))
                .suggest(VariantSuggest { is_plate: false })
                .execute(PlaceExec {
                    runtime: runtime.clone(),
                }),
        );
    let place = CommandNode::literal("place").then(place_name);

    // rename <obelisk> <new_name>
    let rename_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: false,
            },
        })
        .then(
            CommandNode::argument("new_name", &ArgumentType::String(StringType::Greedy)).execute(
                RenameExec {
                    runtime: runtime.clone(),
                },
            ),
        );
    let rename = CommandNode::literal("rename").then(rename_ws);

    // icon <obelisk> [hand|reset|<item>]
    let icon_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: false,
            },
        })
        .execute(IconExec {
            runtime: runtime.clone(),
            fixed_mode: Some("hand"),
        })
        .then(CommandNode::literal("hand").execute(IconExec {
            runtime: runtime.clone(),
            fixed_mode: Some("hand"),
        }))
        .then(CommandNode::literal("reset").execute(IconExec {
            runtime: runtime.clone(),
            fixed_mode: Some("reset"),
        }))
        // Greedy (not SingleWord) so namespaced IDs like `minecraft:beacon` parse:
        // Brigadier's unquoted-string whitelist excludes `:`, and Pumpkin's wasm
        // host drops `ArgumentType::Item` results (no ItemStack downcast in
        // build_consumed_args_from_context), so a typed item arg would arrive empty.
        .then(
            CommandNode::argument("item", &ArgumentType::String(StringType::Greedy))
                .suggest(StaticSuggest(CURATED_ICONS))
                .execute(IconExec {
                    runtime: runtime.clone(),
                    fixed_mode: None,
                }),
        );
    let icon = CommandNode::literal("icon").then(icon_ws);

    // visibility <obelisk> <discoverable|public|private>
    let vis_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: false,
            },
        })
        .then(
            CommandNode::literal("discoverable").execute(VisibilityExec {
                runtime: runtime.clone(),
                visibility: Visibility::Discoverable,
            }),
        )
        .then(CommandNode::literal("public").execute(VisibilityExec {
            runtime: runtime.clone(),
            visibility: Visibility::Public,
        }))
        .then(CommandNode::literal("private").execute(VisibilityExec {
            runtime: runtime.clone(),
            visibility: Visibility::Private,
        }));
    let visibility = CommandNode::literal("visibility").then(vis_ws);

    // protect <obelisk> <on|off>
    let prot_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: false,
            },
        })
        .then(CommandNode::literal("on").execute(ProtectExec {
            runtime: runtime.clone(),
            enabled: true,
        }))
        .then(CommandNode::literal("off").execute(ProtectExec {
            runtime: runtime.clone(),
            enabled: false,
        }));
    let protect = CommandNode::literal("protect").then(prot_ws);

    // hologram <name> <on|off>
    let holo_name = CommandNode::argument("name", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: true,
            },
        })
        .then(CommandNode::literal("on").execute(HologramExec {
            runtime: runtime.clone(),
            show: true,
        }))
        .then(CommandNode::literal("off").execute(HologramExec {
            runtime: runtime.clone(),
            show: false,
        }));
    let hologram = CommandNode::literal("hologram").then(holo_name);

    // share <obelisk> <list|add <player>|remove <player>>
    let share_ws = CommandNode::argument("obelisk", &ArgumentType::String(StringType::Quotable))
        .suggest(ObeliskSuggest {
            runtime: runtime.clone(),
            mode: ObeliskSuggestMode::Editable {
                quote: true,
                include_plates: false,
            },
        })
        .then(CommandNode::literal("list").execute(ShareListExec {
            runtime: runtime.clone(),
        }))
        .then(
            CommandNode::literal("add").then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .suggest(OnlinePlayersSuggest)
                    .execute(ShareMutExec {
                        runtime: runtime.clone(),
                        add: true,
                    }),
            ),
        )
        .then(
            CommandNode::literal("remove").then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .suggest(ShareRemoveSuggest {
                        runtime: runtime.clone(),
                    })
                    .execute(ShareMutExec {
                        runtime: runtime.clone(),
                        add: false,
                    }),
            ),
        );
    let share = CommandNode::literal("share").then(share_ws);

    // rebuild & reload
    let rebuild = CommandNode::literal("rebuild").execute(RebuildExec {
        runtime: runtime.clone(),
    });
    let reload = CommandNode::literal("reload").execute(ReloadExec { runtime });

    root.then(help)
        .then(info)
        .then(menu)
        .then(recipes)
        .then(list)
        .then(warp)
        .then(pin)
        .then(hide)
        .then(unhide)
        .then(forget)
        .then(remove)
        .then(reorder)
        .then(give)
        .then(place)
        .then(rename)
        .then(icon)
        .then(visibility)
        .then(protect)
        .then(hologram)
        .then(share)
        .then(rebuild)
        .then(reload)
}

fn give_variant_item(runtime: Arc<Runtime>, item_key: &'static str, is_plate: bool) -> CommandNode {
    CommandNode::literal(item_key)
        .execute(GiveExec {
            runtime: runtime.clone(),
            item_key,
        })
        .then(
            CommandNode::argument(
                "variant_or_amount",
                &ArgumentType::String(StringType::SingleWord),
            )
            .suggest(VariantSuggest { is_plate })
            .execute(GiveExec {
                runtime: runtime.clone(),
                item_key,
            })
            .then(
                CommandNode::argument("amount", &ArgumentType::Integer((Some(1), Some(64))))
                    .execute(GiveExec { runtime, item_key }),
            ),
        )
}

fn give_simple_item(runtime: Arc<Runtime>, item_key: &'static str) -> CommandNode {
    CommandNode::literal(item_key)
        .execute(GiveExec {
            runtime: runtime.clone(),
            item_key,
        })
        .then(
            CommandNode::argument("amount", &ArgumentType::Integer((Some(1), Some(64))))
                .execute(GiveExec { runtime, item_key }),
        )
}

// ---------------------------------------------------------------------------
// Execution handlers
// ---------------------------------------------------------------------------

struct HelpExec {
    fixed_page: Option<usize>,
}

impl CommandHandler for HelpExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let page = self
            .fixed_page
            .or_else(|| arg_int(&args, "page").map(|n| n.max(1) as usize))
            .unwrap_or(1);
        send_help(&sender, page);
        Ok(1)
    }
}

struct InfoExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for InfoExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        cmd_info(&self.runtime, &sender);
        Ok(1)
    }
}

struct MenuExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for MenuExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            send(
                &sender,
                "&6[SO]&r &cOnly players can open the Obelisks GUI.",
            );
            return Ok(1);
        };
        if !self.runtime.can_command_menu(&player).await {
            send(
                &sender,
                "&6[SO]&r &cYou do not have permission (requires stonyobelisks:command.menu).",
            );
            return Ok(1);
        }
        ui::open_obelisk_menu(&self.runtime, &player, None, None, false, false, 1).await;
        Ok(1)
    }
}

struct RecipesExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for RecipesExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            send(
                &sender,
                "&6[SO]&r &cOnly players can open the interactive recipe viewer.",
            );
            return Ok(1);
        };
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        ui::open_recipes_menu(&self.runtime, &player, 1, 0).await;
        Ok(1)
    }
}

struct ListExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for ListExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let page = arg_int(&args, "page")
            .map(|n| n.max(1) as usize)
            .unwrap_or(1);
        cmd_list(&self.runtime, &sender, page).await;
        Ok(1)
    }
}

struct WarpExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for WarpExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            send(&sender, "&6[SO]&r &cOnly players can warp.");
            return Ok(1);
        };
        if !self.runtime.can_command_warp(&player).await {
            send(
                &sender,
                "&6[SO]&r &cYou do not have permission (requires stonyobelisks:command.warp).",
            );
            return Ok(1);
        }
        let target_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        if target_name.is_empty() {
            send(&sender, "&6[SO]&r &cUsage: &b/so warp <obelisk>");
            return Ok(1);
        }
        let ident = sender_identity(&self.runtime, &sender).await;
        let target_id = self
            .runtime
            .service
            .lock()
            .ok()
            .and_then(|s| resolve_visible_obelisk(&s, &target_name, &ident).map(|w| w.id));
        let Some(id) = target_id else {
            send(&sender, "&6[SO]&r &cObelisk not found.");
            return Ok(1);
        };
        if let Err(err) = self.runtime.start_warp(&player, id, false, false).await {
            send(
                &sender,
                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
            );
        }
        Ok(1)
    }
}

struct PinExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for PinExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_pin(&self.runtime, &sender, &name).await;
        Ok(1)
    }
}

struct HideExec {
    runtime: Arc<Runtime>,
    hidden: bool,
}

impl CommandHandler for HideExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_hide(&self.runtime, &sender, &name, self.hidden).await;
        Ok(1)
    }
}

struct ForgetExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for ForgetExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_forget(&self.runtime, &sender, &name).await;
        Ok(1)
    }
}

struct RemoveExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for RemoveExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_remove(&self.runtime, &sender, &name).await;
        Ok(1)
    }
}

struct ReorderExec {
    runtime: Arc<Runtime>,
    action: ReorderAction,
}

impl CommandHandler for ReorderExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_reorder(&self.runtime, &sender, &name, self.action).await;
        Ok(1)
    }
}

struct GiveExec {
    runtime: Arc<Runtime>,
    item_key: &'static str,
}

impl CommandHandler for GiveExec {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let Some(player_name) = arg_string(&args, "player") else {
            return Ok(1);
        };
        let has_variant = matches!(self.item_key, "obelisk" | "link_plate");
        let explicit_amount = arg_int(&args, "amount");
        let (variant_arg, amount_arg) = if has_variant {
            match arg_string(&args, "variant_or_amount") {
                Some(tok) if explicit_amount.is_none() && tok.parse::<i64>().is_ok() => {
                    (None, Some(tok))
                }
                Some(tok) => (Some(tok), explicit_amount.map(|n| n.to_string())),
                None => (None, explicit_amount.map(|n| n.to_string())),
            }
        } else {
            (None, explicit_amount.map(|n| n.to_string()))
        };
        cmd_give(
            &self.runtime,
            &server,
            &sender,
            &player_name,
            self.item_key,
            variant_arg.as_deref(),
            amount_arg.as_deref(),
        )
        .await;
        Ok(1)
    }
}

struct PlaceExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for PlaceExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let name = arg_string(&args, "name")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        let variant = arg_string(&args, "variant");
        cmd_place(&self.runtime, &sender, &name, variant.as_deref()).await;
        Ok(1)
    }
}

struct RenameExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for RenameExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        let new_name = arg_string(&args, "new_name")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_rename(&self.runtime, &sender, &ws_name, &new_name).await;
        Ok(1)
    }
}

struct IconExec {
    runtime: Arc<Runtime>,
    fixed_mode: Option<&'static str>,
}

impl CommandHandler for IconExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        let mode = self
            .fixed_mode
            .map(ToOwned::to_owned)
            .or_else(|| arg_string(&args, "item").map(|s| strip_outer_quotes(&s)));
        cmd_icon(&self.runtime, &sender, &ws_name, mode.as_deref()).await;
        Ok(1)
    }
}

struct VisibilityExec {
    runtime: Arc<Runtime>,
    visibility: Visibility,
}

impl CommandHandler for VisibilityExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_visibility(&self.runtime, &sender, &ws_name, self.visibility).await;
        Ok(1)
    }
}

struct ProtectExec {
    runtime: Arc<Runtime>,
    enabled: bool,
}

impl CommandHandler for ProtectExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_protect(&self.runtime, &sender, &ws_name, self.enabled).await;
        Ok(1)
    }
}

struct HologramExec {
    runtime: Arc<Runtime>,
    show: bool,
}

impl CommandHandler for HologramExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !require_use_perm(&self.runtime, &sender).await {
            return Ok(1);
        }
        let name = arg_string(&args, "name")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_hologram(&self.runtime, &sender, &name, self.show).await;
        Ok(1)
    }
}

struct ShareListExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for ShareListExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        cmd_share_list(&self.runtime, &sender, &ws_name).await;
        Ok(1)
    }
}

struct ShareMutExec {
    runtime: Arc<Runtime>,
    add: bool,
}

impl CommandHandler for ShareMutExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let ws_name = arg_string(&args, "obelisk")
            .map(|s| strip_outer_quotes(&s))
            .unwrap_or_default();
        let target = arg_string(&args, "player").unwrap_or_default();
        cmd_share_mut(&self.runtime, &sender, &ws_name, &target, self.add).await;
        Ok(1)
    }
}

struct RebuildExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for RebuildExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender_is_admin(&sender).await {
            send(
                &sender,
                "&6[SO]&r &cYou do not have permission (requires stonyobelisks:admin).",
            );
            return Ok(1);
        }
        let (rebuilt_ws, rebuilt_plates, skipped) = self.runtime.rebuild_all_monuments().await;
        send(
            &sender,
            &format!(
                "&6[SO]&r &aRebuilt &f{rebuilt_ws}&a Obelisk monument(s) and &f{rebuilt_plates}&a Link Plate(s) &7({skipped} skipped in unloaded worlds)&a."
            ),
        );
        Ok(1)
    }
}

struct ReloadExec {
    runtime: Arc<Runtime>,
}

impl CommandHandler for ReloadExec {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        cmd_reload(&self.runtime, &sender).await;
        Ok(1)
    }
}

// ---------------------------------------------------------------------------
// Suggestion handlers
// ---------------------------------------------------------------------------

struct StaticSuggest(&'static [&'static str]);

impl CommandSuggestionHandler for StaticSuggest {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        // Strip a leading `minecraft:` from the typed prefix so namespaced
        // input (`minecraft:b`) still completes against plain-name candidates.
        let remaining = req
            .remaining
            .trim_start()
            .strip_prefix("minecraft:")
            .unwrap_or(req.remaining.trim_start())
            .to_owned();
        let values = self
            .0
            .iter()
            .filter(|c| matches_suggestion_prefix(c, &remaining))
            .map(|c| CommandSuggestion {
                value: (*c).to_owned(),
                tooltip: None,
            })
            .collect();
        CommandSuggestions {
            start: req.start,
            length: req.remaining.len() as u32,
            values,
        }
    }
}

struct OnlinePlayersSuggest;

impl CommandSuggestionHandler for OnlinePlayersSuggest {
    async fn suggest(
        &self,
        _sender: CommandSender,
        server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        let values = server
            .get_all_players()
            .into_iter()
            .map(|p| p.get_name())
            .filter(|n| matches_suggestion_prefix(n, &req.remaining))
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect();
        CommandSuggestions {
            start: req.start,
            length: req.remaining.len() as u32,
            values,
        }
    }
}

struct VariantSuggest {
    is_plate: bool,
}

impl CommandSuggestionHandler for VariantSuggest {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        let keys: Vec<&'static str> = if self.is_plate {
            LinkPlateVariant::ALL.iter().map(|v| v.key()).collect()
        } else {
            ObeliskVariant::ALL.iter().map(|v| v.key()).collect()
        };
        let values = keys
            .into_iter()
            .filter(|k| matches_suggestion_prefix(k, &req.remaining))
            .map(|k| CommandSuggestion {
                value: k.to_owned(),
                tooltip: None,
            })
            .collect();
        CommandSuggestions {
            start: req.start,
            length: req.remaining.len() as u32,
            values,
        }
    }
}

#[derive(Clone, Copy)]
enum ObeliskSuggestMode {
    Visible { quote: bool },
    NotHidden,
    Hidden,
    Discovered,
    Editable { quote: bool, include_plates: bool },
}

struct ObeliskSuggest {
    runtime: Arc<Runtime>,
    mode: ObeliskSuggestMode,
}

impl CommandSuggestionHandler for ObeliskSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        _server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        let ident = sender_identity(&self.runtime, &sender).await;
        let names = {
            let Ok(svc) = self.runtime.service.lock() else {
                return empty_suggestions(req.start);
            };
            match self.mode {
                ObeliskSuggestMode::Visible { quote } => {
                    let list = match ident.actor_uuid {
                        Some(uuid) => svc
                            .visible_obelisks_for(
                                uuid,
                                &ident.actor_name,
                                ident.is_manager,
                                None,
                                true,
                            )
                            .into_iter()
                            .map(|w| w.name)
                            .collect::<Vec<_>>(),
                        None => svc.all_obelisks().map(|w| w.name.clone()).collect(),
                    };
                    if quote {
                        list.into_iter().map(|n| quote_if_needed(&n)).collect()
                    } else {
                        list
                    }
                }
                ObeliskSuggestMode::NotHidden => match ident.actor_uuid {
                    Some(uuid) => svc
                        .visible_obelisks_for(
                            uuid,
                            &ident.actor_name,
                            ident.is_manager,
                            None,
                            false,
                        )
                        .into_iter()
                        .map(|w| w.name)
                        .collect(),
                    None => svc.all_obelisks().map(|w| w.name.clone()).collect(),
                },
                ObeliskSuggestMode::Hidden => match ident.actor_uuid {
                    Some(uuid) => {
                        let hidden_ids = svc
                            .player_profile(uuid)
                            .map(|p| p.hidden.clone())
                            .unwrap_or_default();
                        svc.visible_obelisks_for(
                            uuid,
                            &ident.actor_name,
                            ident.is_manager,
                            None,
                            true,
                        )
                        .into_iter()
                        .filter(|w| hidden_ids.contains(&w.id))
                        .map(|w| w.name)
                        .collect()
                    }
                    None => Vec::new(),
                },
                ObeliskSuggestMode::Discovered => match ident.actor_uuid {
                    Some(uuid) => {
                        let discovered_ids = svc
                            .player_profile(uuid)
                            .map(|p| p.discovered.clone())
                            .unwrap_or_default();
                        svc.all_obelisks()
                            .filter(|w| {
                                discovered_ids.contains(&w.id)
                                    && svc.can_see(w, uuid, &ident.actor_name, ident.is_manager)
                            })
                            .map(|w| w.name.clone())
                            .collect()
                    }
                    None => Vec::new(),
                },
                ObeliskSuggestMode::Editable {
                    quote,
                    include_plates,
                } => {
                    let mut out: Vec<String> = match ident.actor_uuid {
                        Some(uuid) => svc
                            .all_obelisks()
                            .filter(|w| svc.can_edit(w, uuid, ident.is_manager))
                            .map(|w| w.name.clone())
                            .collect(),
                        None => svc.all_obelisks().map(|w| w.name.clone()).collect(),
                    };
                    if include_plates {
                        let plates: Vec<String> = match ident.actor_uuid {
                            Some(uuid) => svc
                                .all_link_plates()
                                .filter(|p| svc.can_edit_plate(p, uuid, ident.is_manager))
                                .map(|p| p.name.clone())
                                .collect(),
                            None => svc.all_link_plates().map(|p| p.name.clone()).collect(),
                        };
                        out.extend(plates);
                    }
                    if quote {
                        out.into_iter().map(|n| quote_if_needed(&n)).collect()
                    } else {
                        out
                    }
                }
            }
        };

        let values = names
            .into_iter()
            .filter(|n| matches_suggestion_prefix(n, &req.remaining))
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect();
        CommandSuggestions {
            start: req.start,
            length: req.remaining.len() as u32,
            values,
        }
    }
}

struct ShareRemoveSuggest {
    runtime: Arc<Runtime>,
}

impl CommandSuggestionHandler for ShareRemoveSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        server: Server,
        req: SuggestionRequest,
    ) -> CommandSuggestions {
        let ident = sender_identity(&self.runtime, &sender).await;
        let target_ws = extract_share_target_from_input(&req.input);
        let shared_names: Option<Vec<String>> = target_ws.and_then(|name| {
            let svc = self.runtime.service.lock().ok()?;
            let ws = resolve_visible_obelisk(&svc, &name, &ident)?;
            if let Some(actor) = ident.actor_uuid
                && !svc.can_edit(&ws, actor, ident.is_manager)
            {
                return Some(Vec::new());
            }
            Some(ws.shared_with)
        });
        let candidates: Vec<String> = shared_names.unwrap_or_else(|| {
            server
                .get_all_players()
                .into_iter()
                .map(|p| p.get_name())
                .collect()
        });
        let values = candidates
            .into_iter()
            .filter(|n| matches_suggestion_prefix(n, &req.remaining))
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect();
        CommandSuggestions {
            start: req.start,
            length: req.remaining.len() as u32,
            values,
        }
    }
}

fn empty_suggestions(start: u32) -> CommandSuggestions {
    CommandSuggestions {
        start,
        length: 0,
        values: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Argument parsing & quoting helpers
// ---------------------------------------------------------------------------

fn arg_string(args: &ConsumedArgs, key: &str) -> Option<String> {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) if !s.trim().is_empty() => Some(s),
        _ => None,
    }
}

fn arg_int(args: &ConsumedArgs, key: &str) -> Option<i32> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Int32(n))) => Some(n),
        Arg::Num(Ok(Number::Int64(n))) => i32::try_from(n).ok(),
        _ => None,
    }
}

/// Quotes a string with double quotes when it contains whitespace, quotes, or backslashes
/// so it parses cleanly as a Brigadier `QuotablePhrase` argument.
pub(crate) fn quote_if_needed(raw: &str) -> String {
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c == '"' || c == '\\')
    {
        let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        raw.to_owned()
    }
}

/// Removes matching outer double quotes (and unescapes `\"` / `\\`) if present.
pub(crate) fn strip_outer_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\'
                && let Some(next) = chars.next()
            {
                out.push(next);
            } else {
                out.push(c);
            }
        }
        out.trim().to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Case-insensitive prefix matcher that lets both `Alp` and `"Alp` match `"Alpha Base"` and `Alpha Base`.
pub(crate) fn matches_suggestion_prefix(candidate: &str, remaining: &str) -> bool {
    let rem = remaining.trim_start();
    if rem.is_empty() {
        return true;
    }
    let cand_lc = candidate.to_ascii_lowercase();
    let rem_lc = rem.to_ascii_lowercase();
    if cand_lc.starts_with(&rem_lc) {
        return true;
    }
    let cand_unquoted = cand_lc.strip_prefix('"').unwrap_or(&cand_lc);
    let rem_unquoted = rem_lc.strip_prefix('"').unwrap_or(&rem_lc);
    cand_unquoted.starts_with(rem_unquoted)
}

/// Extracts the `<obelisk>` argument from an input line like `/so share "Alpha Base" remove Al`.
pub(crate) fn extract_share_target_from_input(input: &str) -> Option<String> {
    let trimmed = input
        .trim_start()
        .strip_prefix('/')
        .unwrap_or(input.trim_start());
    // Skip root command token and `share` literal token.
    let after_root = trimmed.split_once(char::is_whitespace)?.1.trim_start();
    let (sub, rest) = after_root.split_once(char::is_whitespace)?;
    if !sub.eq_ignore_ascii_case("share") {
        return None;
    }
    let rest = rest.trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = quoted.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(next) = chars.next() {
                        out.push(next);
                    }
                }
                '"' => return (!out.trim().is_empty()).then(|| out.trim().to_owned()),
                other => out.push(other),
            }
        }
        None
    } else {
        let token = rest.split_whitespace().next()?;
        (!token.is_empty()).then(|| token.to_owned())
    }
}

// ---------------------------------------------------------------------------
// Formatting, permissions & command execution helpers
// ---------------------------------------------------------------------------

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

/// Caller identity used to resolve obelisks without leaking invisible private/undiscovered entries.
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

/// Resolves a obelisk by name ONLY if the sender is permitted to see it (console/manager sees all).
/// Returning `None` prevents existence-probe leaks on Private or undiscovered Obelisks.
fn resolve_visible_obelisk(
    svc: &ObeliskService,
    name: &str,
    id: &SenderIdentity,
) -> Option<stonyobelisks_core::Obelisk> {
    let ws = svc.obelisk_by_name(name)?;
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
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:use).",
        );
        false
    }
}

fn send_help(sender: &CommandSender, page: usize) {
    let page = page.clamp(1, 2);
    send(
        sender,
        &format!("&6[SO]&r &eStonyObelisks Help (Page {page}/2)"),
    );
    send(sender, "&8----------------------------------------");
    if page == 1 {
        send(
            sender,
            "&b/so recipes &8- &7Browse all 41 crafting recipes in-game",
        );
        send(sender, "&b/so list [page] &8- &7List your visible Obelisks");
        send(
            sender,
            "&b/so pin <name> &8- &7Pin or unpin an Obelisk to the top",
        );
        send(
            sender,
            "&b/so hide|unhide <name> &8- &7Hide or show an Obelisk in your GUI",
        );
        send(
            sender,
            "&b/so forget <name> &8- &7Forget a discovered Obelisk",
        );
        send(
            sender,
            "&b/so reorder <name> <up|down|top> &8- &7Customize your list order",
        );
        send(
            sender,
            "&b/so rename <obelisk> <new-name> &8- &7Rename an Obelisk you own",
        );
        send(
            sender,
            "&b/so icon <obelisk> [item|reset] &8- &7Set or reset its GUI icon",
        );
        send(
            sender,
            "&b/so hologram <name> <on|off> &8- &7Toggle floating hologram text",
        );
        send(
            sender,
            "&b/so share <name> <add|remove|list> [player] &8- &7Manage private shares",
        );
        send(
            sender,
            "&7Tip: &fCraft items in a Crafting Table, or run &b/so help 2 &7for Warp/Admin commands.",
        );
    } else {
        send(
            sender,
            "&b/so menu &8- &7Open the Obelisks GUI anywhere (if allowed)",
        );
        send(
            sender,
            "&b/so warp <name> &8- &7Warp anywhere by command (if allowed)",
        );
        send(
            sender,
            "&b/so info &8- &7Show plugin version, storage counts, and settings",
        );
        send(
            sender,
            "&b/so visibility <name> <discoverable|public|private> &8- &7Set visibility",
        );
        send(
            sender,
            "&b/so protect <name> <on|off> &8- &7Toggle break and explosion protection",
        );
        send(
            sender,
            "&b/so remove <name> &8- &7Dismantle an Obelisk cleanly",
        );
        send(
            sender,
            "&b/so give <player> <item> [variant] [amount] &8- &7Give travel items",
        );
        send(
            sender,
            "&b/so place <name> [variant] &8- &7Place an Obelisk at your feet",
        );
        send(
            sender,
            "&b/so rebuild &8| &b/so reload &8- &7Rebuild monuments or reload config.toml",
        );
    }
}

fn cmd_info(runtime: &Arc<Runtime>, sender: &CommandSender) {
    let Ok(svc) = runtime.service.lock() else {
        return;
    };
    let cfg = svc.config();
    send(sender, "&6[SO]&r &eStonyObelisks Info");
    send(sender, "&8----------------------------------------");
    send(
        sender,
        &format!(
            "&7Version: &f{} &8| &7Platform: &fPumpkinMC",
            stonyobelisks_core::VERSION
        ),
    );
    send(
        sender,
        &format!(
            "&7Obelisks: &f{} &8| &7Link Plates: &f{} &8| &7Players: &f{} &8| &7Rev: &f#{}",
            svc.obelisk_count(),
            svc.link_plate_count(),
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
            cfg.general.display_link_plate_nameplates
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
        let list = svc.visible_obelisks_for(uuid, &name, is_manager, None, false);
        (
            ObeliskService::paginate(&list, page, 8),
            svc.config().general.show_coordinates_in_gui,
        )
    } else {
        let Ok(svc) = runtime.service.lock() else {
            return;
        };
        let list: Vec<_> = svc.all_obelisks().cloned().collect();
        (ObeliskService::paginate(&list, page, 12), true)
    };

    send(
        sender,
        &format!(
            "&6[SO]&r &eObelisks &7({} total, page {}/{})",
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
    target_name: &str,
    item_arg: &str,
    variant_arg: Option<&str>,
    amount_arg: Option<&str>,
) {
    if !sender_is_manager(runtime, sender).await {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:manage).",
        );
        return;
    }
    let Some(target) = server.get_player_by_name(target_name) else {
        send(
            sender,
            &format!("&6[SO]&r &cPlayer '{target_name}' is not online."),
        );
        return;
    };
    let kind = match TravelItemKind::parse_cli(item_arg, variant_arg) {
        Ok(k) => k,
        Err(err) => {
            send(
                sender,
                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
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
                    &format!("&6[SO]&r &cInvalid amount '{raw}' (expected a number from 1 to 64)."),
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
            "&6[SO]&r &aGave &f{amount}x {}&a to &f{}&a.",
            kind.display_name(),
            target.get_name()
        ),
    );
}

async fn cmd_place(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
    name: &str,
    variant_arg: Option<&str>,
) {
    if !sender_is_manager(runtime, sender).await {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:manage).",
        );
        return;
    }
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SO]&r &cOnly players can run /so place.");
        return;
    };
    let variant = match variant_arg {
        Some(v) => match v.parse::<ObeliskVariant>() {
            Ok(parsed) => parsed,
            Err(err) => {
                send(
                    sender,
                    &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
                );
                return;
            }
        },
        None => ObeliskVariant::StoneBrick,
    };

    let world = player.get_world();
    let pos = player.get_position();
    let coord = BlockCoord::new(
        monument::world_key(&world),
        pos.0.floor() as i32,
        pos.1.floor() as i32,
        pos.2.floor() as i32,
    );
    let (pedestal_icon, display_nameplates) = runtime
        .service
        .lock()
        .map(|s| {
            (
                s.config().general.pedestal_block_icon,
                s.config().general.display_nameplates,
            )
        })
        .unwrap_or((true, true));
    let icon_item = if pedestal_icon {
        monument::detect_pedestal_icon(&world, &coord)
    } else {
        None
    };

    let req = PlaceCheck {
        name: Some(name.to_owned()),
        variant,
        pos: DimensionPos {
            coord,
            yaw: player.get_yaw(),
        },
        icon_item,
        owner_uuid: Some(Runtime::uuid_of(&player)),
        owner_name: player.get_name(),
        is_manager: true,
        bypass_place_limit: true,
        bypass_blacklist: true,
        benefits: runtime.base_benefits(),
        now_epoch: Runtime::now_epoch(),
    };
    let placed = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        svc.place_obelisk(req)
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
                &format!("&6[SO]&r &aPlaced &f{}&a (&7{}&a).", ws.name, ws.variant),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_rename(runtime: &Arc<Runtime>, sender: &CommandSender, ws_name: &str, new_name: &str) {
    let ident = sender_identity(runtime, sender).await;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, ws_name, &ident).map(|w| w.id) {
            Some(id) => svc.rename_obelisk(id, ident.actor_uuid, ident.is_manager, new_name),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_obelisk_nameplate(runtime, &ws).await;
            ui::refresh_plates_targeting_obelisk(runtime, ws.id).await;
            send(
                sender,
                &format!("&6[SO]&r &aRenamed Obelisk to &f{}&a.", ws.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_icon(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
    ws_name: &str,
    mode_arg: Option<&str>,
) {
    let ident = sender_identity(runtime, sender).await;
    let mode = mode_arg.map(|s| s.trim().to_ascii_lowercase());

    let icon_key = match mode.as_deref() {
        None | Some("hand") => {
            let Some(player) = sender.as_player() else {
                send(
                    sender,
                    "&6[SO]&r &cConsole must pass an explicit item ID or 'reset'.",
                );
                return;
            };
            let Some(held) = player.get_inventory().get_main_hand() else {
                send(
                    sender,
                    "&6[SO]&r &cHold an item in your main hand, or specify an item ID / 'reset'.",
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
                .and_then(|s| resolve_visible_obelisk(&s, ws_name, &ident));
            let Some(ws) = ws_opt else {
                send(sender, "&6[SO]&r &cObelisk not found.");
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
        match resolve_visible_obelisk(&svc, ws_name, &ident).map(|w| w.id) {
            Some(id) => svc.set_icon(id, ident.actor_uuid, ident.is_manager, &icon_key),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(ws) => send(
            sender,
            &format!(
                "&6[SO]&r &aUpdated icon for &f{}&a to &f{}&a.",
                ws.name, ws.icon_item
            ),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_visibility(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
    ws_name: &str,
    vis: Visibility,
) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_visibility(&p).await
    {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.visibility).",
        );
        return;
    }
    if vis == Visibility::Public
        && let Some(p) = sender.as_player()
        && !runtime.can_public_visibility(&p).await
    {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:visibility.public).",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, ws_name, &ident).map(|w| w.id) {
            Some(id) => svc.set_visibility(id, ident.actor_uuid, ident.is_manager, vis),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_obelisk_nameplate(runtime, &ws).await;
            send(
                sender,
                &format!(
                    "&6[SO]&r &aSet &f{}&a visibility to &f{}&a.",
                    ws.name,
                    ws.visibility.label()
                ),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_protect(runtime: &Arc<Runtime>, sender: &CommandSender, ws_name: &str, enabled: bool) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_protection(&p).await
    {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.protection).",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, ws_name, &ident).map(|w| w.id) {
            Some(id) => svc.set_protected(id, ident.actor_uuid, ident.is_manager, enabled),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(ws) => {
            ui::refresh_obelisk_nameplate(runtime, &ws).await;
            let state = if ws.protected { "enabled" } else { "disabled" };
            send(
                sender,
                &format!("&6[SO]&r &aProtection {state} for &f{}&a.", ws.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_hologram(runtime: &Arc<Runtime>, sender: &CommandSender, name: &str, show: bool) {
    let ident = sender_identity(runtime, sender).await;
    enum HoloTarget {
        Obelisk(stonyobelisks_core::Obelisk),
        Plate(stonyobelisks_core::LinkPlate),
    }
    let res: stonyobelisks_core::Result<HoloTarget> = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        if let Some(ws) = resolve_visible_obelisk(&svc, name, &ident) {
            svc.set_show_hologram(ws.id, ident.actor_uuid, ident.is_manager, show)
                .map(HoloTarget::Obelisk)
        } else if let Some(plate) = svc.link_plate_by_name(name).cloned() {
            svc.set_link_plate_show_hologram(plate.id, ident.actor_uuid, ident.is_manager, show)
                .map(HoloTarget::Plate)
        } else {
            Err(stonyobelisks_core::Error::ObeliskNotFound)
        }
    };
    match res {
        Ok(HoloTarget::Obelisk(ws)) => {
            ui::refresh_obelisk_nameplate(runtime, &ws).await;
            let state = if ws.show_hologram { "shown" } else { "hidden" };
            send(
                sender,
                &format!("&6[SO]&r &aHologram {state} for Obelisk &f{}&a.", ws.name),
            );
        }
        Ok(HoloTarget::Plate(plate)) => {
            ui::refresh_link_plate_nameplate(runtime, &plate).await;
            let state = if plate.show_hologram {
                "shown"
            } else {
                "hidden"
            };
            send(
                sender,
                &format!(
                    "&6[SO]&r &aHologram {state} for Link Plate &f{}&a.",
                    plate.name
                ),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_share_list(runtime: &Arc<Runtime>, sender: &CommandSender, ws_name: &str) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_share(&p).await
    {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.share).",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let Ok(svc) = runtime.service.lock() else {
        return;
    };
    let Some(ws) = resolve_visible_obelisk(&svc, ws_name, &ident) else {
        send(sender, "&6[SO]&r &cObelisk not found.");
        return;
    };
    if let Some(actor) = ident.actor_uuid
        && !svc.can_edit(&ws, actor, ident.is_manager)
    {
        send(
            sender,
            "&6[SO]&r &cOnly the obelisk owner or a manager can view its share list.",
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
        &format!("&6[SO]&r &eShared with ({}): &f{list}", ws.name),
    );
}

async fn cmd_share_mut(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
    ws_name: &str,
    target: &str,
    add: bool,
) {
    if let Some(p) = sender.as_player()
        && !runtime.can_edit_share(&p).await
    {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:edit.share).",
        );
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let (share_benefits, bypass_share_limit) = match sender.as_player() {
        Some(p) => (
            runtime.effective_benefits_for(&p).await,
            runtime.bypasses_share_limit(&p).await,
        ),
        None => (runtime.base_benefits(), true),
    };
    let Ok(mut svc) = runtime.service.lock() else {
        return;
    };
    let Some(ws) = resolve_visible_obelisk(&svc, ws_name, &ident) else {
        send(sender, "&6[SO]&r &cObelisk not found.");
        return;
    };
    if add {
        match svc.share_add(
            ws.id,
            ident.actor_uuid,
            ident.is_manager,
            target,
            share_benefits.max_shared_per_obelisk,
            bypass_share_limit,
        ) {
            Ok(true) => send(
                sender,
                &format!("&6[SO]&r &aShared &f{}&a with &f{target}&a.", ws.name),
            ),
            Ok(false) => send(
                sender,
                &format!("&6[SO]&r &7{target} already has access to {}.", ws.name),
            ),
            Err(err) => send(
                sender,
                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
            ),
        }
    } else {
        match svc.share_remove(ws.id, ident.actor_uuid, ident.is_manager, target) {
            Ok(true) => send(
                sender,
                &format!("&6[SO]&r &eRemoved &f{target}&e from &f{}&e.", ws.name),
            ),
            Ok(false) => send(
                sender,
                &format!("&6[SO]&r &7{target} was not in {}'s share list.", ws.name),
            ),
            Err(err) => send(
                sender,
                &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
            ),
        }
    }
}

async fn cmd_hide(runtime: &Arc<Runtime>, sender: &CommandSender, name: &str, hidden: bool) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SO]&r &cOnly players can hide/unhide obelisks.");
        return;
    };
    if name.is_empty() {
        let verb = if hidden { "hide" } else { "unhide" };
        send(sender, &format!("&6[SO]&r &cUsage: &b/so {verb} <obelisk>"));
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc.set_hidden(uuid, &pname, id, hidden).map(|()| clean),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(clean) => {
            let verb = if hidden { "Hidden" } else { "Restored" };
            send(
                sender,
                &format!("&6[SO]&r &a{verb} &f{clean}&a in your Obelisks list."),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_forget(runtime: &Arc<Runtime>, sender: &CommandSender, name: &str) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SO]&r &cOnly players can forget obelisks.");
        return;
    };
    if name.is_empty() {
        send(sender, "&6[SO]&r &cUsage: &b/so forget <obelisk>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc.forget_obelisk(uuid, id).map(|removed| (removed, clean)),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok((true, clean)) => send(sender, &format!("&6[SO]&r &eForgot Obelisk &f{clean}&e.")),
        Ok((false, clean)) => send(
            sender,
            &format!("&6[SO]&r &7You had not discovered {clean}."),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_pin(runtime: &Arc<Runtime>, sender: &CommandSender, name: &str) {
    let Some(player) = sender.as_player() else {
        send(sender, "&6[SO]&r &cOnly players can pin obelisks.");
        return;
    };
    if name.is_empty() {
        send(sender, "&6[SO]&r &cUsage: &b/so pin <obelisk>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc.toggle_pin(uuid, &pname, id).map(|p| (p, clean)),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok((true, clean)) => send(
            sender,
            &format!("&6[SO]&r &aPinned &f{clean}&a to the top of your list."),
        ),
        Ok((false, clean)) => send(sender, &format!("&6[SO]&r &eUnpinned &f{clean}&e.")),
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_reorder(
    runtime: &Arc<Runtime>,
    sender: &CommandSender,
    name: &str,
    action: ReorderAction,
) {
    let Some(player) = sender.as_player() else {
        send(
            sender,
            "&6[SO]&r &cOnly players can reorder their obelisk list.",
        );
        return;
    };
    let ident = sender_identity(runtime, sender).await;
    let uuid = Runtime::uuid_of(&player);
    let pname = player.get_name();
    let is_manager = ident.is_manager;
    let res = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, name, &ident).map(|w| (w.id, w.name)) {
            Some((id, clean)) => svc
                .reorder_obelisk(uuid, &pname, is_manager, id, action)
                .map(|()| clean),
            None => Err(stonyobelisks_core::Error::ObeliskNotFound),
        }
    };
    match res {
        Ok(clean) => send(
            sender,
            &format!("&6[SO]&r &aUpdated order for &f{clean}&a."),
        ),
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_remove(runtime: &Arc<Runtime>, sender: &CommandSender, name: &str) {
    if name.is_empty() {
        send(sender, "&6[SO]&r &cUsage: &b/so remove <obelisk>");
        return;
    }
    let ident = sender_identity(runtime, sender).await;
    let (linked_plates, res) = {
        let Ok(mut svc) = runtime.service.lock() else {
            return;
        };
        match resolve_visible_obelisk(&svc, name, &ident).map(|w| w.id) {
            Some(id) => {
                let plates = svc.link_plates_targeting(id);
                let r = svc.remove_obelisk_by_command(id, ident.actor_uuid, ident.is_manager);
                (plates, r)
            }
            None => (Vec::new(), Err(stonyobelisks_core::Error::ObeliskNotFound)),
        }
    };
    match res {
        Ok(removed) => {
            if let Some(world) = monument::find_world(&runtime.server, &removed.pos.coord.world) {
                monument::remove_nameplate(&world, &removed);
                monument::clear_monument_blocks(&world, &removed).await;
            }
            for mut plate in linked_plates {
                plate.target_obelisk = None;
                ui::refresh_link_plate_nameplate(runtime, &plate).await;
            }
            send(
                sender,
                &format!("&6[SO]&r &eRemoved Obelisk &f{}&e.", removed.name),
            );
        }
        Err(err) => send(
            sender,
            &format!("&6[SO]&r &c{}", Runtime::format_error(&err)),
        ),
    }
}

async fn cmd_reload(runtime: &Arc<Runtime>, sender: &CommandSender) {
    if !sender_is_admin(sender).await {
        send(
            sender,
            "&6[SO]&r &cYou do not have permission (requires stonyobelisks:admin).",
        );
        return;
    }
    let cfg_path = runtime.data_dir.join("config.toml");
    let cfg = match Config::ensure_file(&cfg_path) {
        Ok(c) => c,
        Err(err) => {
            send(
                sender,
                &format!("&6[SO]&r &cFailed to reload config.toml: {err}"),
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
            "&6[SO]&r &aReloaded config.toml and synced &f{rebuilt_ws}&a Obelisk nameplate(s) and &f{rebuilt_plates}&a Link Plate nameplate(s)."
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::{
        extract_share_target_from_input, matches_suggestion_prefix, quote_if_needed,
        strip_outer_quotes,
    };

    #[test]
    fn quotes_and_strips_names_cleanly() {
        assert_eq!(quote_if_needed("Spawn"), "Spawn");
        assert_eq!(quote_if_needed("Alpha Base"), "\"Alpha Base\"");
        assert_eq!(quote_if_needed("Bob's \"Den\""), "\"Bob's \\\"Den\\\"\"");

        assert_eq!(strip_outer_quotes("Spawn"), "Spawn");
        assert_eq!(strip_outer_quotes("\"Alpha Base\""), "Alpha Base");
        assert_eq!(
            strip_outer_quotes("  \"Bob's \\\"Den\\\"\"  "),
            "Bob's \"Den\""
        );
        assert_eq!(strip_outer_quotes("\"\""), "");
    }

    #[test]
    fn suggestion_prefix_matches_quoted_and_unquoted_inputs() {
        assert!(matches_suggestion_prefix("\"Alpha Base\"", ""));
        assert!(matches_suggestion_prefix("\"Alpha Base\"", "alp"));
        assert!(matches_suggestion_prefix("\"Alpha Base\"", "\"alp"));
        assert!(matches_suggestion_prefix("Alpha Base", "\"alp"));
        assert!(matches_suggestion_prefix("Alpha Base", "ALP"));
        assert!(!matches_suggestion_prefix("\"Alpha Base\"", "beta"));
        assert!(!matches_suggestion_prefix("Spawn", "\"alp"));
    }

    #[test]
    fn extracts_share_target_from_quoted_and_unquoted_command_lines() {
        assert_eq!(
            extract_share_target_from_input("/so share \"Alpha Base\" remove Al"),
            Some("Alpha Base".to_owned())
        );
        assert_eq!(
            extract_share_target_from_input("obelisks share Citadel remove "),
            Some("Citadel".to_owned())
        );
        assert_eq!(
            extract_share_target_from_input("/stonyobelisks share \"Bob's \\\"Den\\\"\" remove"),
            Some("Bob's \"Den\"".to_owned())
        );
        assert_eq!(
            extract_share_target_from_input("/so warp \"Alpha Base\""),
            None
        );
        assert_eq!(
            extract_share_target_from_input("/so share \"Unterminated"),
            None
        );
    }
}
