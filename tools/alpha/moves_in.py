#!/usr/bin/env python3
"""Says which special moves the fights of some dumps have, and how many times with each style (A, V and X).

Usage: tools/alpha/moves_in.py DUMP...    (made with tools/compare_alpha.sh moves)

Each one is ACTION:MOVE, in hexadecimal: action 0e is a special move and 10 a super combo.
"""
import sys

STEP = 4 + 0x1400 + 24 * 30 + 52  # bytes of a step, as tools/mame/alpha_steps.lua writes them
STYLES = {0: "A", 1: "V", 255: "X"}

counts = {}
for path in sys.argv[1:]:
    dump = memoryview(open(path, "rb").read())
    last = [None, None]
    for start in range(0, len(dump) - STEP + 1, STEP):
        for side in (0, 1):
            player = dump[start + 4 + 0x400 * (side + 1) :][:0x400]
            is_special = player[5] == 0 and player[6] in (0x0E, 0x10)
            move = (player[6], player[0xAA]) if is_special else None
            if move and move != last[side]:
                styles = counts.setdefault(move, {})
                style = STYLES[player[0x132]]
                styles[style] = styles.get(style, 0) + 1
            last[side] = move
for (action, move), styles in sorted(counts.items()):
    print(f"{action:02x}:{move:02x}", *(f"{style}{n}" for style, n in sorted(styles.items())))
