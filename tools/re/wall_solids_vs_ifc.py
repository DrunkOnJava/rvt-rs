#!/usr/bin/env python3
"""Hold what a wall's saved solid gives of its quantities to Revit's own IFC export (RE-569).

revit-ifc's `PropertyUtil.CreateWallBaseQuantities` (CLEANROOM.md source 5) adds up, over the
solids it gets for a wall, each one's volume for `NetVolume` and the area of its largest
vertical face for `NetSideArea`. `probes/examples/probe_re569_wall_solids.rs` prints the solid
of each wall's saved graphics with its volume and its vertical faces.

For every wall both files hold and Revit's export gives quantities, this counts
  - whether the solid's volume is Revit's `NetVolume`,
  - whether its largest vertical face is Revit's `NetSideArea`, or Revit's export gives the wall
    a volume alone: by how many layers the wall has in Revit's export, whether the solid is
    closed and in one piece, and whether a vertical face of 10 square feet or more lies between
    the wall's two sides. For a wall of one layer: by whether it has more than four vertical
    faces, and whether it has a sloped face and a mitred end.
A value is equal within a relative 1e-5, or 1e-6 in SI units where that is larger.

    python3 tools/re/wall_solids_vs_ifc.py [-v] <probe.jsonl> <revit-export.ifc>

`-v` lists the walls that aren't as Revit's. Needs IfcOpenShell.
"""

import collections
import json
import sys

import ifcopenshell
import ifcopenshell.util.element
import ifcopenshell.util.unit

FOOT = 0.3048
BETWEEN_SQUARE_FEET = 10.0
SAME_PLANE_FEET = 1e-3
SQUARE_COSINE = 1e-3


def quantities(model):
    """ElementId -> {name: value, SI} of each wall's base quantities."""
    scale = {
        unit: ifcopenshell.util.unit.calculate_unit_scale(model, unit) for unit in ("AREAUNIT", "VOLUMEUNIT", "LENGTHUNIT")
    }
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
                    values[quantity.Name] = value * scale[unit]
        for wall in relation.RelatedObjects:
            if wall.is_a("IfcWall") and wall.Tag:
                out[wall.Tag] = values
    return out


def one_layer(model):
    """The ElementIds of the walls Revit's export gives one material and no layers."""
    found = set()
    for wall in model.by_type("IfcWall"):
        material = ifcopenshell.util.element.get_material(wall, should_skip_usage=True)
        if material is not None and material.is_a("IfcMaterial"):
            found.add(wall.Tag)
    return found


def near(a, b):
    return abs(a - b) <= max(1e-5 * abs(b), 1e-6)


def shape(faces):
    """The largest vertical face's area, the largest one's between the two sides, and whether one is mitred."""
    largest = max(faces)
    parallel, mitred = [], False
    for area, x, y, at in faces:
        cosine = x * largest[1] + y * largest[2]
        if abs(cosine) >= 1 - SQUARE_COSINE:
            parallel.append((at if cosine > 0 else -at, area))
        elif abs(cosine) > SQUARE_COSINE:
            mitred = True
    low, high = min(parallel)[0], max(parallel)[0]
    between = [area for at, area in parallel if low + SAME_PLANE_FEET < at < high - SAME_PLANE_FEET]
    return largest[0], max(between, default=0.0), mitred


def main():
    args = [arg for arg in sys.argv[1:] if arg != "-v"]
    if len(args) != 2:
        print(__doc__)
        return 2
    model = ifcopenshell.open(args[1])
    revit, single = quantities(model), one_layer(model)
    volumes, areas, listed, several = collections.Counter(), collections.Counter(), [], 0
    with open(args[0], encoding="utf-8") as lines:
        walls = [json.loads(line) for line in lines if line.startswith("{")]
    for wall in walls:
        tag = str(wall["id"])
        theirs = revit.get(tag)
        solids = [solid for solid in wall["solids"] if solid["faces"]]
        if theirs is None or not solids:
            continue
        if len(solids) > 1 or not solids[0]["vertical"]:
            several += 1
            continue
        solid = solids[0]
        if "NetVolume" in theirs:
            same = near(abs(solid["volume"]) * FOOT**3, theirs["NetVolume"])
            volumes["equal" if same else "different"] += 1
            if not same:
                listed.append((tag, "NetVolume", abs(solid["volume"]) * FOOT**3, theirs["NetVolume"]))
        largest, between, mitred = shape(solid["vertical"])
        whole = "closed, one piece" if solid["closed"] and solid["pieces"] == 1 else "open or in pieces"
        if tag in single:
            kind = (
                "one layer",
                whole,
                "up to 4 vertical faces" if len(solid["vertical"]) <= 4 else "more vertical faces",
                "sloped and mitred" if solid["sloped"] and mitred else "",
            )
        else:
            kind = ("several layers", whole, "a face between the sides" if between >= BETWEEN_SQUARE_FEET else "none between the sides", "")
        if "NetSideArea" not in theirs:
            verdict = "volume alone"
        else:
            verdict = "equal" if near(largest * FOOT**2, theirs["NetSideArea"]) else "different"
        areas[(*kind, verdict)] += 1
        if verdict != "equal" and kind[1].startswith("closed"):
            listed.append((tag, "NetSideArea", largest * FOOT**2, theirs.get("NetSideArea")))
    print(f"{len(revit)} walls with quantities in Revit's export; {several} not in one solid with a vertical face")
    print(f"NetVolume by the solid's volume: equal {volumes['equal']}, different {volumes['different']}")
    print("NetSideArea by the largest vertical face:")
    for (*kind, verdict), count in sorted(areas.items()):
        print(f"  {count:5} {', '.join(part for part in kind if part)}: {verdict}")
    if "-v" in sys.argv:
        for row in listed:
            print("   ", *row)
    return 0


if __name__ == "__main__":
    sys.exit(main())
