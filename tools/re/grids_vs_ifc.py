#!/usr/bin/env python3
"""Score the grids rvt-rs writes against Revit's own IFC export (RE-539).

Pairs the IfcGrids of the two files by their storey (by name) and the names of the axes in each of
their sets, and counts how many pair and how many of those have Revit's GlobalId. Then pairs the axes
themselves by storey and name, and counts how many are Revit's line: both ends within 0.001 ft of
its ends, height included, either way round, in Revit's internal frame (the site placement of each
file undone). A curved axis is counted and not compared. Prints counts alone, so the same lines are kept of a
held-out model.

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


def ends(curve):
    """The two ends of a straight axis curve, or None."""
    if curve.is_a("IfcIndexedPolyCurve"):
        points = curve.Points.CoordList
        segments = curve.Segments or ()
        if any(s.is_a("IfcArcIndex") for s in segments):
            return None
    elif curve.is_a("IfcPolyline"):
        points = [p.Coordinates for p in curve.Points]
    elif curve.is_a("IfcTrimmedCurve") and curve.BasisCurve.is_a("IfcLine"):
        points = [
            next((t.Coordinates for t in trim if t.is_a("IfcCartesianPoint")), None)
            for trim in (curve.Trim1, curve.Trim2)
        ]
        if None in points:
            return None
    else:
        return None
    return [points[0], points[-1]] if len(points) == 2 else None


def read(path):
    """The grids of a file as (storey, sets of axis names, GlobalId), and its axes' lines."""
    model = ifcopenshell.open(path)
    unit = ifcopenshell.util.unit.calculate_unit_scale(model)
    frame = site_frame(model)
    grids, lines, curved = [], {}, 0
    for grid in model.by_type("IfcGrid"):
        containers = getattr(grid, "ContainedInStructure", ()) or ()
        storey = containers[0].RelatingStructure.Name if containers else None
        matrix = ifcopenshell.util.placement.get_local_placement(grid.ObjectPlacement)
        sets = [s for s in (grid.UAxes, grid.VAxes, grid.WAxes) if s]
        grids.append((storey, frozenset(frozenset(a.AxisTag for a in s) for s in sets), grid.GlobalId))
        for axis in (a for s in sets for a in s):
            two = ends(axis.AxisCurve)
            if two is None:
                curved += 1
                continue
            world = np.array([matrix @ np.array([*p[:2], 0.0, 1.0]) for p in two])[:, :3] * unit
            lines[(storey, axis.AxisTag)] = frame(world)
    return grids, lines, curved


def main(ours_path, revit_path):
    (ours, our_lines, our_curved), (revit, revit_lines, revit_curved) = read(ours_path), read(revit_path)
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
    both = our_lines.keys() & revit_lines.keys()
    same = 0
    for key in both:
        a, b = our_lines[key], revit_lines[key]
        same += any(
            all(math.dist(p, q) <= TOLERANCE_FEET for p, q in zip(a, other)) for other in (b, b[::-1])
        )
    print(
        f"grid axes: Revit {len(revit_lines)}, rvt-rs {len(our_lines)}; same line {same}, "
        f"another line {len(both) - same}, only Revit's {len(revit_lines) - len(both)}, "
        f"only rvt-rs's {len(our_lines) - len(both)}; curved, not compared: Revit {revit_curved}, "
        f"rvt-rs {our_curved}"
    )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
