#!/usr/bin/env python3
"""The railings an export writes with no body, against the record boxes an
earlier export wrote for them and Revit's own bodies, and the stairs that
hold them (#1635, RE-509 section 3).

For each `IfcRailing` of the new export whose `BodySource` is
`none_railing_record_box_withheld`, prints the volume of the same railing's
body in the earlier export (its record box, matched by GlobalId), Revit's
body's volume (matched by `Tag`) and the fill, Revit's over the box's. Then,
for each stair such a railing is part of, the volume of the stair with all
its parts, in both exports and in Revit's. Volumes in cubic feet.

Usage:

    python3 -I tools/re/withheld_railings_vs_ifc.py BEFORE.ifc AFTER.ifc REVIT.ifc
"""

import sys

import ifcopenshell
import ifcopenshell.geom
import numpy as np

WITHHELD = "none_railing_record_box_withheld"
FOOT = 0.3048

SETTINGS = ifcopenshell.geom.settings()
SETTINGS.set("use-world-coords", True)


def volume(product):
    if product is None or not product.Representation:
        return 0.0
    try:
        shape = ifcopenshell.geom.create_shape(SETTINGS, product)
    except RuntimeError:
        return 0.0
    vertices = np.array(shape.geometry.verts).reshape(-1, 3) / FOOT
    triangles = np.array(shape.geometry.faces).reshape(-1, 3)
    if not len(triangles):
        return 0.0
    a, b, c = (vertices[triangles[:, i]] for i in range(3))
    return abs(np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6)


def whole(product):
    """The volume of a product and of every part it aggregates."""
    total = volume(product)
    for rel in product.IsDecomposedBy:
        for part in rel.RelatedObjects:
            total += whole(part)
    return total


def body_source(product):
    for rel in product.IsDefinedBy:
        definition = rel.RelatingPropertyDefinition
        if definition.is_a("IfcPropertySet"):
            for prop in definition.HasProperties:
                if prop.Name == "BodySource" and prop.NominalValue:
                    return prop.NominalValue.wrappedValue
    return None


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    before, after, revit = (ifcopenshell.open(path) for path in sys.argv[1:])
    by_tag = {element.Tag: element for element in revit.by_type("IfcElement")}
    stairs = set()
    print("railing\tname\tbox_ft3\trevit_ft3\tfill")
    for railing in after.by_type("IfcRailing"):
        if body_source(railing) != WITHHELD:
            continue
        box = volume(before.by_guid(railing.GlobalId))
        reference = by_tag.get(railing.Tag)
        revit_volume = volume(reference) if reference else None
        fill = f"{revit_volume / box:.4f}" if revit_volume and box else "-"
        shown = f"{revit_volume:.3f}" if revit_volume is not None else "-"
        print(f"{railing.Tag}\t{railing.Name}\t{box:.2f}\t{shown}\t{fill}")
        stairs.update(rel.RelatingObject.GlobalId for rel in railing.Decomposes)
    print("stair\tname\tbefore_ft3\tafter_ft3\trevit_ft3")
    for guid in sorted(stairs):
        stair = after.by_guid(guid)
        reference = by_tag.get(stair.Tag)
        shown = f"{whole(reference):.2f}" if reference else "-"
        print(f"{stair.Tag}\t{stair.Name}\t{whole(before.by_guid(guid)):.2f}\t{whole(stair):.2f}\t{shown}")


if __name__ == "__main__":
    main()
