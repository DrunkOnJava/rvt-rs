#!/usr/bin/env python3
"""Whether the order of the walls decides the common set of a door that cuts two of them (RE-602, #2053).

Reads Revit's export alone and prints counts. An opening that nothing fills, in a wall, is a second
opening of the door or window whose type its common set's Reference names and whose own opening is
nearest, less than 0.5 m away and in another wall. For each it counts which common set the opening
has, which the door or window has, and whether the wall's ElementId is below the door's.

Usage:

    python3 tools/re/second_opening_sets.py <revit.ifc>

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins) and numpy.
"""

import collections
import sys

import ifcopenshell
import ifcopenshell.geom
import numpy

NEAR_METRES = 0.5
OPENING_SET = "Pset_OpeningElementCommon"


def references(element):
    """The Reference of each property set of `element`, by the set's name; None in a set without one."""
    out = {}
    for rel in element.IsDefinedBy or ():
        if rel.is_a("IfcRelDefinesByProperties") and rel.RelatingPropertyDefinition.is_a("IfcPropertySet"):
            props = {p.Name: p for p in rel.RelatingPropertyDefinition.HasProperties}
            value = getattr(props.get("Reference"), "NominalValue", None)
            out[rel.RelatingPropertyDefinition.Name] = value.wrappedValue if value else None
    return out


def box(settings, product):
    """The corners of the product's box, metres; None where IfcOpenShell can't mesh it."""
    try:
        shape = ifcopenshell.geom.create_shape(settings, product)
    except RuntimeError:
        return None
    points = numpy.array(shape.geometry.verts).reshape(-1, 3)
    return (points.min(0), points.max(0)) if len(points) else None


def gap(a, b):
    """How far apart two boxes are."""
    return float(numpy.linalg.norm(numpy.maximum(numpy.maximum(a[0] - b[1], b[0] - a[1]), 0)))


def host(opening):
    return next((rel.RelatingBuildingElement for rel in opening.VoidsElements or ()), None)


def main(argv):
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    model = ifcopenshell.open(argv[1])
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)

    fillings = []
    for element in model.by_type("IfcDoor") + model.by_type("IfcWindow"):
        sets = references(element)
        own = f"Pset_{element.is_a()[3:]}Common"
        name = own if own in sets else OPENING_SET if OPENING_SET in sets else None
        opening = next((rel.RelatingOpeningElement for rel in element.FillsVoids or ()), None)
        which = "its own set" if name == own else "the opening's set" if name else "neither set"
        fillings.append((element, which, sets.get(name), opening, box(settings, opening or element)))

    pairs = collections.Counter()
    paired = {}
    for opening in model.by_type("IfcOpeningElement"):
        wall = host(opening)
        if opening.HasFillings or wall is None or not wall.is_a("IfcWall"):
            continue
        sets = references(opening)
        name = next((n for n in ("Pset_DoorCommon", "Pset_WindowCommon", OPENING_SET) if sets.get(n)), None)
        at = box(settings, opening) if name else None
        if at is None:
            continue
        near = [
            (gap(at, place), element.id(), element, which)
            for element, which, reference, own_opening, place in fillings
            if place is not None and reference == sets[name] and not (own_opening and host(own_opening) == wall)
        ]
        distance, _, element, which = min(near, default=(NEAR_METRES, 0, None, None))
        if distance >= NEAR_METRES:
            continue
        order = "below" if int(wall.Tag) < int(element.Tag) else "above"
        pairs[(order, "the opening's set" if name == OPENING_SET else "the door's or window's set", which)] += 1
        paired[element.id()] = (order, which)

    version = model.by_type("IfcApplication")[0].Version
    print(f"second openings of doors and windows, in an export by Revit {version}: {sum(pairs.values())}")
    for (order, opening_has, which), n in sorted(pairs.items()):
        doors = sum(1 for pair in paired.values() if pair == (order, which))
        print(f"  wall's ElementId {order} the door's: {n} openings with {opening_has}, of {doors} doors or windows with {which}")
    rest = collections.Counter(which for element, which, *_ in fillings if element.id() not in paired)
    print("doors and windows with no second opening: " + ", ".join(f"{n} with {which}" for which, n in sorted(rest.items())))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
