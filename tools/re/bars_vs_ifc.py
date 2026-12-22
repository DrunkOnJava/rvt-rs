#!/usr/bin/env python3
"""Score the reinforcing bars rvt-rs writes against Revit's own IFC export (RE-543).

Pairs the IfcReinforcingBars of the two files by name, which holds the Revit element and, up to
Revit 2024, the bar's place in its set. Counts how many pair and, of those, how many have Revit's
centre lines and radius, GlobalId, type, material, container, groups and BarLength. With
--by-element the two files' bars are paired by element, the solids of all its bars together, for two
files of the two forms: up to Revit 2024 one bar each, later one element for a set. A centre line is the
points of its IfcIndexedPolyCurve, each within 0.001 ft of Revit's in Revit's internal frame (the
site placement of each file undone), and its arcs. Prints counts alone, so the same lines are kept
of a held-out model.

Needs IfcOpenShell and numpy.

Usage:

    python3 tools/re/bars_vs_ifc.py <rvt-rs.ifc> <revit.ifc> [--by-element]
"""

import re
import sys

import ifcopenshell
import ifcopenshell.util.element
import ifcopenshell.util.placement
import ifcopenshell.util.unit
import numpy as np
from ifc_common import site_frame

TOLERANCE_FEET = 1e-3
SOLIDS = "centre lines and radius"


def solids(bar, unit, frame):
    """The swept disks of a bar as (radius in feet, which pieces are arcs, points), in order."""
    matrix = ifcopenshell.util.placement.get_local_placement(bar.ObjectPlacement)
    out = []
    for representation in bar.Representation.Representations if bar.Representation else ():
        for item in representation.Items:
            if not item.is_a("IfcSweptDiskSolid") or not item.Directrix.is_a("IfcIndexedPolyCurve"):
                return None
            coordinates = item.Directrix.Points.CoordList
            points = np.array([matrix @ np.array([*p, 1.0]) for p in coordinates])[:, :3] * unit
            segments = item.Directrix.Segments or ()
            arcs = tuple(s.is_a("IfcArcIndex") for s in segments) or (False,) * (len(points) - 1)
            out.append((item.Radius * unit / 0.3048, arcs, frame(points)))
    return out


def same_solids(ours, revit):
    if ours is None or revit is None or len(ours) != len(revit):
        return False
    return all(
        abs(a[0] - b[0]) <= TOLERANCE_FEET
        and a[1] == b[1]
        and a[2].shape == b[2].shape
        and np.abs(a[2] - b[2]).max() <= TOLERANCE_FEET
        for a, b in zip(ours, revit)
    )


def same_length(ours, revit):
    if ours is None or revit is None:
        return ours is revit
    return abs(ours - revit) <= TOLERANCE_FEET * 0.3048


def by_element(bars):
    """The bars of each element as one, with the solids of all and the first's other values."""
    out = {}
    for name, bar in bars.items():
        element = re.sub(r"(:\d+): \d+$", r"\1", name)
        if element not in out:
            out[element] = {**bar, SOLIDS: list(bar[SOLIDS] or ())}
        else:
            out[element][SOLIDS] += bar[SOLIDS] or ()
    return out


def read(path):
    model = ifcopenshell.open(path)
    unit = ifcopenshell.util.unit.calculate_unit_scale(model)
    frame = site_frame(model)
    bars, twice = {}, 0
    for bar in model.by_type("IfcReinforcingBar"):
        kind = ifcopenshell.util.element.get_type(bar)
        container = ifcopenshell.util.element.get_container(bar)
        material = ifcopenshell.util.element.get_material(bar)
        sets = ifcopenshell.util.element.get_psets(bar)
        length = sets.get("Pset_ReinforcingBarCommon", {}).get("BarLength")
        groups = [rel.RelatingGroup for rel in bar.HasAssignments if rel.is_a("IfcRelAssignsToGroup")]
        twice += bar.Name in bars
        bars[bar.Name] = {
            SOLIDS: solids(bar, unit, frame),
            "GlobalId": bar.GlobalId,
            "type": kind and (kind.is_a(), kind.Name, kind.GlobalId),
            "material": material and (material.is_a(), getattr(material, "Name", None)),
            "container": container
            and (container.is_a(), container.Name if container.is_a("IfcBuildingStorey") else None),
            "groups": sorted((g.is_a(), g.Name, g.ObjectType, g.GlobalId) for g in groups),
            "BarLength": length and length * unit,
        }
    return bars, twice


def main(ours_path, revit_path, elements=False):
    (ours, our_twice), (revit, revit_twice) = read(ours_path), read(revit_path)
    if elements:
        ours, revit = by_element(ours), by_element(revit)
    both = ours.keys() & revit.keys()
    print(
        f"bars: Revit {len(revit)}, rvt-rs {len(ours)}; in both {len(both)}; "
        f"a name met twice: Revit {revit_twice}, rvt-rs {our_twice}"
    )
    equal = {SOLIDS: same_solids, "BarLength": same_length}
    # A set's bars are each in a group where one element for the set is in none.
    form = ("GlobalId", "groups") if elements else ()
    for field in (SOLIDS, "GlobalId", "type", "material", "container", "groups", "BarLength"):
        if field in form:
            continue
        test = equal.get(field, lambda a, b: a == b)
        same = sum(test(ours[name][field], revit[name][field]) for name in both)
        print(f"bars: the same {field} {same}, another {len(both) - same}")


if __name__ == "__main__":
    paths = [argument for argument in sys.argv[1:] if argument != "--by-element"]
    if len(paths) != 2:
        sys.exit(__doc__)
    main(*paths, elements=len(sys.argv) > 3)
