#!/usr/bin/env python3
"""The ground, against Revit's export (RE-643).

Revit writes the ground of a project from before toposolids as the body of its `IfcSite` and names the site
after it. From Revit 2026 on it writes any further surface as an `IfcGeographicElement`, and in IFC2X3 every
surface is an `IfcBuildingElementProxy`. This reads both exports and says of the site and of each such element that has a Tag: whether the name, the predefined type,
the storey, the GlobalId and the type object's name, Tag and GlobalId are Revit's, and how far the corners of
each body are from the other's surface, in millimetres, with the area of both. Revit joins facets that lie in
one plane, so the corners themselves needn't be the same. The bodies are compared in the project's internal
frame. Counts and distances only.

The last line takes all the surfaces of a ground together, however each export divides them, and says in fixed
words how close the two are, so that a held-out model's can be kept.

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
from names_vs_ifc import BUILT_IN_NAMES, built_in_families  # noqa: E402
from surface_distance import distances  # noqa: E402

FEET_TO_MM = 304.8


def body(product, settings, frame):
    """The triangles of a product's body, internal feet, or None."""
    if not product.Representation:
        return None
    try:
        shape = ifcopenshell.geom.create_shape(settings, product)  # held: a chained .geometry reads back empty
    except RuntimeError:
        return None
    points = np.array(shape.geometry.verts).reshape(-1, 3)
    faces = np.array(shape.geometry.faces).reshape(-1, 3)
    return frame(points)[faces] if len(faces) else None


def farthest(one, other):
    """How far the corner of `one` that is farthest from the surface of `other` is from it, millimetres."""
    corners = np.unique(one.reshape(-1, 3).round(9), axis=0)
    return float(distances(corners, other).max()) * FEET_TO_MM


def area(triangles):
    """The area of a surface, square feet."""
    across = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    return float(np.linalg.norm(across, axis=1).sum()) / 2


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
            "PredefinedType": getattr(product, "PredefinedType", None),
            "storey": storey_of(product),
            "type object": type_of(product),
        }
    return out


def ground_words():
    """What Revit calls a surface of the ground and a sub-region of it, in every language."""
    called = built_in_families(BUILT_IN_NAMES.read_text(encoding="utf-8"))
    return {name for name, means in called.items() if {english for english, _ in means} & {"Surface", "Subregion"}}


def in_words(value, bounds, last):
    return next((word for bound, word in bounds if value <= bound), last)


def together(ours, revit):
    """How close the two grounds are, each taken whole."""
    words = ground_words()
    whole = []
    for found in (ours, revit):
        parts = [surface for key, (said, surface) in found.items() if surface is not None and (key == "the site" or said["Name"].split(":")[0] in words)]
        whole.append(np.concatenate(parts) if parts else None)
    if whole[1] is None:
        return "ground in all: Revit's export has none"
    if whole[0] is None:
        return "ground in all: only Revit's"
    apart = max(farthest(whole[0], whole[1]), farthest(whole[1], whole[0]))
    sizes = [area(surface) for surface in whole]
    off = abs(sizes[0] - sizes[1]) / sizes[1]
    near = in_words(apart, [(0.01, "within 0.01 mm"), (1, "within 1 mm"), (50, "within 5 cm")], "further than 5 cm")
    same = in_words(off, [(1e-6, "within a millionth"), (1e-4, "within 0.01%"), (1e-2, "within 1%")], "off by more than 1%")
    return f"ground in all: every corner {near} of the other's surface, the area {same}"


def read(path):
    model = ifcopenshell.open(path)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    frame = site_frame(model)
    found = {}
    site = the_site(model)
    if site:
        found["the site"] = (facts(site), body(site, settings, frame))
    old = model.schema == "IFC2X3"
    words = ground_words()
    for element in model.by_type("IfcBuildingElementProxy" if old else "IfcGeographicElement"):
        named = (element.Name or "").split(":")
        if len(named) == 2 and named[1] == element.Tag and (not old or named[0] in words):
            found[element.Tag] = (facts(element), body(element, settings, frame))
    return found, bool(model.by_type("IfcPropertySet"))


def main():
    (ours, _), (revit, has_sets) = read(sys.argv[1]), read(sys.argv[2])
    site = revit.get("the site")
    if len(revit) < 2 and (site is None or site[1] is None):
        print("ground: Revit's export has none")
        return
    print(f"ground: surfaces that are elements: Revit {len(revit) - 1}, rvt-rs {len(ours) - 1}, both {len(revit.keys() & ours.keys()) - 1}")
    for key, (theirs, surface) in sorted(revit.items(), key=lambda item: (item[0] != "the site", item[0])):
        if key not in ours:
            print(f"  {key}: not in rvt-rs's export")
            continue
        mine, our_surface = ours[key]
        if not has_sets:  # an export without property sets says nothing of `Reference`
            theirs = {what: value for what, value in theirs.items() if what != "Reference"}
        differ = [f"{what} {mine[what]!r}, Revit's {theirs[what]!r}" for what in theirs if mine.get(what) != theirs[what]]
        said = "all as in Revit's" if not differ else "; ".join(differ)
        if surface is None or our_surface is None:
            shape = "no body in either" if surface is our_surface else ("only Revit's has a body" if our_surface is None else "only rvt-rs's has a body")
        else:
            shape = (
                f"Revit's corners are within {farthest(surface, our_surface):.3f} mm of our surface, ours within "
                f"{farthest(our_surface, surface):.3f} mm of Revit's; area {area(our_surface):.3f} ft2, Revit's {area(surface):.3f}"
            )
        print(f"  {key}: {len(theirs) - len(differ)} of {len(theirs)} facts equal ({said}); {shape}")
    print(together(ours, revit))


if __name__ == "__main__":
    main()
