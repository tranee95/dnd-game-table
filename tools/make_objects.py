"""Cut props (furniture, trees, barrels...) out of DnDavid's free battle maps.

Usage: python make_objects.py <maps_dir> <out_dir> [prop ids...]
Each prop is a box on one map. GrabCut separates it from the floor around it, the edge is
softened and the result is rescaled to 64 px per 5 ft cell, keeping transparency.
"""
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
CELL = 64

TAVERN = "Tavern Before Sudden Rift (DnDavid).jpg"
COURT = "Court Room [25x25] (DnDavid).jpg"
GUILD = "Guild Hall 2 (DnDavid).jpg"
GUILD2 = "GuildHall Second Floor [32x24] (DnDavid).jpg"
HAUNT = "Haunted House Floor 1 [30x30] (DnDavid).jpg"
BANDIT = "Renovated Bandit Hideout Level 2.jpg"
FLINN = "Flinns Townhouse 2nd Floor [23x27] (DnDavid).jpg"

# id: (map, box x0 y0 x1 y1, source px per cell, category, name, blocks movement, blocks light)
OBJECTS = {
    "table_round_chairs": (TAVERN, (1160, 636, 1336, 824), 90, "furniture", "Круглый стол со стульями", True, False),
    "table_round_four": (GUILD, (118, 834, 240, 955), 64, "furniture", "Столик на четверых", True, False),
    "table_long_chairs": (GUILD, (476, 862, 656, 1146), 64, "furniture", "Трапезный стол", True, False),
    "table_round_red": (GUILD, (1096, 562, 1232, 678), 64, "furniture", "Красный столик", True, False),
    "table_long": (HAUNT, (1160, 684, 1272, 976), 2048 / 30, "furniture", "Длинный стол", True, False),
    "table_wood_round": (HAUNT, (703, 762, 823, 881), 2048 / 30, "furniture", "Круглый стол", True, False),
    "desk": (COURT, (455, 655, 793, 742), 2048 / 25, "furniture", "Конторка", True, False),
    "bar_counter": (TAVERN, (776, 535, 1502, 592), 90, "furniture", "Стойка бара", True, False),
    "bench": (COURT, (477, 1294, 852, 1414), 2048 / 25, "furniture", "Скамья", True, False),
    "chair": (COURT, (488, 732, 577, 834), 2048 / 25, "furniture", "Стул", False, False),
    "throne": (COURT, (976, 115, 1068, 209), 2048 / 25, "furniture", "Трон", True, False),
    "stool_stump": (COURT, (324, 1462, 414, 1560), 2048 / 25, "furniture", "Табурет-пень", False, False),
    "bed": (GUILD2, (129, 148, 261, 221), 64, "furniture", "Кровать", True, False),
    "vase": (GUILD2, (378, 783, 472, 899), 64, "decor", "Кувшин", True, False),
    "cage": (COURT, (532, 399, 717, 592), 2048 / 25, "decor", "Клетка", True, False),
    "barrel": (COURT, (105, 1404, 180, 1480), 2048 / 25, "container", "Бочка", True, False),
    "barrels_row": (TAVERN, (367, 323, 655, 407), 90, "container", "Ряд бочек", True, False),
    "crate": (TAVERN, (655, 345, 720, 407), 90, "container", "Ящик", True, False),
    "crate_small": (TAVERN, (255, 338, 319, 402), 90, "container", "Ящик поменьше", True, False),
    "cauldron": (HAUNT, (1306, 1195, 1414, 1287), 2048 / 30, "container", "Котёл", True, False),
    "well": (HAUNT, (1608, 886, 1728, 980), 2048 / 30, "container", "Колодец", True, False),
    "tree_green": (FLINN, (521, 214, 815, 523), 1745 / 23, "nature", "Дерево", True, True),
    "tree_small": (FLINN, (655, 0, 852, 166), 1745 / 23, "nature", "Деревце", True, True),
    "bush": (FLINN, (0, 988, 246, 1268), 1745 / 23, "nature", "Куст", True, True),
    "rose_bush": (FLINN, (1350, 903, 1450, 986), 1745 / 23, "nature", "Розовый куст", True, False),
    "tree_dead_2": (HAUNT, (1499, 112, 1867, 501), 2048 / 30, "nature", "Корявое дерево", True, False),
    "tree_bright": (GUILD, (243, 1689, 501, 1961), 64, "nature", "Пышное дерево", True, True),
    "stump": (BANDIT, (331, 1583, 440, 1699), 64, "nature", "Пень", True, False),
    "stump_big": (BANDIT, (1024, 1659, 1151, 1794), 64, "nature", "Большой пень", True, False),
    "spikes": (BANDIT, (357, 1327, 504, 1429), 64, "obstacle", "Колья", True, False),
    "rowboat": (BANDIT, (1093, 469, 1141, 589), 64, "obstacle", "Лодка", True, False),
}

