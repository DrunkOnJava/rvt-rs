#!/usr/bin/env python3
"""Score the `Axis` of each wall against Revit's own IFC export (#2367).

Revit writes a wall's location line as an `Axis` representation, and programs that lay walls out
again read it. Pairs the walls of the two files by GlobalId and compares the curves in Revit's
internal frame: the ends, in either order, and for an arc its middle. They're the same within 1e-4
ft, and what's within 0.001 ft is counted by itself. A straight wall whose ends differ by more may
still have the same line, only longer or shorter, and a curve that's the same in plan may lie at
another height. For those two it also counts how Revit's curve lies to its own body and to the
wall's storey.

Needs IfcOpenShell.

Usage:

    python3 tools/re/wall_axes_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import collections
import math
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element
import ifcopenshell.util.placement
import ifcopenshell.util.unit
import numpy as np
from ifc_common import site_frame

TOLERANCE_FEET = 1e-4
NEAR_FEET = 1e-3


def through(a, b, c):
    """The middle of the arc from `a` over `b` to `c`, all in one horizontal plane."""
    (ax, ay), (bx, by), (cx, cy) = a[:2], b[:2], c[:2]
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    if abs(d) < 1e-12:
        return (a + c) / 2
    squares = [x * x + y * y for x, y in ((ax, ay), (bx, by), (cx, cy))]
    ox = (squares[0] * (by - cy) + squares[1] * (cy - ay) + squares[2] * (ay - by)) / d
    oy = (squares[0] * (cx - bx) + squares[1] * (ax - cx) + squares[2] * (bx - ax)) / d
    angles = [math.atan2(y - oy, x - ox) for x, y in ((ax, ay), (bx, by), (cx, cy))]
    over = (angles[1] - angles[0]) % (2 * math.pi)
    whole = (angles[2] - angles[0]) % (2 * math.pi)
    half = whole / 2 if over < whole else whole / 2 - math.pi
    r = math.hypot(ax - ox, ay - oy)
    return np.array([ox + r * math.cos(angles[0] + half), oy + r * math.sin(angles[0] + half), a[2]])


def curve(item, angle):
    """(kind, points) of an axis in its own coordinates: two ends, or an arc's ends round its middle."""

    def three(points):
        return [np.array([*p, 0.0][:3], dtype=float) for p in points]

    if item.is_a("IfcPolyline"):
        points = three(p.Coordinates for p in item.Points)
    elif item.is_a("IfcIndexedPolyCurve"):
        points = three(item.Points.CoordList)
        segments = item.Segments or ()
        if len(segments) == 1 and segments[0].is_a("IfcArcIndex"):
            a, b, c = (points[i - 1] for i in segments[0].wrappedValue)
            return "arc", [a, through(a, b, c), c]
        if segments and any(s.is_a("IfcArcIndex") for s in segments):
            return "other", None
    elif item.is_a("IfcTrimmedCurve") and item.BasisCurve.is_a("IfcCircle"):
        circle = item.BasisCurve
        trims = [[t.wrappedValue for t in trim if not t.is_a("IfcCartesianPoint")] for trim in (item.Trim1, item.Trim2)]
        if not all(trims):
            return "other", None
        start, end = (trim[0] * angle for trim in trims)
        if not item.SenseAgreement:
            start, end = end, start
        end = start + (end - start) % (2 * math.pi)
        frame = ifcopenshell.util.placement.get_axis2placement(circle.Position)
        at = (start, (start + end) / 2, end)
        return "arc", [(frame @ [circle.Radius * math.cos(t), circle.Radius * math.sin(t), 0, 1])[:3] for t in at]
    else:
        return "other", None
    return ("line", points) if len(points) == 2 else ("other", None)


def axes(path):
    """GlobalId -> (Tag, layers, kind, points in Revit's internal feet), None where a wall has no axis."""
    model = ifcopenshell.open(path)
    scale = ifcopenshell.util.unit.calculate_unit_scale(model)
    angle = ifcopenshell.util.unit.calculate_unit_scale(model, "PLANEANGLEUNIT")
    internal = site_frame(model)
    out = {}
    for wall in model.by_type("IfcWall"):
        shapes = wall.Representation.Representations if wall.Representation else ()
        items = [i for shape in shapes if shape.RepresentationIdentifier == "Axis" for i in shape.Items]
        if len(items) != 1:
            out[wall.GlobalId] = (wall.Tag, None, None)
            continue
        kind, points = curve(items[0], angle)
        if points:
            place = ifcopenshell.util.placement.get_local_placement(wall.ObjectPlacement)
            world = np.array([(place @ [*p, 1])[:3] for p in points]) * scale
            points = np.asarray(internal(world))
        out[wall.GlobalId] = (wall.Tag, kind, points)
    return out


def off_line(points, start, end):
    """How far `points` are from the line through `start` and `end`, in plan."""
    along = (end - start)[:2]
    length = np.hypot(*along)
    if length < TOLERANCE_FEET:
        return math.inf
    x, y = along / length
    return max(abs((p - start)[0] * y - (p - start)[1] * x) for p in points)


