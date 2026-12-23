#!/usr/bin/env python3
"""The solid each door's or window's family cuts, against Revit's opening (RE-558).

Research tool, counts only unless `--list` is given. Its input is the JSON-lines output of
`probes/examples/probe_re558_opening_solids.rs`: for each door and window whose symbol cuts
a solid, that solid's faces in the symbol's coordinates and the instance's transform. Each
is placed by the transform and held to the body of the `IfcOpeningElement` that the same
door or window fills in Revit's IFC export, in Revit's internal feet:

- `same`: every corner of either lies on a corner of the other within 0.002 ft, and the
  volumes agree within 0.1%;
- `box`: the boxes agree within 0.002 ft and the volumes don't;
- `other`: neither.

Then how much of its box Revit's opening fills, by those three.

Usage:
    python3 tools/re/opening_solids_vs_ifc.py openings.jsonl revit.ifc [--list]
"""

import collections
import json
import os
import sys

import ifcopenshell
import ifcopenshell.geom
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ifc_common import site_frame  # noqa: E402

SAME_FT, SAME_SHARE = 2e-3, 1e-3
MERGE_FT = 1e-6


def turned_alike(triangles):
    """`triangles` (corner numbers), each turned the way its neighbours are."""
    by_edge = collections.defaultdict(list)
    for at, corners in enumerate(triangles):
        for i in range(3):
            by_edge[frozenset((corners[i], corners[(i + 1) % 3]))].append(at)
    out, seen = [list(t) for t in triangles], set()
    for start in range(len(out)):
        if start in seen:
            continue
        seen.add(start)
        queue = [start]
        while queue:
            at = queue.pop()
            a = out[at]
            for i in range(3):
                one, two = a[i], a[(i + 1) % 3]
                for other in by_edge[frozenset((one, two))]:
                    if other in seen:
                        continue
                    b = out[other]
                    if any(b[j] == one and b[(j + 1) % 3] == two for j in range(3)):
                        b.reverse()
                    seen.add(other)
                    queue.append(other)
    return np.array(out)


def volume(points, triangles):
    """The volume of a closed body, whichever way its triangles were turned."""
    keys = {}
    number = [keys.setdefault(tuple(np.round(p / MERGE_FT).astype(int)), len(keys)) for p in points]
    corners = np.zeros((len(keys), 3))
    for p, n in zip(points, number):
        corners[n] = p
    named = [[number[i] for i in t] for t in triangles]
    named = turned_alike([t for t in named if len(set(t)) == 3])
    t = corners[named] - corners.mean(axis=0)
    return abs(np.einsum("ij,ij->i", t[:, 0], np.cross(t[:, 1], t[:, 2])).sum()) / 6


def apart(a, b):
    """How far the farthest corner of `a` is from the nearest of `b`."""
    return max(np.sqrt(((b - p) ** 2).sum(axis=1)).min() for p in a)


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if len(args) != 2:
        raise SystemExit(__doc__)
    rows = [json.loads(line) for line in open(args[0]) if line.startswith("{")]
    revit = ifcopenshell.open(args[1])
    frame = site_frame(revit)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    openings = {
        rel.RelatedBuildingElement.Tag: rel.RelatingOpeningElement for rel in revit.by_type("IfcRelFillsElement")
    }
    counts, fills, listed = collections.Counter(), collections.defaultdict(list), []
    for row in rows:
        opening = openings.get(str(row["id"]))
        if opening is None or not opening.Representation:
            counts["no opening in Revit's export"] += 1
            continue
        points, triangles = [], []
        for face in (face for solid in row["solids"] for face in solid):
            triangles += [[i + len(points) for i in t] for t in face["triangles"]]
            points += face["vertices"]
        if not triangles:
            counts["no bounded face"] += 1
            continue
        x, y, z, origin = (np.array(v) for v in row["transform"])
        points = np.array(points)
        placed = points[:, :1] * x + points[:, 1:2] * y + points[:, 2:] * z + origin
        shape = ifcopenshell.geom.create_shape(settings, opening).geometry
        theirs = frame(np.array(shape.verts).reshape(-1, 3))
        ours, other = volume(placed, triangles), volume(theirs, np.array(shape.faces).reshape(-1, 3))
        box = max(np.abs(placed.min(0) - theirs.min(0)).max(), np.abs(placed.max(0) - theirs.max(0)).max())
        far = max(apart(placed, theirs), apart(theirs, placed))
        near = abs(ours - other) <= SAME_SHARE * other
        state = "same" if far <= SAME_FT and near else "box" if box <= SAME_FT else "other"
        state += ", beside a cut loop" if row["loop"] else ""
        counts[state] += 1
        fills[state].append(other / np.prod(np.ptp(theirs, axis=0)))
        listed.append((state, row["id"], row["symbol"], round(far, 4), round(box, 4), round(ours, 3), round(other, 3)))
    print(f"doors and windows whose symbol cuts a solid: {len(rows)}")
    for state, count in counts.most_common():
        share = f", Revit's opening fills {min(fills[state]):.3f} to {max(fills[state]):.3f} of its box" if fills[state] else ""
        print(f"  {count:>5}  {state}{share}")
    if "--list" in sys.argv:
        for row in sorted(listed):
            print("  ", *row)


if __name__ == "__main__":
    main()
