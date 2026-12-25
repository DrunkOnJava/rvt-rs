#!/usr/bin/env python3
"""Score the grids rvt-rs writes against Revit's own IFC export (RE-539).

Pairs the IfcGrids of the two files by their storey (by name) and the names of the axes in each of
their sets, and counts how many pair and how many of those have Revit's GlobalId. Then pairs the axes
themselves by storey and name, and counts how many are Revit's line: both ends, and the middle of an
arc, within 0.001 ft of its own, height included, either way round, in Revit's internal frame (the
site placement of each file undone). Any other curve is counted and not compared. Prints counts
alone, so the same lines are kept of a held-out model.

Needs IfcOpenShell and numpy.

Usage:

    python3 tools/re/grids_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import math
import sys

import ifcopenshell
import ifcopenshell.util.placement
import ifcopenshell.util.unit
import numpy as np
from ifc_common import site_frame

TOLERANCE_FEET = 1e-3


def points_of(curve, angle):
    """The two ends of a straight axis curve, or the ends and the middle of an arc; None for another curve.

    `angle` is the file's plane angle unit in radians."""
    if curve.is_a("IfcIndexedPolyCurve"):
        points = curve.Points.CoordList
        segments = curve.Segments or ()
        if any(s.is_a("IfcArcIndex") for s in segments):
            return list(points) if len(segments) == 1 and len(points) == 3 else None
    elif curve.is_a("IfcPolyline"):
        points = [p.Coordinates for p in curve.Points]
    elif curve.is_a("IfcTrimmedCurve") and curve.BasisCurve.is_a("IfcLine"):
        points = [
            next((t.Coordinates for t in trim if t.is_a("IfcCartesianPoint")), None)
            for trim in (curve.Trim1, curve.Trim2)
        ]
        if None in points:
            return None
    elif curve.is_a("IfcTrimmedCurve") and curve.BasisCurve.is_a("IfcCircle") and curve.SenseAgreement:
        turns = [
            next((t.wrappedValue * angle for t in trim if t.is_a("IfcParameterValue")), None)
            for trim in (curve.Trim1, curve.Trim2)
        ]
        if None in turns:
            return None
        start, end = turns
        end += math.tau if end <= start else 0.0
        circle = curve.BasisCurve
        x, y = circle.Position.Location.Coordinates[:2]
        towards = circle.Position.RefDirection
        first = math.atan2(*reversed(towards.DirectionRatios[:2])) if towards else 0.0
        return [
            (x + circle.Radius * math.cos(first + t), y + circle.Radius * math.sin(first + t))
            for t in (start, (start + end) / 2, end)
        ]
    else:
        return None
    return [points[0], points[-1]] if len(points) == 2 else None


def read(path):
    """The grids of a file as (storey, sets of axis names, GlobalId), and its axes' lines."""
    model = ifcopenshell.open(path)
    unit = ifcopenshell.util.unit.calculate_unit_scale(model)
    angle = ifcopenshell.util.unit.calculate_unit_scale(model, "PLANEANGLEUNIT")
    frame = site_frame(model)
    grids, lines, other = [], {}, 0
    for grid in model.by_type("IfcGrid"):
        containers = getattr(grid, "ContainedInStructure", ()) or ()
        storey = containers[0].RelatingStructure.Name if containers else None
        matrix = ifcopenshell.util.placement.get_local_placement(grid.ObjectPlacement)
        sets = [s for s in (grid.UAxes, grid.VAxes, grid.WAxes) if s]
        grids.append((storey, frozenset(frozenset(a.AxisTag for a in s) for s in sets), grid.GlobalId))
        for axis in (a for s in sets for a in s):
            points = points_of(axis.AxisCurve, angle)
            if points is None:
                other += 1
                continue
            world = np.array([matrix @ np.array([*p[:2], 0.0, 1.0]) for p in points])[:, :3] * unit
            lines.setdefault((storey, axis.AxisTag), []).append(frame(world))
    return grids, lines, other


def same(a, b):
    """Whether two axes are one line or arc, either way round."""
    return len(a) == len(b) and any(
        all(math.dist(p, q) <= TOLERANCE_FEET for p, q in zip(a, way)) for way in (b, b[::-1])
    )


def main(ours_path, revit_path):
    (ours, our_lines, our_other), (revit, revit_lines, revit_other) = read(ours_path), read(revit_path)
    left, paired, same_id = list(ours), 0, 0
    for storey, sets, global_id in revit:
        match = next((g for g in left if g[0] == storey and g[1] == sets), None)
        if match:
            left.remove(match)
            paired += 1
            same_id += match[2] == global_id
    print(
        f"grids: Revit {len(revit)}, rvt-rs {len(ours)}; same storey and axes {paired}, "
        f"same GlobalId {same_id}"
    )
    both = equal = 0
    for key, lines in revit_lines.items():
        # A grid line of several segments is several axes of one name.
        rest = list(our_lines.get(key, []))
        both += min(len(lines), len(rest))
        for line in lines:
            match = next((i for i, own in enumerate(rest) if same(own, line)), None)
            if match is not None:
                del rest[match]
                equal += 1
    totals = [sum(map(len, lines.values())) for lines in (revit_lines, our_lines)]
    arcs = [sum(len(l) == 3 for ls in lines.values() for l in ls) for lines in (revit_lines, our_lines)]
    print(
        f"grid axes: Revit {totals[0]}, rvt-rs {totals[1]}; same line {equal}, "
        f"another line {both - equal}, only Revit's {totals[0] - both}, "
        f"only rvt-rs's {totals[1] - both}; arcs among them: Revit {arcs[0]}, rvt-rs {arcs[1]}; "
        f"another curve, not compared: Revit {revit_other}, rvt-rs {our_other}"
    )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
