#!/usr/bin/env python3
"""The heights of a wall's layers that go lower or higher than it does, against Revit's body (RE-564).

A wall type can unlock layers at its base or its top, and a wall says how far those go
(`probes/examples/probe_re521_layer_corners.rs`, `extended` and `heights`). Revit's export writes each
layer of such a wall as a solid of its own. For each of these walls in Revit's IFC this prints how
many of its layers' solids lie between the heights rvt-rs gives the layer: `right` where both are
within 0.003 ft, `cut` where Revit's solid is shorter (a floor or a roof takes some of it), `wrong`
where it goes further, `no solid` where Revit's body has none there. Where Revit's body is one solid
for the whole wall its layers can't be told apart, and each is `one solid`.

It also counts, over the stretches of a wall's height where some of its layers are missing, the ends
at which every layer that's there reaches as far as in Revit's body, by whether the stretch is
`beyond` the wall's own height or `within` it, and by the kind of end. An end that's wrong where all
the layers are too says nothing about the missing ones: it's `wrong beside them too`.

Counts only. With `--list` it names the walls that aren't right.

Usage:
    python3 tools/re/wall_layer_heights_vs_ifc.py <probe output> <revit.ifc> [--list]
"""

import collections
import json
import os
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.placement
import ifcopenshell.util.unit
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wall_layer_corners_vs_ifc as corners  # noqa: E402
from ifc_common import site_frame  # noqa: E402

HEIGHT_FT = 3e-3
SHORTEST_FT = 5e-3


def solids(wall, row, frame, scale, settings):
    """Each solid of the wall's body: across the wall from its exterior face's side, and its heights, feet."""
    matrix = ifcopenshell.util.placement.get_local_placement(wall.ObjectPlacement)
    matrix[:3, 3] *= scale
    body = next(r for r in wall.Representation.Representations if r.RepresentationIdentifier == "Body")
    out = []
    for item in body.Items:
        vertices = np.array(ifcopenshell.geom.create_shape(settings, item).verts).reshape(-1, 3)
        points = frame((np.c_[vertices, np.ones(len(vertices))] @ matrix.T)[:, :3])
        across = (points[:, :2] - row["start"]) @ np.array(row["exterior"])
        out.append((across.min(), across.max(), points[:, 2].min(), points[:, 2].max()))
    return out


def triangles(wall, frame, settings):
    """The wall's body with its openings cut, as triangles, feet."""
    shape = ifcopenshell.geom.create_shape(settings, wall).geometry
    points = frame(np.array(shape.verts).reshape(-1, 3))
    return points[np.array(shape.faces).reshape(-1, 3)]


def heights(row, found):
    """The verdict on each layer's heights."""
    pairs = list(zip(row["heights"][::2], row["heights"][1::2]))
    face = row["thickness"] / 2
    for (width, _), (low, high) in zip(row["layers"], pairs):
        if len(found) == 1:
            yield "one solid"
            continue
        middle = face - width / 2
        face -= width
        here = [s for s in found if s[0] - 1e-3 <= middle <= s[1] + 1e-3]
        if not here:
            yield "no solid"
            continue
        bottom, top = min(s[2] for s in here), max(s[3] for s in here)
        if abs(bottom - low) <= HEIGHT_FT and abs(top - high) <= HEIGHT_FT:
            yield "right"
        elif bottom >= low - HEIGHT_FT and top <= high + HEIGHT_FT:
            yield "cut"
        else:
            yield "wrong"


def reach_at(row, slot, height):
    """How far rvt-rs has each layer reach at an end, at a height. `None` where no join decides it."""
    band = row["bands"][slot]
    if band is None:
        return row["reaches"][slot]
    each = len(row["layers"]) + 2
    here = band[:each]
    for start in range(0, len(band), each):
        if band[start] <= height:
            here = band[start : start + each]
    return here[2:]


