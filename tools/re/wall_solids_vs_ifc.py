#!/usr/bin/env python3
"""Hold what a wall's saved solids give of its quantities to Revit's own IFC export (RE-569).

revit-ifc's `PropertyUtil.CreateWallBaseQuantities` (CLEANROOM.md source 5) takes, of each
solid of a wall, the largest vertical face's area for `NetSideArea`, the largest area inside
a vertical face's first loop for `GrossSideArea`, and the volume, and adds each up over the
solids. `probes/examples/probe_re569_wall_solids.rs` prints the solids of each wall's saved
graphics with those numbers.

For every wall both files hold and Revit's export gives quantities, this counts how many of
Revit's values the sums equal (a relative 1e-5, or 1e-6 in SI units where that is larger), by
how many solids the wall has. It counts beside them what the largest single face of all the
solids would give. A `GrossSideArea` of Revit's under its own `NetSideArea` is a first loop
that is a hole's, and is counted apart as well.

    python3 tools/re/wall_solids_vs_ifc.py [-v] <probe.jsonl> <revit-export.ifc>

`-v` lists the walls whose sums aren't Revit's. Needs IfcOpenShell.
"""

import collections
import json
import sys

import ifcopenshell
import ifcopenshell.util.unit

FOOT = 0.3048


def quantities(model):
    """ElementId -> {name: value, SI} of each wall's base quantities."""
    out = {}
    for relation in model.by_type("IfcRelDefinesByProperties"):
        held = relation.RelatingPropertyDefinition
        if not held.is_a("IfcElementQuantity") or held.Name != "Qto_WallBaseQuantities":
            continue
        values = {}
        for quantity in held.Quantities:
            for unit, field in (("AREAUNIT", "AreaValue"), ("VOLUMEUNIT", "VolumeValue"), ("LENGTHUNIT", "LengthValue")):
                value = getattr(quantity, field, None)
                if value is not None:
                    values[quantity.Name] = value * ifcopenshell.util.unit.calculate_unit_scale(model, unit)
        for wall in relation.RelatedObjects:
            if wall.is_a("IfcWall") and wall.Tag:
                out[wall.Tag] = values
    return out


def near(a, b):
    return abs(a - b) <= max(1e-5 * abs(b), 1e-6)


def main():
    args = [arg for arg in sys.argv[1:] if arg != "-v"]
    if len(args) != 2:
        print(__doc__)
        return 2
    revit = quantities(ifcopenshell.open(args[1]))
    counts = collections.defaultdict(collections.Counter)
    kinds = collections.Counter()
    listed = []
    with open(args[0], encoding="utf-8") as lines:
        walls = [json.loads(line) for line in lines if line.startswith("{")]
    for wall in walls:
        theirs = revit.get(str(wall["id"]))
        solids = [solid for solid in wall["solids"] if solid["faces"]]
        if theirs is None or not solids:
            continue
        several = "one solid" if len(solids) == 1 else "several solids"
        state = "partly read" if wall["partial"] else "whole"
        kinds[(several, state, "full set" if "NetSideArea" in theirs else "volume only")] += 1
        faces = [solid["vertical"] for solid in solids if solid["vertical"]]
        first = [[face[1] for face in solid if face[1] is not None] for solid in faces]
        ours = {
            "NetVolume": sum(abs(solid["volume"]) for solid in solids) * FOOT**3,
            "NetSideArea": sum(max(face[0] for face in solid) for solid in faces) * FOOT**2,
            "GrossSideArea": sum(max(loops, default=0.0) for loops in first) * FOOT**2,
        }
        single = max((face[0] for solid in faces for face in solid), default=0.0) * FOOT**2
        for name, value in ours.items():
            if name not in theirs:
                continue
            verdict = "equal" if near(value, theirs[name]) else "different"
            counts[(name, several, state)][verdict] += 1
            if verdict == "different":
                listed.append((wall["id"], name, round(value, 5), round(theirs[name], 5), len(solids), state))
        if "NetSideArea" in theirs:
            counts[("NetSideArea by the largest single face", several, state)]["equal" if near(single, theirs["NetSideArea"]) else "different"] += 1
        if theirs.get("GrossSideArea", 1.0) < theirs.get("NetSideArea", 0.0) * (1 - 1e-5):
            hole = near(ours["GrossSideArea"], theirs["GrossSideArea"])
            counts[("GrossSideArea under NetSideArea in Revit's export", several, state)]["equal" if hole else "different"] += 1
    print(f"{sum(kinds.values())} walls with quantities in Revit's export and solids in the saved graphics")
    for kind, count in sorted(kinds.items()):
        print(f"  {count:5} {', '.join(kind)}")
    for (name, several, state), verdicts in sorted(counts.items()):
        print(f"  {name}, {several}, {state}: equal {verdicts['equal']}, different {verdicts['different']}")
    if "-v" in sys.argv:
        for row in listed:
            print("   ", *row)
    return 0


if __name__ == "__main__":
    sys.exit(main())
