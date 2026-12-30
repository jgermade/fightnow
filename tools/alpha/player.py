#!/usr/bin/env python3
"""Writes what a player had in some steps of a dump, as MAME saw it.

Usage: tools/alpha/player.py DUMP PLAYER FROM TO [OFFSET[.BYTES]...]    (offsets in hexadecimal)

PLAYER is 1 or 2. The step is the one that tools/compare_alpha.sh says when something is different.
"""
import sys

STEP = 4 + 0x1400 + 24 * 30 + 52  # bytes of a step, as tools/mame/alpha_steps.lua writes them
if "asks" in sys.argv[1:2][0:1].__str__():  # with what it asks for after each one
    STEP += 2 + 8 * 12 + 32 * 8
ALWAYS = {"action": (4, 4), "move": (0xAA, 1), "strength": (0x82, 1), "frame": (0x1C, 4), "steps": (0x32, 4),
          "x": (0x10, 4), "y": (0x14, 4), "attacking": (0xA9, 1), "hit": (0x5B, 1)}

if len(sys.argv) < 5:
    sys.exit(__doc__)
dump = open(sys.argv[1], "rb").read()
side, first, last = (int(a) for a in sys.argv[2:5])
fields = dict(ALWAYS)
for argument in sys.argv[5:]:
    offset, _, size = argument.partition(".")
    fields["+" + offset] = (int(offset, 16), int(size or "1"))
for step in range(first, min(last, len(dump) // STEP)):
    player = dump[step * STEP + 4 + 0x400 * side :]
    print(step, *(f"{name} {player[at : at + size].hex()}" for name, (at, size) in fields.items()))