def stretches(row):
    """The stretches where some layers are missing: the middle, the layers there, and whether it's beyond the wall."""
    pairs = list(zip(row["heights"][::2], row["heights"][1::2]))
    base_goes, top_goes = row["extended"]
    count = len(pairs)
    fixed = [k for k in range(count) if k not in base_goes[1]] or range(count)
    base = min(pairs[k][0] for k in fixed)
    fixed = [k for k in range(count) if k not in top_goes[1]] or range(count)
    top = max(pairs[k][1] for k in fixed)
    limits = sorted({at for pair in pairs for at in pair})
    for low, high in zip(limits, limits[1:]):
        middle = (low + high) / 2
        there = [k for k, (a, b) in enumerate(pairs) if a < middle < b]
        if high - low > SHORTEST_FT and 0 < len(there) < count:
            yield middle, there, middle < base or middle > top


def right_beside(drawn, row, slot):
    """Whether the end is right where all of the wall's layers are, half way up them."""
    pairs = list(zip(row["heights"][::2], row["heights"][1::2]))
    height = (max(low for low, _ in pairs) + min(high for _, high in pairs)) / 2
    want, got = reach_at(row, slot, height), corners.measure(drawn, row, slot, height)
    return want is not None and corners.agree(got, want)


def main():
    listed = "--list" in sys.argv
    probe, reference = [a for a in sys.argv[1:] if not a.startswith("--")][:2]
    lines = [json.loads(line) for line in open(probe, encoding="utf-8") if line.startswith("{")]
    curtain = {line["curtain"] for line in lines if "curtain" in line}
    rows = {line["id"]: line for line in lines if "id" in line}
    for row in rows.values():
        if row["native"]:
            row["native"] = [corners.without_curtain_walls(row["id"], end, curtain) for end in row["native"]]
    wanted = {str(i): row for i, row in rows.items() if row["heights"]}
    model = ifcopenshell.open(reference)
    frame, scale = site_frame(model), ifcopenshell.util.unit.calculate_unit_scale(model)
    walls = {w.Tag: w for w in model.by_type("IfcWall") if w.Tag in wanted}
    settings, placed = ifcopenshell.geom.settings(), ifcopenshell.geom.settings()
    placed.set("use-world-coords", True)
    layers, whole, ends, wrong = collections.Counter(), collections.Counter(), collections.Counter(), []
    for tag, wall in walls.items():
        row = wanted[tag]
        verdicts = list(heights(row, solids(wall, row, frame, scale, settings)))
        layers.update(verdicts)
        whole["right" if set(verdicts) == {"right"} else "not"] += 1
        if set(verdicts) != {"right"}:
            wrong.append((tag, "heights", verdicts))
        drawn = triangles(wall, frame, placed)
        for slot in (0, 1):
            kind = corners.read_end(rows, row, slot)[0].split(",")[0]
            for height, there, beyond in stretches(row):
                want = reach_at(row, slot, height)
                got = corners.measure(drawn, row, slot, height)
                if want is None or any(got[k] is None for k in there):
                    ends["not compared"] += 1
                    continue
                right = all(abs(got[k] - want[k]) <= 2 * corners.TOLERANCE_FT for k in there)
                state = "right" if right else "wrong" if right_beside(drawn, row, slot) else "wrong beside them too"
                ends[("beyond" if beyond else "within", kind, state)] += 1
                if not right:
                    wrong.append((tag, slot, kind, state, round(height, 2), [round(got[k], 3) for k in there], [round(want[k], 3) for k in there]))
    print(f"walls with layers of another height: {len(wanted)}, {len(walls)} of them in Revit's export")
    print("  layers:", ", ".join(f"{k} {v}" for k, v in sorted(layers.items())) or "none")
    print("  walls whose layers are all right:", whole["right"], "of", len(walls))
    for key, count in sorted(ends.items(), key=str):
        print("  ends where layers are missing,", key if isinstance(key, str) else ", ".join(key), count)
    if listed:
        for line in wrong:
            print("   ", *line)


if __name__ == "__main__":
    main()
