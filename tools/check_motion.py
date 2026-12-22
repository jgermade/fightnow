#!/usr/bin/env python3
"""Predicts player 1's movement and animation from the ROM tables and compares the
prediction with a MAME dump, frame by frame.

Usage: tools/check_motion.py ROM.zip DUMP.csv

This validates our reading of the ROM (see RECORD/2026-12-22.phase-0-research). It covers
player 1 jumps, constant-speed walking and pose sequencing. Exits with 1 on any mismatch.
"""
import csv
import struct
import sys
import zipfile
import zlib

# Program ROM pairs (even bytes, odd bytes) by CRC-32, so file names do not matter.
PROGRAM = [(0xFE39EE33, 0xFB92CD74), (0x69A0A301, 0x5E22DB70),
           (0x8BF9F1E5, 0x626EF934), (0xBB4AF315, 0xC02A13EB)]
JUMP_TABLE = 0x2D066   # per character: 4 entries of (vx, ax, vy, gravity)
WALK_TABLE = 0x2D1E6   # per character: forward and back speed, 4 bytes apart
GROUND = 0x28
RYU = 0


def load_program(path):
    with zipfile.ZipFile(path) as z:
        files = {i.CRC: i for i in z.infolist()}
        out = b""
        for pair in PROGRAM:
            missing = [f"{crc:08x}" for crc in pair if crc not in files]
            if missing:
                sys.exit(f"{path}: not the sf2 (World 910522) set, missing CRC {missing}")
            even, odd = (z.read(files[crc]) for crc in pair)
            assert (zlib.crc32(even), zlib.crc32(odd)) == pair
            merged = bytearray(2 * len(even))
            merged[0::2], merged[1::2] = even, odd
            out += merged
    return out


def load_dump(path):
    frames = []
    for r in csv.DictReader(open(path)):
        fixed = lambda axis: (int(r[f"p1_{axis}"]) << 16) + int(r[f"p1_{axis}_sub"])
        frames.append({"n": int(r["frame"]), "x": fixed("x"), "y": fixed("y"),
                       "facing": int(r["p1_facing"]), "pose": int(r["p1_pose"], 16),
                       "timer": int(r["p1_pose_timer"]), "slowmo": int(r["slowmo"])})
    return frames


def drop_frozen(frames):
    """Slow motion after a hit is a countdown: the game freezes on its odd values.

    Returns the frames in which the game advanced, how many were frozen, and errors.
    """
    kept, frozen, errors = frames[:1], 0, []
    state = lambda f: (f["x"], f["y"], f["pose"], f["timer"])
    for f in frames[1:]:
        if f["slowmo"] % 2 == 0:
            kept.append(f)
            continue
        frozen += 1
        if state(f) != state(kept[-1]):
            errors.append(f"frame {f['n']}: moved during a slow-motion freeze")
    return kept, frozen, errors


def check_jump(rom, frames, start):
    """`start` is the last frame on the ground. Returns (name, frames ok, error)."""
    prev = frames[start]
    dx = frames[start + 1]["x"] - prev["x"]
    mirror = -1 if prev["facing"] else 1   # tables are written for facing left
    entry = 2 if dx == 0 else (0 if dx * mirror < 0 else 1)
    name = ("forward", "back", "neutral")[entry]
    vx, ax, vy, gravity = struct.unpack_from(">4h", rom, JUMP_TABLE + 32 * RYU + 8 * entry)
    vx, ax = vx * mirror, ax * mirror
    x, y, ok = prev["x"], prev["y"], 0
    for f in frames[start + 1:]:
        vx, vy = vx - ax, vy - gravity     # velocity changes before position
        x, y = x + (vx << 8), y + (vy << 8)
        landed = (y >> 16) <= GROUND
        if landed:                         # only the integer part is reset
            y = (GROUND << 16) | (y & 0xFFFF)
        # On the landing frame both players may push each other: check x's fraction only.
        mask = 0xFFFF if landed else -1
        if (f["x"] & mask, f["y"]) != (x & mask, y):
            return name, ok, f"frame {f['n']}: expected {x:#x},{y:#x} got {f['x']:#x},{f['y']:#x}"
        ok += 1
        if landed:
            return name, ok, None
    return name, ok, "dump ends in the air"


def check_poses(rom, frames):
    """Checks countdown and chaining of poses; returns counts and errors."""
    counts, errors = {"countdown": 0, "next pose": 0, "new animation": 0,
                      "new animation, already stepped": 0}, []
    for a, b in zip(frames, frames[1:]):
        if b["pose"] == a["pose"] and b["timer"] == a["timer"] - 1 and b["timer"] > 0:
            counts["countdown"] += 1
            continue
        flags = struct.unpack_from(">H", rom, a["pose"] + 2)[0]
        following = a["pose"] + 0x18
        if flags & 0x8000:                 # last pose: a pointer follows it
            following = struct.unpack_from(">I", rom, following)[0]
        if a["timer"] == 1 and b["pose"] == following:
            entered = "next pose"
        else:
            entered = "new animation"
        duration = struct.unpack_from(">H", rom, b["pose"])[0]
        # Idle and walk animations are started and stepped within the same frame.
        if entered == "new animation" and b["timer"] == duration - 1:
            entered = "new animation, already stepped"
        elif b["timer"] != duration:
            errors.append(f"frame {b['n']}: pose {b['pose']:06x} starts at {b['timer']}, ROM says {duration}")
        counts[entered] += 1
    return counts, errors


def check_walks(rom, frames):
    speeds = struct.unpack_from(">hhh", rom, WALK_TABLE + 16 * RYU)[0::2]
    seen, errors = {"forward": 0, "back": 0}, []
    for a, b in zip(frames, frames[1:]):
        if a["y"] >> 16 != GROUND or b["y"] >> 16 != GROUND or a["x"] == b["x"]:
            continue
        mirror = -1 if a["facing"] else 1
        dx = (b["x"] - a["x"]) * mirror
        for name, speed in zip(seen, speeds):
            if dx == speed << 8:
                seen[name] += 1
                break
        else:
            errors.append(f"frame {b['n']}: moved {dx / 65536:+.4f} px, not a walking speed")
    return seen, errors


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    rom, frames = load_program(sys.argv[1]), load_dump(sys.argv[2])
    frames, frozen, errors = drop_frozen(frames)
    print("slow-motion freezes:", frozen)
    for i in range(len(frames) - 1):
        if frames[i]["y"] >> 16 == GROUND and frames[i + 1]["y"] >> 16 > GROUND:
            name, ok, error = check_jump(rom, frames, i)
            print(f"{name} jump from frame {frames[i]['n']}: {ok} frames match")
            errors += [error] if error else []
    walks, walk_errors = check_walks(rom, frames)
    poses, pose_errors = check_poses(rom, frames)
    print("walking frames:", walks)
    print("pose steps:", poses)
    errors += walk_errors + pose_errors
    for e in errors:
        print("MISMATCH", e)
    print("OK" if not errors else f"{len(errors)} mismatches")
    sys.exit(bool(errors))


if __name__ == "__main__":
    main()
