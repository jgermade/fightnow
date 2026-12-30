#!/usr/bin/env python3
"""Makes the pictures of the training rooms (crates/core/assets/rooms) from the original art, which is larger.

    tools/make_rooms.py dojo FOLDER            the four HD layers of the dojo: 01-mountains.png ... 04-floor.png
    tools/make_rooms.py gym WALL HANGING PROPS SIGNS FLOOR    the layers of the gym, of 2000x1125
    tools/make_rooms.py square CITY THINGS FLOOR LAMPS PEOPLE...    those of the city square, with the same size,
                                               and its people, with five of them in each picture of 1500x2000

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

# Who is in the square, from back to front: the lines of the body and those of the raised arms, each one with
# half of how thick it is. They are in the art.
BACK = [
    ([(22, 733, 22, 900, 22)], [(47, 708, 45, 760, 6)]),
    ([(84, 728, 92, 765, 12)], []),
    ([(121, 725, 117, 895, 21)], [(104, 693, 102, 745, 6)]),
    ([(202, 718, 202, 900, 21)], [(244, 700, 225, 755, 8)]),
    ([(295, 725, 292, 900, 25)], [(325, 712, 330, 760, 9)]),
    ([(382, 720, 375, 900, 22)], [(357, 700, 355, 760, 9), (407, 695, 412, 730, 8)]),
    ([(459, 735, 457, 900, 16)], []),
    ([(477, 708, 480, 760, 19)], [(450, 683, 445, 730, 7)]),
    ([(550, 710, 540, 900, 22)], [(520, 692, 522, 745, 8), (605, 695, 595, 735, 7)]),
    ([(615, 730, 620, 890, 12)], []),
    ([(685, 713, 682, 765, 14)], [(645, 682, 647, 725, 8)]),
    ([(1315, 713, 1315, 765, 14)], []),
    ([(1352, 715, 1355, 730, 10)], [(1365, 682, 1371, 715, 8)]),
    ([(1385, 730, 1385, 890, 12)], []),
    ([(1450, 710, 1457, 900, 22)], [(1396, 695, 1401, 735, 7), (1482, 700, 1477, 745, 7)]),
    ([(1547, 712, 1545, 745, 18)], [(1520, 682, 1513, 720, 7)]),
    ([(1617, 722, 1622, 900, 24)], [(1640, 702, 1647, 755, 8)]),
    ([(1707, 727, 1707, 900, 24)], [(1674, 717, 1675, 755, 9)]),
    ([(1796, 717, 1795, 900, 21)], [(1755, 700, 1770, 750, 8)]),
    ([(1875, 725, 1882, 895, 21)], [(1893, 695, 1897, 750, 6)]),
    ([(1916, 725, 1915, 765, 14)], []),
    ([(1977, 730, 1977, 898, 22)], [(1951, 707, 1955, 755, 6)]),
]
FRONT = [
    ([(645, 735, 645, 898, 19)], []),
    ([(700, 733, 697, 890, 21)], [(725, 730, 722, 745, 6), (747, 720, 725, 780, 7)]),
    ([(1297, 733, 1302, 890, 21)], [(1250, 725, 1275, 780, 7), (1274, 730, 1277, 755, 5)]),
    ([(1355, 735, 1352, 898, 19)], []),
    ([(1540, 740, 1542, 898, 19)], []),
    ([(71, 735, 67, 910, 25)], []),
    ([(156, 740, 155, 910, 22)], [(177, 710, 180, 760, 6)]),
    ([(247, 735, 245, 910, 22)], [(287, 720, 280, 765, 7)]),
    ([(417, 742, 415, 910, 19)], [(382, 740, 390, 765, 6), (442, 735, 440, 765, 5)]),
    ([(500, 725, 500, 910, 24)], []),
    ([(586, 740, 586, 910, 26)], [(625, 720, 620, 765, 8)]),
    ([(1414, 740, 1412, 910, 26)], [(1371, 720, 1382, 770, 7)]),
    ([(1501, 725, 1500, 910, 24)], []),
    ([(1584, 735, 1585, 910, 25)], []),
    ([(1750, 735, 1755, 910, 22)], [(1712, 722, 1722, 765, 7)]),
    ([(1846, 740, 1845, 910, 21)], [(1822, 710, 1820, 765, 6)]),
    ([(1931, 742, 1931, 910, 25)], [(1972, 735, 1960, 770, 7)]),
]


# The people of the square: how large each one is with all that they can do, and the poses of each one, which are six: still, two ways to
# cheer, a jump, and two more ways. The first picture has only four, and not all of them jump.
PERSON = (72, 88)
FEW = [(0, 1, 3, 2, 1, 3)] * 3 + [(0, 1, 2, 3, 1, 2), (0, 1, 3, 2, 1, 2)]


def clean(art):
    """Without the specks around who is there, which is the largest thing."""
    alpha = art.getchannel("A")
    left = {(x, y) for y in range(art.height) for x in range(art.width) if alpha.getpixel((x, y)) > 127}
    pieces = []
    while left:
        piece, edge = set(), [left.pop()]
        while edge:
            x, y = edge.pop()
            piece.add((x, y))
            around = {(x + i, y + j) for i in (-1, 0, 1) for j in (-1, 0, 1)} & left
            left -= around
            edge.extend(around)
        pieces.append(piece)
    for piece in sorted(pieces, key=len)[:-1]:
        for place in piece:
            art.putpixel(place, (0, 0, 0, 0))
    return art


def crowd(sheets):
    """All of them, one over another, with their poses side by side. Each sheet has five people."""
    wide, tall = PERSON
    out = Image.new("RGBA", (6 * wide, 5 * len(sheets) * tall))
    size, floor = 0.21, 392
    for number, sheet in enumerate(sheets):
        poses = [few if number == 0 else range(6) for few in FEW]
        columns = 4 if number == 0 else 6
        cell = sheet.width / columns
        for row in range(5):
            for place, pose in enumerate(poses[row]):
                box = (round(pose * cell), 400 * row, round((pose + 1) * cell), 400 * (row + 1))
                art = sheet.crop(box)
                solid = art.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0)
                # They turn around their hips.
                left, _, right, _ = solid.crop((0, 225, art.width, 255)).getbbox()
                middle = (left + right) / 2
                half = wide / 2 * NARROW / size
                box = [round(one) for one in (middle - half, floor - tall / size, middle + half, floor)]
                larger = Image.new("RGBA", (art.width + 400, 800))
                larger.paste(art, (200, 200))
                box = [one + 200 for one in box]
                out.paste(clean(scaled(larger, PERSON, box)), (place * wide, (5 * number + row) * tall))
    return out


def square(city, things, floor, lamps, *people):
    city, things, floor, lamps, *people = [
        Image.open(path).convert("RGBA") for path in (city, things, floor, lamps, *people)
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
    save("square-people", crowd(people))
    front = standing(things, 938, tall)
    # Not as tall as they were, for their lights to be seen.
    front.alpha_composite(standing(lamps, 938, 0.3))
    save("square-things", front)


if __name__ == "__main__":
    kinds = {"dojo": dojo, "gym": gym, "square": square}
    if len(sys.argv) < 3 or sys.argv[1] not in kinds:
        sys.exit(__doc__)
    kinds[sys.argv[1]](*sys.argv[2:])
