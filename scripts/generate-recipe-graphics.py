#!/usr/bin/env python3
"""Generate pixel-perfect Minecraft Crafting Table recipe graphics & animated GIFs
for StonyWaystones using real 3D isometric Minecraft block & plate renders from
vanilla 26.4.1 textures.
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

TEX_ROOT = Path(
    "/var/home/restlessstone/.local/share/horizon-launcher/versions/"
    "nightly-2026-12-29-fbf1ec3/.local/horizon-client/26.4.1/assets/minecraft/textures"
)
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
    "block/chiseled_sandstone": "block/sandstone_top",
    "block/red_sandstone": "block/red_sandstone_top",
    "block/chiseled_red_sandstone": "block/red_sandstone_top",
    "block/quartz_block_side": "block/quartz_block_top",
    "block/chiseled_quartz_block": "block/chiseled_quartz_block_top",
    "block/chiseled_tuff_bricks": "block/chiseled_tuff_bricks_top",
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


def draw_slot(draw: ImageDraw.ImageDraw, x: int, y: int, size: int = SLOT_SIZE, highlight: bool = False) -> None:
    bg = (152, 142, 168, 255) if highlight else SLOT_BG
    draw.rectangle([x, y, x + size - 1, y + size - 1], fill=bg)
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
    draw_slot(draw, ox, oy, size=out_size, highlight=True)
    out_rel, out_blk, out_plt = output
    out_sp = load_sprite(out_rel, size=80, is_block=out_blk, is_plate=out_plt, glint=True)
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


WAYSTONES = [
    ("Stone Brick Waystone", "1 / 12", "block/stone_bricks", "block/chiseled_stone_bricks", "3x Stone Bricks"),
    ("Andesite Waystone", "2 / 12", "block/andesite", "block/lodestone_side", "3x Andesite"),
    ("Sandstone Waystone", "3 / 12", "block/sandstone", "block/chiseled_sandstone", "3x Sandstone"),
    ("Red Sandstone Waystone", "4 / 12", "block/red_sandstone", "block/chiseled_red_sandstone", "3x Red Sandstone"),
    ("Mossy Waystone", "5 / 12", "block/mossy_stone_bricks", "block/mossy_stone_bricks", "3x Mossy Stone Bricks"),
    ("Deepslate Waystone", "6 / 12", "block/cobbled_deepslate", "block/chiseled_deepslate", "3x Cobbled Deepslate"),
    ("Nether Brick Waystone", "7 / 12", "block/nether_bricks", "block/chiseled_nether_bricks", "3x Nether Bricks"),
    ("Blackstone Waystone", "8 / 12", "block/polished_blackstone_bricks", "block/chiseled_polished_blackstone", "3x Polished Blackstone Bricks"),
    ("Prismarine Waystone", "9 / 12", "block/prismarine_bricks", "block/dark_prismarine", "3x Prismarine Bricks"),
    ("Quartz Waystone", "10 / 12", "block/quartz_block_side", "block/chiseled_quartz_block", "3x Block of Quartz"),
    ("Copper Waystone", "11 / 12", "block/copper_block", "block/chiseled_copper", "3x Block of Copper (Waxed)"),
    ("Tuff Waystone", "12 / 12", "block/tuff", "block/chiseled_tuff_bricks", "3x Tuff"),
]

AMETHYST = ("item/amethyst_shard", False, False)
ENDER_EYE = ("item/ender_eye", False, False)
ENDER_PEARL = ("item/ender_pearl", False, False)
LODESTONE = ("block/lodestone_side", True, False)

ws_frames = []
for name, idx_label, base_tex, out_tex, base_label in WAYSTONES:
    base = (base_tex, True, False)
    grid = [
        [None, AMETHYST, None],
        [ENDER_EYE, LODESTONE, ENDER_EYE],
        [base, base, base],
    ]
    frame = render_recipe_card(
        title=name,
        subtitle="Shaped Crafting  •  Building Tab (Grouped)",
        badge_text=idx_label,
        grid=grid,
        output=(out_tex, True, False),
        output_count=1,
        footer=f"1x Amethyst Shard + 2x Eye of Ender + 1x Lodestone + {base_label}",
    )
    ws_frames.append(frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=255))

ws_gif = OUT_DIR / "waystones-variants.gif"
ws_frames[0].save(ws_gif, save_all=True, append_images=ws_frames[1:], duration=1350, loop=0, optimize=True)
print("Generated", ws_gif)

PLATES = [
    ("Blackstone Warp Plate", "1 / 8", "block/polished_blackstone", True, "block/polished_blackstone", "5x Polished Blackstone"),
    ("Stone Warp Plate", "2 / 8", "block/stone", True, "block/stone", "5x Stone"),
    ("Gold Warp Plate", "3 / 8", "item/gold_ingot", False, "block/gold_block", "5x Gold Ingot"),
    ("Iron Warp Plate", "4 / 8", "item/iron_ingot", False, "block/iron_block", "5x Iron Ingot"),
    ("Oak Warp Plate", "5 / 8", "block/oak_planks", True, "block/oak_planks", "5x Oak Planks"),
    ("Spruce Warp Plate", "6 / 8", "block/spruce_planks", True, "block/spruce_planks", "5x Spruce Planks"),
    ("Crimson Warp Plate", "7 / 8", "block/crimson_planks", True, "block/crimson_planks", "5x Crimson Planks"),
    ("Warped Warp Plate", "8 / 8", "block/warped_planks", True, "block/warped_planks", "5x Warped Planks"),
]

wp_frames = []
for name, idx_label, ing_tex, ing_is_blk, plate_tex, ing_label in PLATES:
    ing = (ing_tex, ing_is_blk, False)
    grid = [
        [None, AMETHYST, None],
        [ing, ENDER_PEARL, ing],
        [ing, ing, ing],
    ]
    frame = render_recipe_card(
        title=name,
        subtitle="Shaped Crafting  •  Redstone Tab  •  Sneak + right-click to link",
        badge_text=idx_label,
        grid=grid,
        output=(plate_tex, False, True),
        output_count=1,
        footer=f"1x Amethyst Shard + 1x Ender Pearl + {ing_label}",
    )
    wp_frames.append(frame.convert("P", palette=Image.Palette.ADAPTIVE, colors=255))

wp_gif = OUT_DIR / "warp-plates-variants.gif"
wp_frames[0].save(wp_gif, save_all=True, append_images=wp_frames[1:], duration=1350, loop=0, optimize=True)
print("Generated", wp_gif)

DIAMOND = ("item/diamond", False, False)
GOLD_NUGGET = ("item/gold_nugget", False, False)
PAPER = ("item/paper", False, False)
COMPASS = ("item/compass_16", False, False)
LAPIS = ("item/lapis_lazuli", False, False)

cards = [
    render_recipe_card(
        title="Warp Stone",
        subtitle="Shaped  •  Reusable (Cooldown)",
        badge_text="Misc Tab",
        grid=[
            [None, AMETHYST, None],
            [AMETHYST, ENDER_EYE, AMETHYST],
            [None, DIAMOND, None],
        ],
        output=AMETHYST,
        output_count=1,
        footer="Right-click anywhere to open your Waystones",
    ),
    render_recipe_card(
        title="Warp Scroll (x3)",
        subtitle="Shaped  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [GOLD_NUGGET, AMETHYST, GOLD_NUGGET],
            [PAPER, PAPER, PAPER],
            [None, ENDER_PEARL, None],
        ],
        output=PAPER,
        output_count=3,
        footer="Opens Waystones anywhere with zero XP cost",
    ),
    render_recipe_card(
        title="Return Scroll (x3)",
        subtitle="Shapeless  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [PAPER, PAPER, PAPER],
            [ENDER_PEARL, COMPASS, None],
            [None, None, None],
        ],
        output=PAPER,
        output_count=3,
        footer="Returns directly to your last used Waystone",
    ),
    render_recipe_card(
        title="Bound Scroll (x3)",
        subtitle="Shapeless  •  Single-Use (0 XP)",
        badge_text="Scrolls",
        grid=[
            [PAPER, PAPER, PAPER],
            [ENDER_PEARL, AMETHYST, LAPIS],
            [None, None, None],
        ],
        output=PAPER,
        output_count=3,
        footer="Sneak + right-click a Waystone to bind target",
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
