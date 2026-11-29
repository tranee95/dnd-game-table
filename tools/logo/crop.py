"""Crop B_alpha.png to its visible pixels and fix its alpha for Bevy.

Usage: python crop.py <out.png>

Bevy blends in linear light, browsers in sRGB, so a faint glow drawn in the browser comes
out as a hard bright oval in the program. Over the dark backgrounds the logo lies on, a
pixel looks the same if its alpha a becomes lin(a * c) / lin(c), c being its brightest
colour channel.
"""
import sys

from PIL import Image


def lin(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


im = Image.open("B_alpha.png").convert("RGBA")
box = im.split()[3].point(lambda v: 255 if v > 0 else 0).getbbox()
im = im.crop(box)
px = im.load()
for y in range(im.height):
    for x in range(im.width):
        r, g, b, a = px[x, y]
        if 0 < a < 255:
            c = max(r, g, b) / 255
            if c > 0:
                a = round(255 * lin(a / 255 * c) / lin(c))
            px[x, y] = (r, g, b, a)
im.save(sys.argv[1], optimize=True)
