#!/usr/bin/env python3
"""Makes the pictures of the training rooms (crates/core/assets/rooms) from the original art, which is larger.

    tools/make_rooms.py dojo FOLDER            the four HD layers of the dojo: 01-mountains.png ... 04-floor.png
    tools/make_rooms.py gym WALL HANGING PROPS SIGNS FLOOR    the layers of the gym, of 2000x1125
    tools/make_rooms.py square CITY PEOPLE THINGS FLOOR LAMPS    those of the city square, with the same size

It needs Pillow. Each picture has up to 256 colors and is as tall as all that the view can show: 224 rows, and 16 more at
the top for when it goes up. The feet of the players are in the row 216. The first color is nothing.
"""

import sys
from math import cos, hypot, pi, sin
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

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


# How many ways each one is drawn in, one after another. They are `POSES` in the program.
POSES = 16
# The rows of the room where there is somebody.
PEOPLE_ROWS = 88, 200
# How far up they are in a jump, how much their body stretches, and how much a fist or a hand turns, in half of the poses.
JUMP = [0, 0, 0.5, 0.85, 1, 0.85, 0.5, 0]
STRETCH = [0.955, 0.97, 1.03, 1.02, 1, 1, 1.01, 0.985]


def whose(solid):
    """The place in `lines` of whom each point is, in pictures of the size of the art."""
    bodies = []
    for who, (body, arms) in enumerate(BACK + FRONT):
        bodies += [(2 * who, line) for line in body] + [(2 * who + 1, line) for line in arms]
        # The fists are wider than the arms.
        bodies += [(2 * who + 1, (x, y, x, y + 1, 13)) for x, y, *_ in arms]

    def far(x, y, line):
        left, top, right, bottom, thick = line
        along = ((x - left) * (right - left) + (y - top) * (bottom - top)) / ((right - left) ** 2 + (bottom - top) ** 2)
        along = min(max(along, 0), 1)
        return hypot(x - left - along * (right - left), y - top - along * (bottom - top)) - thick

    # The points of the art are squares of more than two.
    left, top, right, bottom = solid.getbbox()
    out = Image.new("L", solid.size)
    for x in range(left // 2 * 2, right, 2):
        near = [one for one in bodies if min(one[1][0], one[1][2]) - 75 < x < max(one[1][0], one[1][2]) + 75]
        for y in range(top // 2 * 2, bottom, 2):
            if near and solid.crop((x, y, x + 2, y + 2)).getbbox():
                part = min(near, key=lambda one: far(x + 1, y + 1, one[1]))[0]
                # The sleeves are also wider.
                arms = [one for one in near if one[0] == part + 1]
                if part % 2 == 0 and any(far(x + 1, y + 1, one[1]) < 10 for one in arms):
                    part += 1
                out.paste(part + 1, (x, y, x + 2, y + 2))
    out.paste(0, mask=ImageChops.invert(solid))
    return out


def grown(part, hidden, steps):
    """What somebody hides of a part, which is not known, takes the colors that are next to it."""
    for _ in range(steps):
        around = Image.new("RGBA", part.size)
        for way in [(1, 0), (-1, 0), (0, 1), (0, -1)]:
            moved = ImageChops.offset(part, *way)
            around.paste(moved, mask=moved.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0))
        known = part.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0)
        part = part.copy()
        part.paste(around, mask=ImageChops.multiply(hidden, ImageChops.invert(known)))
    return part


def inside(size, box, lines, more):
    """Where these lines are, and a bit around them."""
    out = Image.new("L", size)
    draw = ImageDraw.Draw(out)
    for left, top, right, bottom, thick in lines:
        thick += more
        x, y, x2, y2 = left - box[0], top - box[1], right - box[0], bottom - box[1]
        draw.line((x, y, x2, y2), fill=255, width=2 * thick)
        for at in [(x, y), (x2, y2)]:
            draw.ellipse((at[0] - thick, at[1] - thick, at[0] + thick, at[1] + thick), fill=255)
    return out


def moved(part, middle, turn=0.0, lean=0.0, stretch=1.0, move=(0, 0)):
    """Turns a part around a point, and leans it, stretches it from there and moves it."""
    x, y = middle
    c, s = cos(turn), sin(turn)
    # From where it was to where it is, and back.
    a, b, d, e = c, -s - lean, s * stretch, c * stretch
    whole = a * e - b * d
    a, b, d, e = e / whole, -b / whole, -d / whole, a / whole
    x2, y2 = x + move[0], y + move[1]
    back = (a, b, x - a * x2 - b * y2, d, e, y - d * x2 - e * y2)
    return part.convert("RGBa").transform(part.size, Image.AFFINE, back, Image.BICUBIC).convert("RGBA")


