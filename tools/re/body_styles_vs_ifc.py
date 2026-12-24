#!/usr/bin/env python3
"""Compare the surface styles on each element's body with Revit's own export (RE-589).

Revit's export gives every item of a body an `IfcStyledItem`, and that's where most viewers
read a colour and a transparency. For every element with a `Tag` and a body in both files
(openings excluded) this reads the style of each item of the body, through a mapped item to
the items it stands for, and the area under it. By class it counts:

    both           elements with a body in both files
    apart          those of several layers that Revit's export writes as one solid
    revit          the others whose every item Revit's export styles
    styled         those of them whose every item rvt-rs styles
    names          those whose styles are the ones Revit's export has, by name
    shares         those where each of these covers the same share of the body, within 1 %
    wrong          those with a style that Revit's export doesn't have there
    extra          elements every item of which rvt-rs styles and Revit's export doesn't

A style on under 0.1 % of a body isn't counted. Face sets and faceted breps are read from the file.
Any other item is meshed on its own, with no opening cut out of it. Products of one `Tag` count
as one body, since Revit's export gives the flights and stringers of an old stair the stair's.

Revit writes a wall, floor or ceiling of several layers as an item for each only in IFC4's
Reference View (revit-ifc's `ExporterUtil.CanExportParts`, CLEANROOM.md source 5). In any other
view it's one solid in one style, which says nothing of the layers. So where the export is in
another view, an element of several layers that has several styles here and one item there is
`apart`, and in none of the other columns.

The first line says which view the export is in. The next say how many styles both files have by
name, and on how many of those the colour or the transparency differs, by over 0.01.

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).

Usage:

    python3 tools/re/body_styles_vs_ifc.py <rvt-rs.ifc> <revit.ifc> [CLASS]

With a class, such as IfcDoor, it lists the elements of it whose styles or shares differ.
"""

import collections
import re
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element
import ifcopenshell.util.unit
import numpy as np

SAME_SHARE = 0.01
LEAST_SHARE = 1e-3
SAME_COLOUR = 0.01
COLUMNS = ("both", "apart", "revit", "styled", "names", "shares", "wrong", "extra")
SETTINGS = ifcopenshell.geom.settings()


def triangles_area(vertices, triangles):
    a, b, c = (vertices[triangles[:, corner]] for corner in range(3))
    return float(np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2)


def polygon_area(points):
    points = np.asarray(points, dtype=float)
    return float(np.linalg.norm(np.cross(points, np.roll(points, -1, axis=0)).sum(axis=0)) / 2)


def item_area(item, metres):
    """The area of a representation item's surface, square metres, where a coordinate of its
    file is `metres` long. IfcOpenShell's own meshes are in metres."""
    if item.is_a("IfcTriangulatedFaceSet"):
        points = np.array(item.Coordinates.CoordList, dtype=float) * metres
        return triangles_area(points, np.array(item.CoordIndex, dtype=int) - 1)
    if item.is_a("IfcPolygonalFaceSet"):
        points = np.array(item.Coordinates.CoordList, dtype=float) * metres
        area = 0.0
        for face in item.Faces:
            area += polygon_area(points[np.array(face.CoordIndex) - 1])
            for hole in getattr(face, "InnerCoordIndices", None) or ():
                area -= polygon_area(points[np.array(hole) - 1])
        return area
    # An advanced brep's faces are bounded by edges, not polygons: it's meshed below.
    if item.is_a("IfcManifoldSolidBrep") and not item.is_a("IfcAdvancedBrep"):
        area = 0.0
        for face in item.Outer.CfsFaces:
            outer = [b for b in face.Bounds if b.is_a("IfcFaceOuterBound")] or face.Bounds[:1]
            for bound in face.Bounds:
                sign = 1 if bound in outer else -1
                corners = np.array([p.Coordinates for p in bound.Bound.Polygon], dtype=float)
                area += sign * polygon_area(corners * metres)
        return area
    try:
        shape = ifcopenshell.geom.create_shape(SETTINGS, item)
    except RuntimeError:
        return 0.0
    shape = getattr(shape, "geometry", shape)
    points = np.array(shape.verts, dtype=float).reshape(-1, 3)
    triangles = np.array(shape.faces, dtype=int).reshape(-1, 3)
    return triangles_area(points, triangles) if len(triangles) else 0.0


