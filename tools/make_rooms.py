#!/usr/bin/env python3
"""Makes the pictures of the training rooms (crates/core/assets/rooms) from the original art, which is larger.

    tools/make_rooms.py dojo FOLDER            the four HD layers of the dojo: 01-mountains.png ... 04-floor.png
    tools/make_rooms.py gym WALL HANGING PROPS SIGNS FLOOR    the layers of the gym, of 2000x1125
    tools/make_rooms.py square CITY THINGS FLOOR LAMPS    those of the city square, with the same size

It needs Pillow. Each picture has up to 256 colors and is as tall as all that the view can show: 224 rows, and 16 more at
the top for when it goes up. The feet of the players are in the row 216. The first color is nothing.
"""

import sys
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "crates/core/assets/rooms"
HEIGHT, FEET = 240, 216
# Every point of the board is narrower than tall: 384x224 of them are a picture of 4:3.
NARROW = (4 / 3) / (384 / 224)


def scaled(art, size, box):
    """A part of the art with another size. What is seen through does not stain the edges."""
    return art.convert("RGBa").resize(size, Image.LANCZOS, box=box).convert("RGBA")


def rows(art, width, parts):
    """Each part is the first and the last row of the art, and those where they go."""
    out = Image.new("RGBA", (width, HEIGHT))
    for (top, bottom), (first, last) in parts:
        # Only what is inside.
        scale = (bottom - top) / (last - first)
        start, end = max(first, 0), min(last, HEIGHT)
        box = (0, top + (start - first) * scale, art.width, top + (end - first) * scale)
        out.paste(scaled(art, (width, end - start), box), (0, start))
    return out


def save(name, art):
    solid = art.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0)
    # What is not seen takes no colors: it is as something that is.
    colors = art.convert("RGB")
    seen = Image.new("RGB", art.size, colors.resize((1, 1)).getpixel((0, 0)))
    seen.paste(colors, mask=solid)
    few = seen.quantize(255, Image.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE)
    palette = few.getpalette()[: 255 * 3]
    places = few.point(lambda place: min(place + 1, 255))
    out = Image.new("P", art.size, 0)
    out.putpalette([0, 0, 0] + palette)
    out.paste(places, mask=solid)
    OUT.mkdir(parents=True, exist_ok=True)
    out.save(OUT / f"{name}.png", optimize=True)
    print(name, art.size, (OUT / f"{name}.png").stat().st_size)


def dojo(folder):
    names = ["01-mountains", "02-garden", "03-dojo", "04-floor"]
    for name in names:
        art = Image.open(Path(folder) / f"{name}.png").convert("RGBA")
        row = art.height / 224
        # The ceiling is taller, as the view goes up. The rest goes to where the feet are.
        lower = FEET - 184
        parts = [((0, 36 * row), (0, 36 + lower)), ((36 * row, art.height), (36 + lower, 224 + lower))]
        save(f"dojo-{name[3:]}", rows(art, 896, parts))


def gym(wall, hanging, props, signs, floor):
    wall, hanging, props, signs, floor = [
        Image.open(path).convert("RGBA") for path in (wall, hanging, props, signs, floor)
    ]
    # The wall moves half as much as the floor, so it is as wide as the wide view and half of the way.
    base, corner = 16 + 140, 726
    back = wall.copy()
    beams = hanging.copy()
    beams.paste((0, 0, 0, 0), (0, 0, 232, 1125))
    beams.paste((0, 0, 0, 0), (1768, 0, 2000, 1125))
    # The papers are left out: the bags and the ring hide them.
    for paper in [(440, 500, 556, 620), (1440, 510, 1562, 614)]:
        signs.paste((0, 0, 0, 0), paper)
    for layer in (signs, beams):
        back.alpha_composite(layer)
    width = 512 + 192
    tall = width / 2000 * NARROW
    top = corner - base / tall
    parts = [((top, 1125), (0, base + round((1125 - corner) * tall)))]
    save("gym-wall", rows(back, width, parts))
    # What stands by the wall is also over the floor.
    save("gym-things", rows(props, width, parts))
    # What is on the floor goes where the floor is, which is not as deep in the picture as in the art.
    feet = 1000
    deep = (FEET - base) / (feet - corner)
    save("gym-floor", rows(floor, 896, [((corner, 1125), (base, base + round((1125 - corner) * deep)))]))
    # The columns stand where the players cannot go any farther.
    columns = Image.new("RGBA", hanging.size)
    for box in [(100, 0, 232, 735), (86, 730, 246, 850), (1768, 0, 1900, 735), (1754, 730, 1914, 850)]:
        columns.paste(hanging.crop(box), box[:2])
    tall = 896 / 2000 * NARROW
    foot = base + round((846 - corner) * deep)
    save("gym-columns", rows(columns, 896, [((846 - foot / tall, 846), (0, foot))]))


def square(city, things, floor, lamps):
    city, things, floor, lamps = [
        Image.open(path).convert("RGBA") for path in (city, things, floor, lamps)
    ]
    # Where the pavement of the city ends, and the ground that the players walk on starts.
    curb, base, feet, end = 878, 174, 1000, 1117
    width = 512 + 192
    tall = width / 2000 * NARROW
    save("square-city", rows(city, width, [((curb - base / tall, 1125), (0, base + round((1125 - curb) * tall)))]))
    # The numbers at the front have to be seen, so what is there is lower than it was.
    save("square-floor", rows(floor, 896, [((curb, feet), (base, FEET)), ((feet, end), (FEET, HEIGHT))]))

    def ground(foot):
        return base + round((foot - curb) * (FEET - base) / (feet - curb))

    def standing(art, foot, tall):
        """Something with its foot in this row of the art, on the ground."""
        row = ground(foot)
        return rows(art, 896, [((foot - row / tall, foot), (0, row))])

    tall = 896 / 2000 * NARROW
    front = standing(things, 938, tall)
    # Not as tall as they were, for their lights to be seen.
    front.alpha_composite(standing(lamps, 938, 0.3))
    save("square-things", front)


if __name__ == "__main__":
    kinds = {"dojo": dojo, "gym": gym, "square": square}
    if len(sys.argv) < 3 or sys.argv[1] not in kinds:
        sys.exit(__doc__)
    kinds[sys.argv[1]](*sys.argv[2:])
