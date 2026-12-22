#!/usr/bin/env python3
"""Accounts for every frame of the fights in a MAME dump: which ones advance the game.

Usage: tools/check_steps.py DUMP.csv...    (each made with FN_STEPS=1)

Normally there is one step per frame. In slow motion only one frame in two, or in three,
has a step. The original also skips frames when it runs out of time, which our engine does
not imitate: they are counted, and the comparison goes on from step to step. Exits with 1
if there is a step where none was expected, or if the game changes without one.
"""
import csv
import sys

FIGHT = "02040a"    # mode from the moment the players get control to the end of the round


def check(path):
    """Returns the counts and the errors of a dump."""
    frames = {int(r["frame"]): r for r in csv.DictReader(open(path))}
    steps = {}
    for r in csv.DictReader(open(path + ".steps")):
        steps[int(r["frame"])] = steps.get(int(r["frame"]), 0) + 1
    players = [k for k in next(iter(frames.values())) if k.startswith(("p1_", "p2_"))]
    counts, errors = {"steps": 0, "slow motion": 0, "out of time": 0}, []
    for n, frame in frames.items():
        before = frames.get(n - 1)
        if frame["mode"] != FIGHT or not before or before["mode"] != FIGHT:
            continue
        # The game runs out this wait before a step, but only during slow motion.
        slow = int(before["slowmo"]) > 0 and int(before["slowmo_wait"]) != 1
        got = steps.get(n, 0)
        if got > 1 or (got and slow):
            errors.append(f"frame {n}: {got} steps, expected {int(not slow)}")
        elif got:
            counts["steps"] += 1
        else:
            counts["slow motion" if slow else "out of time"] += 1
            if any(frame[k] != before[k] for k in players):
                errors.append(f"frame {n}: a player changed without a step")
    if not counts["steps"]:
        errors.append("no steps: was it made with FN_STEPS=1?")
    return counts, errors


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    failed = False
    for path in sys.argv[1:]:
        counts, errors = check(path)
        print(f"{path}:", ", ".join(f"{v} {k}" for k, v in counts.items()), "" if errors else "OK")
        for e in errors[:20]:
            print("MISMATCH", e)
        failed |= bool(errors)
    sys.exit(failed)


if __name__ == "__main__":
    main()
