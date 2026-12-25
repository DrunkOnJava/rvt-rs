#!/usr/bin/env python3
"""The ground, against Revit's export (RE-643).

Revit writes the ground of a project from before toposolids as the body of its `IfcSite` and names the site
after it. From Revit 2026 on it writes any further surface as an `IfcGeographicElement`. This reads both
exports and says of the site and of each such element that has a Tag: whether the name, the predefined type,
the storey, the GlobalId and the type object's name, Tag and GlobalId are Revit's, and how far the points of
one body are from the nearest of the other, in millimetres. The bodies are compared in the project's internal
frame. Counts and distances only.

    python3 tools/re/ground_vs_ifc.py <rvt-rs's export>.ifc <Revit's export>.ifc

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).
"""

import os
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ifc_common import site_frame  # noqa: E402

FEET_TO_MM = 304.8


def corners(product, settings, frame):
    """The points of a product's body, internal feet, or None."""
    if not product.Representation:
        return None
    try:
        shape = ifcopenshell.geom.create_shape(settings, product)  # held: a chained .geometry reads back empty
    except RuntimeError:
        return None
    points = np.array(shape.geometry.verts).reshape(-1, 3)
    return frame(points) if len(points) else None


def farthest(points, others):
    """How far the point of `points` that is farthest from any of `others` is from it, in millimetres."""
    worst = 0.0
    for start in range(0, len(points), 512):
        part = points[start : start + 512]
        nearest = np.sqrt(((part[:, None, :] - others[None, :, :]) ** 2).sum(-1)).min(1)
        worst = max(worst, float(nearest.max()))
    return worst * FEET_TO_MM


def storey_of(element):
    for relation in getattr(element, "ContainedInStructure", None) or []:
        return relation.RelatingStructure.Name
    return None


def type_of(element):
    kind = ifcopenshell.util.element.get_type(element)
    return (kind.is_a(), kind.Name, kind.Tag, kind.GlobalId) if kind else None


def the_site(model):
    """The site of the project. Revit writes some families as an IfcSite of their own in a storey (RE-524)."""
    for project in model.by_type("IfcProject"):
        for relation in project.IsDecomposedBy:
            for whole in relation.RelatedObjects:
                if whole.is_a("IfcSite"):
                    return whole
    return None


def facts(product):
    """What is said of a surface, by name."""
    site = product.is_a("IfcSite")
    sets = ifcopenshell.util.element.get_psets(product, psets_only=True)
    out = {
        "Name": product.Name,
        "LongName": product.LongName if site else None,
        "GlobalId": product.GlobalId,
        "Reference": next((s["Reference"] for s in sets.values() if "Reference" in s), None),
    }
    if not site:
        out |= {
            "PredefinedType": product.PredefinedType,
            "storey": storey_of(product),
            "type object": type_of(product),
        }
    return out


def read(path):
    model = ifcopenshell.open(path)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    frame = site_frame(model)
    found = {}
    site = the_site(model)
    if site:
        found["the site"] = (facts(site), corners(site, settings, frame))
    # IFC2X3 has no such class: Revit puts the whole ground in the site there.
    for element in [] if model.schema == "IFC2X3" else model.by_type("IfcGeographicElement"):
        if element.Tag and (element.Name or "").endswith(":" + element.Tag) and element.Name.count(":") == 1:
            found[element.Tag] = (facts(element), corners(element, settings, frame))
    return found, bool(model.by_type("IfcPropertySet"))


def main():
    (ours, _), (revit, has_sets) = read(sys.argv[1]), read(sys.argv[2])
    site = revit.get("the site")
    if len(revit) < 2 and (site is None or site[1] is None):
        print("ground: Revit's export has none")
        return
    print(f"ground: surfaces that are elements: Revit {len(revit) - 1}, rvt-rs {len(ours) - 1}, both {len(revit.keys() & ours.keys()) - 1}")
    for key, (theirs, points) in sorted(revit.items(), key=lambda item: (item[0] != "the site", item[0])):
        if key not in ours:
            print(f"  {key}: not in rvt-rs's export")
            continue
        mine, our_points = ours[key]
        if not has_sets:  # an export without property sets says nothing of `Reference`
            theirs = {what: value for what, value in theirs.items() if what != "Reference"}
        differ = [f"{what} {mine[what]!r}, Revit's {theirs[what]!r}" for what in theirs if mine.get(what) != theirs[what]]
        said = "all as in Revit's" if not differ else "; ".join(differ)
        if points is None or our_points is None:
            body = "no body in either" if points is our_points else ("only Revit's has a body" if our_points is None else "only rvt-rs's has a body")
        else:
            body = (
                f"points {len(our_points)}, Revit's {len(points)}; Revit's are within {farthest(points, our_points):.3f} mm of ours, "
                f"ours within {farthest(our_points, points):.3f} mm of Revit's"
            )
        print(f"  {key}: {len(theirs) - len(differ)} of {len(theirs)} facts equal ({said}); {body}")


if __name__ == "__main__":
    main()