def alive(people, up):
    """The people in each pose. `up` is what a jump goes up."""
    around = 60
    solid = people.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0)
    owners = whose(solid)
    cuts = []
    for who, (body, arms) in enumerate(BACK + FRONT):
        xs = [x for line in body + arms for x in (line[0], line[2])]
        box = (min(xs) - around, 600, max(xs) + around, 960)
        art, own = people.crop(box), owners.crop(box)
        near = own.point(lambda part, who=who: 255 if part > 2 * who + 2 else 0)

        def cut(part, more=None):
            mask = own.point(lambda one: 255 if one == part else 0)
            if more:
                mask = ImageChops.lighter(mask, more)
            only = Image.new("RGBA", art.size)
            only.paste(art, mask=ImageChops.multiply(mask, art.getchannel("A")))
            return only

        joints, turning = Image.new("L", art.size), []
        arm = cut(2 * who + 2) if arms else None
        for index, line in enumerate(arms):
            joint = (line[2] - box[0], line[3] - box[1])
            size = line[4] + 2
            # It goes on inside the body, so that nothing opens when it turns.
            round_joint = Image.new("L", art.size)
            ImageDraw.Draw(round_joint).ellipse(
                (joint[0] - size, joint[1] - size, joint[0] + size, joint[1] + size), fill=255)
            joints = ImageChops.lighter(joints, ImageChops.multiply(round_joint, own.point(
                lambda one: 255 if one in (2 * who + 1, 2 * who + 2) else 0)))
            side = Image.new("L", art.size, 255)
            if len(arms) == 2:
                half = (arms[0][0] + arms[0][2] + arms[1][0] + arms[1][2]) / 4 - box[0]
                is_left = line[0] < arms[1 - index][0]
                ImageDraw.Draw(side).rectangle((half, 0, 9999, 9999) if is_left else (0, 0, half, 9999), fill=0)
            one = Image.new("RGBA", art.size)
            one.paste(arm, mask=ImageChops.multiply(side, arm.getchannel("A")))
            turning.append((grown(one, ImageChops.multiply(near, inside(art.size, box, [line], 2)), 8), joint, line[0] < line[2]))
        # Its own arms also hide it.
        hidden = ImageChops.lighter(near, own.point(lambda one: 255 if one == 2 * who + 2 else 0))
        hull = inside(art.size, box, body, 18)
        # Around the head there is nothing else.
        hull.paste(inside(art.size, box, body, 0), mask=inside(art.size, box, [(0, 0, 4000, 0, body[0][1] + 38)], 0))
        trunk = grown(cut(2 * who + 1, joints), ImageChops.multiply(hidden, hull), 16)
        feet = (body[0][2] - box[0], body[0][3] + 12 - box[1])
        cuts.append((who, box, trunk, feet, turning))

    poses = []
    for pose in range(POSES):
        out = Image.new("RGBA", people.size)
        for who, box, trunk, feet, turning in cuts:
            wave = 2 * pi * (pose + 5 * who) / POSES
            now, half = (pose + 5 * who) % POSES, POSES // 2
            kind = who % 3
            lean, stretch, high = 0.0, 1.0, 0.0
            turns = [0.0 for _ in turning]
            if not turning:
                # They shout, or only look.
                lean, stretch = 0.035 * sin(wave), 1 + 0.012 * cos(2 * wave)
            elif kind == 0:
                # Jumps twice, and brings the fists down in between.
                high, stretch = up * JUMP[now % half], STRETCH[now % half]
                turns = [0.42 * (1 - JUMP[now % half]) - 0.1 for _ in turning]
            elif kind == 1:
                # Jumps once, and then shakes the fist.
                if now < half:
                    high, stretch = 1.25 * up * JUMP[now], STRETCH[now]
                turns = [0.05 if now < half else 0.3 * abs(sin(2 * wave)) for _ in turning]
            else:
                # Waves from side to side.
                lean, stretch = 0.05 * sin(wave), 1 + 0.01 * cos(2 * wave)
                turns = [0.33 * sin(wave + 0.5) for _ in turning]
            out.alpha_composite(moved(trunk, feet, 0, lean, stretch, (0, -high)), (max(box[0], 0), box[1]),
                                (max(-box[0], 0), 0))
            for (arm, joint, is_left), turn in zip(turning, turns):
                # Both fists go out at the same time, but both hands wave to the same side.
                turn = turn if kind == 2 or not is_left else -turn
                above = feet[1] - joint[1]
                to = (lean * above, -high - (stretch - 1) * above)
                out.alpha_composite(moved(arm, joint, turn, 0, 1, to), (max(box[0], 0), box[1]), (max(-box[0], 0), 0))
        # Small holes between two of them.
        seen = out.getchannel("A").point(lambda alpha: 255 if alpha > 127 else 0)
        closed = seen.filter(ImageFilter.MaxFilter(7)).filter(ImageFilter.MinFilter(7))
        poses.append(grown(out, closed, 4))
    return poses


def square(city, people, things, floor, lamps):
    city, people, things, floor, lamps = [
        Image.open(path).convert("RGBA") for path in (city, people, things, floor, lamps)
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
    # All the poses are one over another, only with the rows where there is something.
    first, last = PEOPLE_ROWS
    sheet = Image.new("RGBA", (896, POSES * (last - first)))
    for index, pose in enumerate(alive(people, 15)):
        sheet.paste(standing(pose, 918, tall).crop((0, first, 896, last)), (0, index * (last - first)))
    save("square-people", sheet)
    front = standing(things, 938, tall)
    # Not as tall as they were, for their lights to be seen.
    front.alpha_composite(standing(lamps, 938, 0.3))
    save("square-things", front)


if __name__ == "__main__":
    kinds = {"dojo": dojo, "gym": gym, "square": square}
    if len(sys.argv) < 3 or sys.argv[1] not in kinds:
        sys.exit(__doc__)
    kinds[sys.argv[1]](*sys.argv[2:])