# Props GrabCut cannot separate from a floor of the same colour: their outline on the map.
POLYGONS = {
    "crate_small": [(289, 341), (315, 382), (276, 401), (253, 364)],
}


def polygon_alpha(oid, X0, Y0, shape):
    alpha = np.zeros(shape, np.uint8)
    pts = np.array([(x - X0, y - Y0) for x, y in POLYGONS[oid]], np.int32)
    cv2.fillPoly(alpha, [pts], 255)
    return alpha


def cut_object(maps, oid):
    f, box, ppc, *_ = OBJECTS[oid]
    img = cv2.imread(str(maps / f), cv2.IMREAD_COLOR)
    h, w = img.shape[:2]
    x0, y0, x1, y1 = box
    pad = max(12, int(0.15 * max(x1 - x0, y1 - y0)))
    X0, Y0, X1, Y1 = max(0, x0 - pad), max(0, y0 - pad), min(w, x1 + pad), min(h, y1 + pad)
    crop = img[Y0:Y1, X0:X1].copy()
    mask = np.zeros(crop.shape[:2], np.uint8)
    rect = (x0 - X0, y0 - Y0, x1 - x0, y1 - y0)
    bgd, fgd = np.zeros((1, 65), np.float64), np.zeros((1, 65), np.float64)
    if oid in POLYGONS:
        alpha = polygon_alpha(oid, X0, Y0, crop.shape[:2])
    else:
        cv2.grabCut(crop, mask, rect, bgd, fgd, 6, cv2.GC_INIT_WITH_RECT)
        alpha = np.where((mask == cv2.GC_FGD) | (mask == cv2.GC_PR_FGD), 255, 0).astype(np.uint8)
    # Keep the largest blobs only, close small holes, soften the edge.
    alpha = cv2.morphologyEx(alpha, cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8))
    n, labels, stats, _ = cv2.connectedComponentsWithStats(alpha)
    if n > 1:
        big = stats[1:, cv2.CC_STAT_AREA].max()
        keep = [i for i in range(1, n) if stats[i, cv2.CC_STAT_AREA] >= 0.08 * big]
        alpha = np.isin(labels, keep).astype(np.uint8) * 255
    if alpha.sum() < 0.1 * 255 * rect[2] * rect[3]:
        # GrabCut found nothing sure: fall back to an ellipse filling the box.
        alpha = np.zeros_like(alpha)
        cx, cy = rect[0] + rect[2] // 2, rect[1] + rect[3] // 2
        cv2.ellipse(alpha, (cx, cy), (rect[2] // 2, rect[3] // 2), 0, 0, 360, 255, -1)
    alpha = cv2.GaussianBlur(alpha, (5, 5), 1.2)
    rgba = np.dstack([cv2.cvtColor(crop, cv2.COLOR_BGR2RGB), alpha])
    ys, xs = np.nonzero(alpha > 8)
    rgba = rgba[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
    im = Image.fromarray(rgba, "RGBA")
    scale = CELL / ppc
    im = im.resize((max(1, round(im.size[0] * scale)), max(1, round(im.size[1] * scale))), Image.LANCZOS)
    return im


def footprint(im):
    return max(1, round(im.size[0] / CELL)), max(1, round(im.size[1] / CELL))


def main():
    maps, out = Path(sys.argv[1]), Path(sys.argv[2])
    (out / "objects").mkdir(parents=True, exist_ok=True)
    only = sys.argv[3:]
    for oid in OBJECTS:
        if only and oid not in only:
            continue
        im = cut_object(maps, oid)
        im.save(out / "objects" / f"{oid}.png", optimize=True)
        print(oid, im.size, footprint(im))


if __name__ == "__main__":
    main()
