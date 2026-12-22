#!/usr/bin/env python3
"""Where a wall and a column that are joined share a volume, which of the two
Revit's IFC export takes it out of, and what the two records say (RE-522).

`probe_re522_wall_columns` prints, for each wall and column of a file, the steps of
its native record that name one of the other kind: a `CutPairGStep` or a
`CleanPairGStep`. For each pair so named, this takes points spread through the
column's body that lie in the wall's too, both as rvt-rs draws them, and asks
Revit's export whose body holds them. rvt-rs's export has to be one made before
RE-522's rule, or without it: the wall is then drawn through the column.

A pair whose bodies share fewer than three of the points shares nothing. The wall
`gives way` where Revit's holds under 2% of them, `keeps` them where it holds over
98%, and does either `in part` between. Counts only, by which of the two records
holds a cut step, a step that says the outlines overlap and the solids don't
(`m_bOutlinesOverlapWithoutInt`) apart.

Usage:
    cargo run --profile ci -p rvt-probes --example probe_re522_wall_columns -- MODEL.rvt > pairs.jsonl
    python3 tools/re/wall_columns_vs_ifc.py pairs.jsonl [rvt-rs.ifc] revit.ifc

Without rvt-rs's export, the `model.ifc` beside the pairs is read: where Measure
puts it, which passes a probe's scorer the probe's output, Revit's export and
`--list`.
"""

import collections
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mesh_bodies_vs_ifc import meshes  # noqa: E402

# Points along each side of a column's box, off any plane a body is likely to have.
ACROSS, UP = 7, 5
OFF = 1.7e-4
FEWEST = 3


def points_in(triangles):
    """Points spread through the box of a body."""
    low, high = triangles.reshape(-1, 3).min(axis=0), triangles.reshape(-1, 3).max(axis=0)
    sides = [low[i] + (np.arange(n) + 0.5) / n * (high[i] - low[i]) + OFF for i, n in enumerate((ACROSS, ACROSS, UP))]
    return np.stack(np.meshgrid(*sides, indexing="ij"), axis=-1).reshape(-1, 3)


def inside(points, triangles):
    """Which points a closed body holds: those with an odd number of its faces
    straight above. A body in several solids that touch holds a point one does."""
    a, b, c = (triangles[:, i, :] for i in range(3))
    held = np.zeros(len(points), bool)
    for i, p in enumerate(points):
        d1 = (b[:, 0] - a[:, 0]) * (p[1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (p[0] - a[:, 0])
        d2 = (c[:, 0] - b[:, 0]) * (p[1] - b[:, 1]) - (c[:, 1] - b[:, 1]) * (p[0] - b[:, 0])
        d3 = (a[:, 0] - c[:, 0]) * (p[1] - c[:, 1]) - (a[:, 1] - c[:, 1]) * (p[0] - c[:, 0])
        over = ((d1 > 0) & (d2 > 0) & (d3 > 0)) | ((d1 < 0) & (d2 < 0) & (d3 < 0))
        if over.any():
            total = d1[over] + d2[over] + d3[over]
            z = (d2[over] * a[over, 2] + d3[over] * b[over, 2] + d1[over] * c[over, 2]) / total
            held[i] = (z > p[2]).sum() % 2 == 1
    return held


def said(steps):
    """What a record's steps say of the other element."""
    cuts = [step["fields"].get("m_bOutlinesOverlapWithoutInt") for step in steps if step["class"] == "CutPairGStep"]
    return "none" if not cuts else "a cut" if not all(cuts) else "a cut with the flag"


def word(share):
    return "gives way" if share < 0.02 else "keeps it" if share > 0.98 else "in part"


def main():
    paths = [argument for argument in sys.argv[1:] if argument != "--list"]
    if len(paths) == 2:
        paths.insert(1, os.path.join(os.path.dirname(paths[0]), "model.ifc"))
    if len(paths) != 3:
        sys.exit(__doc__)
    steps = collections.defaultdict(lambda: {"wall": [], "column": []})
    for line in open(paths[0], encoding="utf-8"):
        if not line.startswith("{"):
            continue
        row = json.loads(line)
        for step in row["steps"]:
            own, other = str(row["id"]), str(step["other"])
            pair = (own, other) if row["kind"] == "wall" else (other, own)
            steps[pair]["wall" if row["kind"] == "wall" else "column"].append(step)
    tags = {tag for pair in steps for tag in pair}
    ours, revit = meshes(paths[1], tags=tags), meshes(paths[2], tags=tags)
    counts = collections.Counter()
    for (wall, column), records in steps.items():
        if any(tag not in side for tag in (wall, column) for side in (ours, revit)):
            counts["one of the two has no body on one side"] += 1
            continue
        points = points_in(ours[column][2])
        for body in (ours[column][2], ours[wall][2]):
            points = points[inside(points, body)]
        if len(points) < FEWEST:
            counts["the two share nothing"] += 1
            continue
        shares = [inside(points, revit[tag][2]).mean() for tag in (wall, column)]
        counts[
            f"wall's record: {said(records['wall'])}; column's record: {said(records['column'])};"
            f" the wall {word(shares[0])}, the column {word(shares[1])}"
        ] += 1
    print(f"pairs {sum(counts.values())}")
    for line, count in counts.most_common():
        print(f"{count:6d}  {line}")


if __name__ == "__main__":
    main()
