#!/usr/bin/env python3
"""Generate pixel-perfect Minecraft Crafting Table recipe graphics & animated GIFs
for StonyWaystones using real 3D isometric Minecraft block & plate renders from
vanilla 26.4.1 textures.
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HORIZON_VERSIONS = Path("/home/restlessstone/.local/share/horizon-launcher/versions")


def find_tex_root() -> Path:
    candidates = sorted(
        HORIZON_VERSIONS.glob(
            "nightly-*/.local/horizon-client/26.*/assets/minecraft/textures"
        ),
        reverse=True,
    )
    for candidate in candidates:
        if (candidate / "block" / "stone_bricks.png").exists():
            return candidate
    return (
        HORIZON_VERSIONS
        / "nightly-2026-12-29-fbf1ec3/.local/horizon-client/26.4.1/assets/minecraft/textures"
    )


TEX_ROOT = find_tex_root()
OUT_DIR = Path("/home/restlessstone/Projects/stonywaystones/docs/storefront/recipes")
OUT_DIR.mkdir(parents=True, exist_ok=True)

SLOT_INNER = 64
SLOT_PAD = 6
SLOT_SIZE = SLOT_INNER + SLOT_PAD * 2  # 76px
GRID_GAP = 4

# Classic Minecraft GUI palette
BG_PANEL = (198, 198, 198, 255)
BORDER_LIGHT = (255, 255, 255, 255)
BORDER_DARK = (85, 85, 85, 255)
OUTLINE = (24, 24, 28, 255)
SLOT_BG = (139, 139, 139, 255)
SLOT_TOP_SHADOW = (55, 55, 55, 255)
SLOT_BOT_LIGHT = (255, 255, 255, 255)
TITLE_COLOR = (64, 64, 64, 255)
SUBTITLE_COLOR = (90, 90, 96, 255)
BADGE_BG = (38, 34, 52, 255)
BADGE_BORDER = (146, 102, 224, 255)
BADGE_TEXT = (244, 240, 255, 255)
BADGE_ACCENT = (196, 162, 255, 255)

# Optional distinct top-face textures matching Minecraft vanilla block models
TOP_TEXTURE_OVERRIDES: dict[str, str] = {
    "block/lodestone_side": "block/lodestone_top",
    "block/sandstone": "block/sandstone_top",
    "block/cut_sandstone": "block/sandstone_top",
    "block/chiseled_sandstone": "block/sandstone_top",
    "block/red_sandstone": "block/red_sandstone_top",
    "block/cut_red_sandstone": "block/red_sandstone_top",
    "block/chiseled_red_sandstone": "block/red_sandstone_top",
    "block/quartz_pillar_side": "block/quartz_pillar_top",
    "block/chiseled_quartz_block": "block/chiseled_quartz_block_top",
    "block/chiseled_tuff_bricks": "block/chiseled_tuff_bricks_top",
    "block/polished_basalt_side": "block/polished_basalt_top",
    "block/calcite_pillar_side": "block/calcite_pillar_top",
    "block/purpur_pillar_side": "block/purpur_pillar_top",
}


def load_font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    candidates = (
        [
            "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf",
            "/usr/share/fonts/open-sans/OpenSans-Bold.ttf",
            "/usr/share/fonts/open-sans/OpenSans-Semibold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
        if bold
        else [
            "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
            "/usr/share/fonts/open-sans/OpenSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
    )
    for path in candidates:
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


FONT_TITLE = load_font(22, bold=True)
FONT_SUB = load_font(14, bold=False)
FONT_BADGE = load_font(15, bold=True)
FONT_COUNT = load_font(26, bold=True)
FONT_SMALL = load_font(13, bold=False)


def load_tex16(rel_path: str) -> Image.Image:
    raw = Image.open(TEX_ROOT / f"{rel_path}.png").convert("RGBA")
    if raw.height > raw.width:
        raw = raw.crop((0, 0, raw.width, raw.width))
    return raw


def shade_image(img: Image.Image, factor: float) -> Image.Image:
    out = img.copy()
    px = out.load()
    w, h = out.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            px[x, y] = (
                min(255, int(r * factor)),
                min(255, int(g * factor)),
                min(255, int(b * factor)),
                a,
            )
    return out


def solve_affine(
    dst_pts: tuple[tuple[float, float], tuple[float, float], tuple[float, float]],
    src_pts: tuple[tuple[float, float], tuple[float, float], tuple[float, float]],
) -> tuple[float, float, float, float, float, float]:
    """Compute Pillow inverse affine matrix mapping destination (x, y) -> source (u, v)."""
    (x0, y0), (x1, y1), (x2, y2) = dst_pts
    (u0, v0), (u1, v1), (u2, v2) = src_pts
    det = (x0 - x2) * (y1 - y2) - (x1 - x2) * (y0 - y2)
    a = ((u0 - u2) * (y1 - y2) - (u1 - u2) * (y0 - y2)) / det
    b = ((x0 - x2) * (u1 - u2) - (x1 - x2) * (u0 - u2)) / det
    c = u0 - a * x0 - b * y0
    d = ((v0 - v2) * (y1 - y2) - (v1 - v2) * (y0 - y2)) / det
    e = ((x0 - x2) * (v1 - v2) - (x1 - x2) * (v0 - v2)) / det
    f = v0 - d * x0 - e * y0
    return (a, b, c, d, e, f)


def warp_face(
    tex: Image.Image,
    out_size: int,
    p00: tuple[float, float],
    p10: tuple[float, float],
    p01: tuple[float, float],
    p11: tuple[float, float],
    src_box: tuple[float, float, float, float] | None = None,
) -> Image.Image:
    w, h = tex.size
    u0, v0, u1, v1 = src_box if src_box else (0.0, 0.0, float(w), float(h))
    coeffs = solve_affine((p00, p10, p01), ((u0, v0), (u1, v0), (u0, v1)))
    warped = tex.transform(
        (out_size, out_size),
        Image.Transform.AFFINE,
        coeffs,
        resample=Image.Resampling.NEAREST,
    )
    mask = Image.new("L", (out_size, out_size), 0)
    ImageDraw.Draw(mask).polygon([p00, p10, p11, p01], fill=255)
    out = Image.new("RGBA", (out_size, out_size), (0, 0, 0, 0))
    out.paste(warped, (0, 0), mask)
    return out


def render_iso_box(
    side_rel: str,
    out_size: int,
    height_ratio: float = 1.0,
    inset: float = 0.0,
) -> Image.Image:
    """Render an authentic 3D isometric Minecraft block (height_ratio=1.0) or pressure plate."""
    top_rel = TOP_TEXTURE_OVERRIDES.get(side_rel, side_rel)
    tex_top = shade_image(load_tex16(top_rel), 1.00)
    tex_left = shade_image(load_tex16(side_rel), 0.80)
    tex_right = shade_image(load_tex16(side_rel), 0.62)

    # Minecraft GUI isometric projection:
    # dx = half-width of isometric cube, dy = vertical diamond rise, h = vertical side height
    margin = 3.0 + inset * (out_size * 0.08)
    dx = (out_size - 2.0 * margin) * 0.5
    dy = dx * 0.50  # classic crisp 2:1 pixel-art isometric ratio!
    side_h = dx * 1.12 * height_ratio

    total_h = 2.0 * dy + side_h
    cx = out_size * 0.5
    top_y = (out_size - total_h) * 0.5

    # Cube vertices
    v_top = (cx, top_y)
    v_left_top = (cx - dx, top_y + dy)
    v_right_top = (cx + dx, top_y + dy)
    v_mid_top = (cx, top_y + 2.0 * dy)
    v_left_bot = (cx - dx, top_y + dy + side_h)
    v_right_bot = (cx + dx, top_y + dy + side_h)
    v_mid_bot = (cx, top_y + 2.0 * dy + side_h)

    # For thin pressure plates, crop the bottom strip of the side texture cleanly
    side_src_box = (0.0, 16.0 * (1.0 - height_ratio), 16.0, 16.0) if height_ratio < 0.99 else None
    top_src_box = (1.0, 1.0, 15.0, 15.0) if height_ratio < 0.99 else None

    canvas = Image.new("RGBA", (out_size, out_size), (0, 0, 0, 0))
    canvas = Image.alpha_composite(
        canvas,
        warp_face(tex_left, out_size, v_left_top, v_mid_top, v_left_bot, v_mid_bot, side_src_box),
    )
    canvas = Image.alpha_composite(
        canvas,
        warp_face(tex_right, out_size, v_mid_top, v_right_top, v_mid_bot, v_right_bot, side_src_box),
    )
    canvas = Image.alpha_composite(
        canvas,
        warp_face(tex_top, out_size, v_top, v_right_top, v_left_top, v_mid_top, top_src_box),
    )
    return canvas


def apply_glint(sprite: Image.Image) -> Image.Image:
    w, h = sprite.size
    shimmer = Image.new("RGBA", (w, h), (168, 92, 245, 34))
    sd = ImageDraw.Draw(shimmer)
    step = max(22, w // 3)
    for i in range(-w, w * 2, step):
        sd.line([(i, 0), (i + w, h)], fill=(224, 170, 255, 58), width=max(6, w // 9))
    alpha = sprite.getchannel("A")
    shimmer_a = shimmer.getchannel("A")
    masked_a = Image.composite(shimmer_a, Image.new("L", (w, h), 0), alpha)
    shimmer.putalpha(masked_a)
    return Image.alpha_composite(sprite, shimmer)


def load_sprite(
    rel_path: str,
    size: int = SLOT_INNER,
    is_block: bool = False,
    is_plate: bool = False,
    glint: bool = False,
) -> Image.Image:
    if is_plate:
        sprite = render_iso_box(rel_path, size, height_ratio=0.14, inset=0.4)
    elif is_block:
        sprite = render_iso_box(rel_path, size, height_ratio=1.0, inset=0.0)
    else:
        raw = load_tex16(rel_path)
        sprite = raw.resize((size, size), Image.Resampling.NEAREST)

    if glint:
        sprite = apply_glint(sprite)
    return sprite


def draw_panel(draw: ImageDraw.ImageDraw, x0: int, y0: int, x1: int, y1: int) -> None:
    draw.rectangle([x0, y0, x1, y1], fill=BG_PANEL, outline=OUTLINE, width=3)
    draw.line([(x0 + 3, y0 + 3), (x1 - 4, y0 + 3)], fill=BORDER_LIGHT, width=3)
    draw.line([(x0 + 3, y0 + 3), (x0 + 3, y1 - 4)], fill=BORDER_LIGHT, width=3)
    draw.line([(x0 + 4, y1 - 3), (x1 - 3, y1 - 3)], fill=BORDER_DARK, width=3)
    draw.line([(x1 - 3, y0 + 4), (x1 - 3, y1 - 3)], fill=BORDER_DARK, width=3)


def draw_slot(draw: ImageDraw.ImageDraw, x: int, y: int, size: int = SLOT_SIZE) -> None:
    draw.rectangle([x, y, x + size - 1, y + size - 1], fill=SLOT_BG)
    draw.line([(x, y), (x + size - 2, y)], fill=SLOT_TOP_SHADOW, width=3)
    draw.line([(x, y), (x, y + size - 2)], fill=SLOT_TOP_SHADOW, width=3)
    draw.line([(x + 1, y + size - 1), (x + size - 1, y + size - 1)], fill=SLOT_BOT_LIGHT, width=3)
    draw.line([(x + size - 1, y + 1), (x + size - 1, y + size - 1)], fill=SLOT_BOT_LIGHT, width=3)


def draw_arrow(draw: ImageDraw.ImageDraw, cx: int, cy: int) -> None:
    body = [
        (cx - 24, cy - 8),
        (cx + 4, cy - 8),
        (cx + 4, cy - 18),
        (cx + 26, cy),
        (cx + 4, cy + 18),
        (cx + 4, cy + 8),
        (cx - 24, cy + 8),
    ]
    draw.polygon(body, fill=(132, 132, 138, 255), outline=(72, 72, 78, 255))


def render_recipe_card(
    title: str,
    subtitle: str,
    badge_text: str,
    grid: list[list[tuple[str, bool, bool] | None]],
    output: tuple[str, bool, bool],
    output_count: int = 1,
    footer: str = "",
) -> Image.Image:
    w, h = 540, 386
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    draw_panel(draw, 0, 0, w - 1, h - 1)

    draw.text((22, 18), title, font=FONT_TITLE, fill=TITLE_COLOR)
    draw.text((22, 46), subtitle, font=FONT_SUB, fill=SUBTITLE_COLOR)

    bbox = draw.textbbox((0, 0), badge_text, font=FONT_BADGE)
    bw = (bbox[2] - bbox[0]) + 22
    bh = 30
    bx1 = w - 22
    bx0 = bx1 - bw
    by0 = 18
    draw.rounded_rectangle([bx0, by0, bx1, by0 + bh], radius=6, fill=BADGE_BG, outline=BADGE_BORDER, width=2)
    draw.text((bx0 + 11, by0 + 5), badge_text, font=FONT_BADGE, fill=BADGE_ACCENT)

    gx0, gy0 = 26, 82
    for row in range(3):
        for col in range(3):
            sx = gx0 + col * (SLOT_SIZE + GRID_GAP)
            sy = gy0 + row * (SLOT_SIZE + GRID_GAP)
            draw_slot(draw, sx, sy)
            cell = grid[row][col]
            if cell is not None:
                rel, is_blk, is_plt = cell
                sp = load_sprite(rel, size=SLOT_INNER, is_block=is_blk, is_plate=is_plt, glint=False)
                img.alpha_composite(sp, (sx + SLOT_PAD, sy + SLOT_PAD))

    grid_right = gx0 + 3 * SLOT_SIZE + 2 * GRID_GAP
    grid_mid_y = gy0 + (3 * SLOT_SIZE + 2 * GRID_GAP) // 2
    draw_arrow(draw, grid_right + 44, grid_mid_y)

    out_size = 96
    ox = grid_right + 90
    oy = grid_mid_y - out_size // 2
    draw_slot(draw, ox, oy, size=out_size)
    out_rel, out_blk, out_plt = output
    out_sp = load_sprite(out_rel, size=80, is_block=out_blk, is_plate=out_plt, glint=False)
    img.alpha_composite(out_sp, (ox + 8, oy + 8))

    if output_count > 1:
        ct = str(output_count)
        draw.text((ox + out_size - 24, oy + out_size - 32), ct, font=FONT_COUNT, fill=(28, 28, 28, 255))
        draw.text((ox + out_size - 26, oy + out_size - 34), ct, font=FONT_COUNT, fill=(255, 255, 255, 255))

    if footer:
        fy0 = h - 46
        draw.rounded_rectangle([22, fy0, w - 22, h - 14], radius=6, fill=BADGE_BG, outline=(72, 66, 94, 255), width=2)
        f_size = 13
        f_font = FONT_SMALL
        max_w = w - 68
        while f_size > 10:
            fb = draw.textbbox((0, 0), footer, font=f_font)
            if (fb[2] - fb[0]) <= max_w:
                break
            f_size -= 1
            f_font = load_font(f_size, bold=False)
        fb = draw.textbbox((0, 0), footer, font=f_font)
        ty = fy0 + (32 - (fb[3] - fb[1])) // 2 - fb[1]
        draw.text((34, ty), footer, font=f_font, fill=BADGE_TEXT)

    return img


OBELISKS = [
    ("Stone Brick Obelisk", "1 / 20", "block/stone_bricks", "block/chiseled_stone_bricks", "Stone Bricks"),
    ("Mossy Ruins Obelisk", "2 / 20", "block/mossy_cobblestone", "block/mossy_stone_bricks", "Mossy Cobblestone"),
    ("Deepslate Obelisk", "3 / 20", "block/deepslate_bricks", "block/chiseled_deepslate", "Deepslate Bricks"),
    ("Tuff Obelisk", "4 / 20", "block/tuff_bricks", "block/chiseled_tuff_bricks", "Tuff Bricks"),
    ("Copper Obelisk", "5 / 20", "block/cut_copper", "block/chiseled_copper", "Waxed Cut Copper"),
    ("Oxidized Copper Obelisk", "6 / 20", "block/oxidized_cut_copper", "block/oxidized_chiseled_copper", "Waxed Oxidized Cut Copper"),
    ("Sandstone Obelisk", "7 / 20", "block/cut_sandstone", "block/chiseled_sandstone", "Cut Sandstone"),
    ("Red Sandstone Obelisk", "8 / 20", "block/cut_red_sandstone", "block/chiseled_red_sandstone", "Cut Red Sandstone"),
    ("Resin Obelisk", "9 / 20", "block/resin_bricks", "block/chiseled_resin_bricks", "Resin Bricks"),
    ("Ocean Obelisk", "10 / 20", "block/prismarine_bricks", "block/dark_prismarine", "Prismarine Bricks"),
    ("Mud Brick Obelisk", "11 / 20", "block/packed_mud", "block/mud_bricks", "Packed Mud"),
    ("Frost Obelisk", "12 / 20", "block/packed_ice_bricks", "block/chiseled_packed_ice", "Packed Ice Bricks"),
    ("Calcite Obelisk", "13 / 20", "block/polished_calcite_bricks", "block/calcite_pillar_side", "Polished Calcite Bricks"),
    ("Cinnabar Obelisk", "14 / 20", "block/cinnabar_bricks", "block/chiseled_cinnabar", "Cinnabar Bricks"),
    ("Sulfur Obelisk", "15 / 20", "block/sulfur_bricks", "block/chiseled_sulfur", "Sulfur Bricks"),
    ("Quartz Obelisk", "16 / 20", "block/quartz_pillar_side", "block/chiseled_quartz_block", "Quartz Pillar"),
    ("Blackstone Obelisk", "17 / 20", "block/polished_blackstone_bricks", "block/chiseled_polished_blackstone", "Polished Blackstone Bricks"),
    ("Nether Brick Obelisk", "18 / 20", "block/nether_bricks", "block/chiseled_nether_bricks", "Nether Bricks"),
    ("Soulshale Obelisk", "19 / 20", "block/polished_basalt_side", "block/chiseled_soulshale", "Polished Basalt"),
    ("End Obelisk", "20 / 20", "block/end_stone_bricks", "block/purpur_pillar_side", "End Stone Bricks"),
]

OBSIDIAN = ("block/obsidian", True, False)
AMETHYST = ("item/amethyst_shard", False, False)
ENDER_EYE = ("item/ender_eye", False, False)
ENDER_PEARL = ("item/ender_pearl", False, False)
LODESTONE = ("block/lodestone_side", True, False)

ws_frames = []
for name, idx_label, base_tex, out_tex, base_label in OBELISKS:
    base = (base_tex, True, False)
    top = (out_tex, True, False)
    grid = [
        [None, top, None],
        [base, ENDER_PEARL, base],
        [OBSIDIAN, LODESTONE, OBSIDIAN],
    ]
    frame = render_recipe_card(
        title=name,
        subtitle="Shaped Crafting  •  Building Tab (Grouped)",
        badge_text=idx_label,
        grid=grid,
        output=(out_tex, True, False),
        output_count=1,
        footer=f"1x Chiseled Top + 2x {base_label} + 1x Ender Pearl + 2x Obsidian + 1x Lodestone",
    )
    ws_frames.append(frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=255))

ws_gif = OUT_DIR / "waystones-variants.gif"
ws_frames[0].save(ws_gif, save_all=True, append_images=ws_frames[1:], duration=1200, loop=0, optimize=True)
print("Generated", ws_gif)

PLATES = [
    ("Stone Link Plate", "1 / 17", "block/stone"),
    ("Blackstone Link Plate", "2 / 17", "block/polished_blackstone"),
    ("Iron Link Plate", "3 / 17", "block/iron_block"),
    ("Gold Link Plate", "4 / 17", "block/gold_block"),
    ("Oak Link Plate", "5 / 17", "block/oak_planks"),
    ("Spruce Link Plate", "6 / 17", "block/spruce_planks"),
    ("Birch Link Plate", "7 / 17", "block/birch_planks"),
    ("Jungle Link Plate", "8 / 17", "block/jungle_planks"),
    ("Acacia Link Plate", "9 / 17", "block/acacia_planks"),
    ("Dark Oak Link Plate", "10 / 17", "block/dark_oak_planks"),
    ("Mangrove Link Plate", "11 / 17", "block/mangrove_planks"),
    ("Cherry Link Plate", "12 / 17", "block/cherry_planks"),
    ("Pale Oak Link Plate", "13 / 17", "block/pale_oak_planks"),
    ("Poplar Link Plate", "14 / 17", "block/poplar_planks"),
    ("Bamboo Link Plate", "15 / 17", "block/bamboo_planks"),
    ("Crimson Link Plate", "16 / 17", "block/crimson_planks"),
    ("Warped Link Plate", "17 / 17", "block/warped_planks"),
]

REDSTONE = ("item/redstone", False, False)
wp_frames = []
for name, idx_label, plate_tex in PLATES:
    plate_item = (plate_tex, False, True)
    grid = [
        [None, ENDER_PEARL, None],
        [REDSTONE, plate_item, REDSTONE],
        [None, None, None],
    ]
    frame = render_recipe_card(
        title=name,
        subtitle="Shaped Crafting  •  Redstone Tab  •  Sneak + right-click to link",
        badge_text=idx_label,
        grid=grid,
        output=(plate_tex, False, True),
        output_count=1,
        footer="1x Ender Pearl + 2x Redstone + 1x matching vanilla pressure plate",
    )
    wp_frames.append(frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=255))

wp_gif = OUT_DIR / "warp-plates-variants.gif"
wp_frames[0].save(wp_gif, save_all=True, append_images=wp_frames[1:], duration=1200, loop=0, optimize=True)
print("Generated", wp_gif)

GOLD_INGOT = ("item/gold_ingot", False, False)
COPPER_INGOT = ("item/copper_ingot", False, False)
COMPASS = ("item/compass_16", False, False)
LAPIS = ("item/lapis_lazuli", False, False)

cards = [
    render_recipe_card(
        title="Lodestar",
        subtitle="Shaped  •  Reusable (Cooldown)",
        badge_text="Misc Tab",
        grid=[
            [GOLD_INGOT, ENDER_EYE, GOLD_INGOT],
            [AMETHYST, COMPASS, AMETHYST],
            [GOLD_INGOT, OBSIDIAN, GOLD_INGOT],
        ],
        output=COMPASS,
        output_count=1,
        footer="Right-click anywhere to open your Obelisks",
    ),
    render_recipe_card(
        title="Gilded Eye",
        subtitle="Shaped  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [LAPIS, GOLD_INGOT, LAPIS],
            [GOLD_INGOT, ENDER_EYE, GOLD_INGOT],
            [LAPIS, GOLD_INGOT, LAPIS],
        ],
        output=ENDER_EYE,
        output_count=1,
        footer="Opens Obelisks anywhere with zero XP cost",
    ),
    render_recipe_card(
        title="Recall Shard (x2)",
        subtitle="Shaped  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [None, AMETHYST, None],
            [AMETHYST, ENDER_PEARL, AMETHYST],
            [None, AMETHYST, None],
        ],
        output=AMETHYST,
        output_count=2,
        footer="Returns directly to your last used Obelisk",
    ),
    render_recipe_card(
        title="Bound Pearl (x2)",
        subtitle="Shaped  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [None, COPPER_INGOT, None],
            [COPPER_INGOT, ENDER_PEARL, COPPER_INGOT],
            [None, COPPER_INGOT, None],
        ],
        output=ENDER_PEARL,
        output_count=2,
        footer="Sneak + right-click an Obelisk to bind target",
    ),
]

pad = 18
sheet = Image.new("RGBA", (540 * 2 + pad * 3, 386 * 2 + pad * 3), (24, 24, 34, 255))
for card, pos in zip(
    cards,
    [(pad, pad), (540 + pad * 2, pad), (pad, 386 + pad * 2), (540 + pad * 2, 386 + pad * 2)],
):
    sheet.alpha_composite(card, pos)
travel_png = OUT_DIR / "travel-items.png"
sheet.save(travel_png, "PNG", optimize=True)
print("Generated", travel_png)
