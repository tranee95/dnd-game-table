"""Cut seamless cell textures out of DnDavid's free battle maps.

Usage: python make_pack.py <maps_dir> <out_dir>
Every material is a crop of one map, rescaled to 64 px per 5 ft cell,
flattened (baked-in lighting removed) and made tileable.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

Image.MAX_IMAGE_PIXELS = None
CELL = 64

# id: (map file, crop box, source px per cell or None for ~64, kind, name, flatten radius)
MATERIALS = {
    # bright
    "wood_warm": ("Guild Hall 2 (DnDavid).jpg", (900, 1400, 1156, 1556), None, "floor", "Светлые доски", 24),
    "wood_court": ("Court Room [25x25] (DnDavid).jpg", (1300, 1100, 1556, 1330), 2048 / 25, "floor", "Дощатый пол", 24),
    "wood_carved": ("Headmasters Room at the Wizard Academy [18x17] (DnDavid).jpg", (1000, 550, 1256, 760), 2048 / 18, "floor", "Резное дерево", 30),
    "rug_blue": ("Headmasters Room at the Wizard Academy [18x17] (DnDavid).jpg", (1500, 700, 1756, 956), 2048 / 18, "floor", "Синий ковёр", 30),
    "wall_sandstone": ("Four Skulls (DnDavid).jpg", (300, 28, 812, 88), None, "wall", "Песчаник", 0),
    "meadow": ("Mothers Care Home [43x30] (DnDavid).jpg", (750, 1250, 1006, 1440), 2048 / 43, "outside", "Луг", 30),
    "grass": ("The Wolf Mothers Den Underground [40x40] (DnDavid).jpg", (1700, 1800, 1956, 2040), 2048 / 40, "outside", "Трава", 30),
    "water": ("Renovated Bandit Hideout Level 2.jpg", (150, 300, 406, 556), None, "outside", "Вода", 30),
    # neutral
    "stone_tiles": ("Anubis Tomb (DnDavid).jpg", (700, 1300, 956, 1556), None, "floor", "Каменная плитка", 24),
    "cobble": ("GuildHall Second Floor [32x24] (DnDavid).jpg", (1300, 1180, 1556, 1436), 2048 / 32, "floor", "Булыжник", 24),
    "wood_grey": ("Swift Justice Jail (DnDavid).jpg", (940, 20, 1196, 276), None, "floor", "Старые доски", 12),
    "wall_grey": ("Giants Tomb[30x34] (DnDavid).jpg", (1000, 0, 1512, 96), 3628 / 30, "wall", "Серый камень", 0),
    "rock_brown": ("Guild Hall 2 Basement.jpg", (0, 1280, 256, 1536), None, "outside", "Скала", 40),
    "dirt": ("Ruined Auditorium [40x40] (DnDavid).jpg", (700, 1900, 956, 2030), 2048 / 40, "outside", "Земля", 30),
    # grim
    "bricks_dark": ("The Thing In The Basement (DnDavid).jpg", (1450, 470, 1706, 726), None, "floor", "Тёмная кладка", 24),
    "cave_floor": ("Larkans Camp Ground Floor [20x20] (DnDavid).jpg", (300, 1500, 556, 1756), 2048 / 20, "floor", "Пол пещеры", 30),
    "swamp": ("Cult Of The Bodak (DnDavid).jpg", (300, 1500, 556, 1756), None, "outside", "Болото", 30),
    "wall_moss": ("Swift Justice Jail (DnDavid).jpg", (20, 385, 276, 449), None, "wall", "Мшистый камень", 0),
    "rock_grey": ("The Wolf Mothers Den Underground [40x40] (DnDavid).jpg", (1300, 1500, 1556, 1756), 2048 / 40, "outside", "Серая скала", 30),
    "earth_dark": ("Noble House Basement (DnDavid).jpg", (20, 1600, 276, 1856), None, "outside", "Тьма", 30),
}

THEMES = {
    "bright": ("Светлая: таверна и дом", ["wood_warm", "wood_court", "wood_carved", "rug_blue"], ["wall_sandstone"], ["meadow", "grass", "water"]),
    "neutral": ("Нейтральная: каменное подземелье", ["stone_tiles", "cobble", "wood_grey"], ["wall_grey"], ["rock_brown", "dirt"]),
    "grim": ("Мрачная: склеп и пещера", ["bricks_dark", "cave_floor"], ["wall_moss"], ["swamp", "rock_grey", "earth_dark"]),
}


def wrap_blur(a, r):
    h, w = a.shape[:2]
    big = np.tile(a, (3, 3, 1)).clip(0, 255).astype(np.uint8)
    b = np.asarray(Image.fromarray(big).filter(ImageFilter.GaussianBlur(r)), np.float32)
    return b[h : 2 * h, w : 2 * w]


def flatten(a, r):
    b = wrap_blur(a, r)
    return a / (b + 1) * b.mean((0, 1))


def seamless(a, band=20):
    h, w = a.shape[:2]
    rolled = np.roll(np.roll(a, h // 2, 0), w // 2, 1)
    dy = np.minimum(np.arange(h), h - 1 - np.arange(h))[:, None]
    dx = np.minimum(np.arange(w), w - 1 - np.arange(w))[None, :]
    wgt = np.clip(np.minimum(dy, dx) / band, 0, 1)[..., None]
    return a * wgt + rolled * (1 - wgt)


def wall_tile(strip):
    """Stack a horizontal wall strip into a block of masonry rows."""
    h, w = strip.shape[:2]
    rows = []
    for i in range(max(2, -(-256 // h))):
        rows.append(np.roll(strip, (i % 2) * (w // 3), 1))
    tile = np.concatenate(rows, 0)
    return seamless(tile, 12)


def cut(maps, mid):
    f, box, ppc, kind, _, rad = MATERIALS[mid]
    im = Image.open(maps / f).convert("RGB").crop(box)
    scale = CELL / ppc if ppc else 1.0
    if abs(scale - 1) > 0.02:
        im = im.resize((round(im.size[0] * scale), round(im.size[1] * scale)), Image.LANCZOS)
    a = np.asarray(im, np.float32)
    if kind == "wall":
        a = flatten(a, 40) if a.shape[1] > 80 else a
        return wall_tile(a)
    if rad:
        a = flatten(a, rad)
    return seamless(a)


def snap(t):
    """Resize so both sides are whole cells: the app cuts one cell per sprite."""
    h, w = t.shape[:2]
    nh, nw = max(CELL, round(h / CELL) * CELL), max(CELL, round(w / CELL) * CELL)
    if (nh, nw) == (h, w):
        return t
    im = Image.fromarray(t.clip(0, 255).astype(np.uint8)).resize((nw, nh), Image.LANCZOS)
    return np.asarray(im, np.float32)


def main():
    maps, out = Path(sys.argv[1]), Path(sys.argv[2])
    (out / "textures").mkdir(parents=True, exist_ok=True)
    for mid in MATERIALS:
        t = snap(cut(maps, mid)).clip(0, 255).astype(np.uint8)
        Image.fromarray(t).save(out / "textures" / f"{mid}.png", optimize=True)
        print(mid, t.shape)


if __name__ == "__main__":
    main()