def compare(ours, revit):
    """What `ours` is beside `revit`, and how far its ends or middle are off."""
    (_, kind, a), (_, other, b) = ours, revit
    if a is None or b is None or kind != other:
        return "of another kind", None
    turned = [np.abs(a - c).max(axis=0) for c in (b, b[::-1])]
    plan, z = min((max(d[0], d[1]), d[2]) for d in turned)
    if max(plan, z) <= NEAR_FEET:
        return "the same" if max(plan, z) <= TOLERANCE_FEET else "within 0.001 ft", max(plan, z)
    if plan <= NEAR_FEET:
        return "the same in plan, at another height", z
    if kind == "line" and off_line(a, b[0], b[1]) <= NEAR_FEET:
        return "on the same line, longer or shorter", plan
    return "another line", plan


def bodies(path, guids):
    """GlobalId -> (the corners of its body, the height of its storey), in Revit's internal feet."""
    model = ifcopenshell.open(path)
    scale = ifcopenshell.util.unit.calculate_unit_scale(model)
    internal = site_frame(model)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    out = {}
    for guid in guids:
        wall = model.by_guid(guid)
        try:
            shape = ifcopenshell.geom.create_shape(settings, wall)
        except RuntimeError:
            continue
        corners = np.asarray(internal(np.array(shape.geometry.verts).reshape(-1, 3)))
        storey = ifcopenshell.util.element.get_container(wall)
        level = math.nan
        if storey and storey.ObjectPlacement:
            place = ifcopenshell.util.placement.get_local_placement(storey.ObjectPlacement)
            level = np.asarray(internal(np.array([place[:3, 3]]) * scale))[0][2]
        out[guid] = (corners, level)
    return out


def where_revit_has_them(ours, revit, revit_path, elsewhere, other_ends):
    """Count what Revit's own body and storey say of the curves that aren't the same."""
    near = lambda a, b: abs(a - b) <= NEAR_FEET
    found = collections.Counter()
    for guid, (corners, level) in bodies(revit_path, elsewhere + other_ends).items():
        a, b = ours[guid][2], revit[guid][2]
        if guid in elsewhere:
            z = b[0][2]
            at = [name for name, height in (("its body's foot", corners[:, 2].min()), ("its storey", level)) if near(z, height)]
            found[f"another height: Revit's is at {' and '.join(at) or 'neither'}, {'higher' if z > a[0][2] else 'lower'} than here"] += 1
            continue
        along = (b[1] - b[0]) / np.linalg.norm(b[1] - b[0])
        body = sorted((corners - b[0]) @ along)
        for here, there, end, out in zip(sorted((a - b[0]) @ along), sorted((b - b[0]) @ along), (body[0], body[-1]), (-1, 1)):
            if not near(here, there):
                at = "both" if near(there, end) and near(here, end) else "Revit's" if near(there, end) else "rvt-rs's" if near(here, end) else "neither"
                way = "further out" if (there - here) * out > 0 else "further in"
                found[f"another end: Revit's is {way}, and at the end of its body is {at}"] += 1
    for what, count in sorted(found.items()):
        print(f"wall axes at {what}: {count}")


def main(ours_path, revit_path):
    ours, revit = axes(ours_path), axes(revit_path)
    both = [guid for guid in revit if guid in ours]
    have = {name: {g for g in both if side[g][1]} for name, side in (("rvt-rs", ours), ("Revit", revit))}
    paired = have["Revit"] & have["rvt-rs"]
    print(
        f"wall axes: of {len(both)} walls in both files, Revit gives {len(have['Revit'])} an Axis and rvt-rs {len(have['rvt-rs'])};"
        f" only Revit {len(have['Revit'] - paired)}, only rvt-rs {len(have['rvt-rs'] - paired)}"
    )
    counts, worst, elsewhere, other_ends = collections.Counter(), {}, [], []
    for guid in sorted(paired):
        kind = revit[guid][1]
        what, off = compare(ours[guid], revit[guid])
        counts[kind, what] += 1
        if what == "the same in plan, at another height":
            elsewhere.append(guid)
        elif what == "on the same line, longer or shorter":
            other_ends.append(guid)
        if what != "the same" and off is not None:
            worst.setdefault((kind, what), []).append((off, ours[guid][0]))
    for (kind, what), count in sorted(counts.items(), key=lambda item: (item[0][0] != "line", item[0][1] != "the same", item[0])):
        print(f"wall axes: {kind}, {what}: {count}")
    where_revit_has_them(ours, revit, revit_path, elsewhere, other_ends)
    for (kind, what), found in sorted(worst.items()):
        found.sort(key=lambda pair: (-pair[0], pair[1]))
        print(f"  {kind}, {what}, furthest off: " + ", ".join(f"{tag} by {off:.4f} ft" for off, tag in found[:5]))


if __name__ == "__main__":
    main(*sys.argv[1:3])