def surface_styles(model):
    """The name of each styled item's surface style by the item's id, and each style's
    colour and transparency by its name."""
    of_item, looks = {}, {}
    for styled in model.by_type("IfcStyledItem"):
        for style in styled.Styles:
            inner = style.Styles if style.is_a("IfcPresentationStyleAssignment") else [style]
            for surface in inner:
                if not surface.is_a("IfcSurfaceStyle"):
                    continue
                if styled.Item is not None:
                    of_item[styled.Item.id()] = surface.Name
                for shading in surface.Styles:
                    if shading.is_a("IfcSurfaceStyleShading"):
                        colour = shading.SurfaceColour
                        clear = getattr(shading, "Transparency", None) or 0.0
                        looks[surface.Name] = (colour.Red, colour.Green, colour.Blue, clear)
    return of_item, looks


def view_of(model):
    """The view a file's header names, such as `ReferenceView_V1.2`."""
    description = " ".join(model.header.file_description.description)
    named = re.search(r"ViewDefinition \[([^]]*)\]", description)
    return named.group(1).strip() if named else "none"


def layers_of(element):
    """How many layers the material of an element has, 0 where it isn't a set of layers."""
    material = ifcopenshell.util.element.get_material(element, should_skip_usage=True)
    layered = material is not None and material.is_a("IfcMaterialLayerSet")
    return len(material.MaterialLayers) if layered else 0


def bodies(path, only=None):
    """Tag -> (class, area by style name, None for no style, number of items, number of layers)
    of each element with a body, each style's look by its name, and the file's view."""
    model = ifcopenshell.open(path)
    of_item, looks = surface_styles(model)
    metres = ifcopenshell.util.unit.calculate_unit_scale(model)
    areas = {}

    def items(item, own=None):
        own = of_item.get(item.id()) or own
        if item.is_a("IfcMappedItem"):
            for mapped in item.MappingSource.MappedRepresentation.Items:
                yield from items(mapped, own)
            return
        if item.id() not in areas:
            areas[item.id()] = item_area(item, metres)
        yield own, areas[item.id()]

    found = {}
    for element in model.by_type("IfcElement"):
        tag = element.Tag
        if element.is_a("IfcOpeningElement") or not tag or not element.Representation:
            continue
        if only is not None and tag not in only:
            continue
        new = (element.is_a(), collections.Counter(), 0, 0)
        entity, styles, count, layers = found.get(tag, new)
        for representation in element.Representation.Representations:
            if representation.RepresentationIdentifier == "Body":
                for item in representation.Items:
                    for style, area in items(item):
                        styles[style] += area
                        count += 1
        if sum(styles.values()) > 0:
            found[tag] = (entity, styles, count, max(layers, layers_of(element)))
    return found, looks, view_of(model)


def shares(styles):
    whole = sum(styles.values())
    return {name: area / whole for name, area in styles.items() if area > LEAST_SHARE * whole}


def main(argv):
    theirs, their_looks, view = bodies(argv[2])
    ours, our_looks, _ = bodies(argv[1], theirs)
    layered_view = view.startswith("ReferenceView")
    wanted = argv[3] if len(argv) > 3 else None
    counts = collections.defaultdict(collections.Counter)
    for tag in sorted(ours, key=lambda tag: (len(tag), tag)):
        entity, revit, items, layers = theirs[tag]
        own, count = ours[tag][1], counts[entity]
        count["both"] += 1
        layered = max(layers, ours[tag][3]) > 1
        if not layered_view and layered and items == 1 and len(own.keys() - {None}) > 1:
            count["apart"] += 1
            continue
        if None in revit:
            count["extra"] += None not in own
            continue
        count["revit"] += 1
        count["styled"] += None not in own
        mine, expected = shares(own), shares(revit)
        same = mine.keys() == expected.keys()
        alike = same and all(abs(mine[n] - expected[n]) <= SAME_SHARE for n in expected)
        count["names"] += same
        count["shares"] += alike
        count["wrong"] += bool(mine.keys() - expected.keys() - {None})
        if entity == wanted and not alike:
            print("differs", tag, "rvt-rs", mine, "Revit", expected)
    both = our_looks.keys() & their_looks.keys()
    other = [
        name
        for name in both
        if any(abs(a - b) > SAME_COLOUR for a, b in zip(our_looks[name], their_looks[name]))
    ]
    print(f"view of Revit's export: {view}")
    print(f"surface styles in both files, by name: {len(both)}")
    print(f"with another colour or transparency in Revit's export: {len(other)}")
    print(f"{'':26}" + "".join(f"{column:>8}" for column in COLUMNS))
    total = collections.Counter()
    for entity, count in sorted(counts.items(), key=lambda pair: (-pair[1]["both"], pair[0])):
        total.update(count)
        print(f"{entity:26}" + "".join(f"{count[column]:8}" for column in COLUMNS))
    print(f"{'total':26}" + "".join(f"{total[column]:8}" for column in COLUMNS))


if __name__ == "__main__":
    main(sys.argv)
