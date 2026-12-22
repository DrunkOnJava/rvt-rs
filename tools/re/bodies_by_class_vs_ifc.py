#!/usr/bin/env python3
"""How many elements have Revit's own body, class by class: every element that
Revit's IFC export of a model gives a body, against rvt-rs's export of it.

Research tool, counts only. The other body scorers each read one kind of body or
one rule; this one reads them all alike, so that what is left to do can be put in
order. For every element with a body in Revit's export (`IfcElement`, matched by
Tag; a stair, ramp or curtain wall by its parts) it meshes both bodies, in Revit's
internal feet, and says:

- `right`: the two bodies' boxes agree within 0.002 ft on every side, and their
  volumes and their surfaces' areas within 0.1%;
- `close`: within 0.02 ft and 1%;
- `wrong`: neither;
- `none`: rvt-rs writes no body for it.

A body that is not closed has no volume to compare; its box and area decide. Two
bodies that agree in box, volume and area can still differ, a notch moved along a
side for one, so `right` is what these three can show and no more.

`off` is the sum of the differences in volume over the volume of Revit's bodies,
which a few large errors dominate. `extra` counts the elements rvt-rs writes a body
for and Revit's export does not.

Usage:
    python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc revit.ifc
"""

import collections
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mesh_bodies_vs_ifc import meshes, volume  # noqa: E402

RIGHT_FT, RIGHT_SHARE = 2e-3, 1e-3
CLOSE_FT, CLOSE_SHARE = 2e-2, 1e-2


def measures(triangles):
    """A body's lowest and highest corner, its volume and its surface's area."""
    points = triangles.reshape(-1, 3)
    normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    area = float(np.linalg.norm(normals, axis=1).sum()) / 2
    return points.min(axis=0), points.max(axis=0), abs(float(volume(triangles))), area


def verdict(ours, revit):
    """`right`, `close` or `wrong` for two bodies' measures."""
    box = max(float(abs(a - b).max()) for a, b in zip(ours[:2], revit[:2]))
    shares = [abs(a - b) / max(a, b) if max(a, b) > 1e-9 else 0.0 for a, b in zip(ours[2:], revit[2:])]
    if box <= RIGHT_FT and max(shares) <= RIGHT_SHARE:
        return "right"
    return "close" if box <= CLOSE_FT and max(shares) <= CLOSE_SHARE else "wrong"


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    ours, revit = meshes(sys.argv[1], role="ours"), meshes(sys.argv[2], role="ref")
    counts = collections.defaultdict(collections.Counter)
    held, off = collections.Counter(), collections.Counter()
    for tag, (kind, _, triangles) in revit.items():
        theirs = measures(triangles)
        held[kind] += theirs[2]
        if tag not in ours:
            counts[kind]["none"] += 1
            off[kind] += theirs[2]
            continue
        mine = measures(ours[tag][2])
        counts[kind][verdict(mine, theirs)] += 1
        off[kind] += abs(mine[2] - theirs[2])
    for tag, (kind, _, _) in ours.items():
        if tag not in revit:
            counts[kind]["extra"] += 1
    columns = ("right", "close", "wrong", "none", "extra")
    print(f"{'class':<28}{'Revit':>8}{'right':>8}{'':>8}" + "".join(f"{c:>8}" for c in columns[1:]) + f"{'off':>9}")
    total = collections.Counter()
    for kind in sorted(counts, key=lambda k: -sum(counts[k][c] for c in columns[:4])):
        total.update(counts[kind])
        row(kind, counts[kind], held[kind], off[kind], columns)
    row("total", total, sum(held.values()), sum(off.values()), columns)


def row(name, count, held, off, columns):
    bodies = sum(count[c] for c in columns[:4])
    share = f"{100 * count['right'] / bodies:.1f}%" if bodies else "-"
    apart = f"{100 * off / held:.2f}%" if held > 1e-9 else "-"
    print(f"{name:<28}{bodies:>8}{count['right']:>8}{share:>8}" + "".join(f"{count[c]:>8}" for c in columns[1:]) + f"{apart:>9}")


if __name__ == "__main__":
    main()
