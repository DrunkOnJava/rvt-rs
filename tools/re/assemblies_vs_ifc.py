#!/usr/bin/env python3
"""Score the element assemblies rvt-rs writes against Revit's own IFC export (RE-537, RE-600).

Pairs the IfcElementAssembly entities of the two files by GlobalId: assemblies, structural beam
systems and trusses. Counts how many have the same name, ObjectType, PredefinedType, type (by its
name and Tag), storey (by name) and parts (by Tag), by PredefinedType. A part that only one of the
files holds can't be in the other's assembly, so those are counted apart. Prints counts alone, so
the same lines are kept of a held-out model.

Needs IfcOpenShell.

Usage:

    python3 tools/re/assemblies_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import sys
from collections import Counter

import ifcopenshell
import ifcopenshell.util.element as element_util

FIELDS = ["name", "ObjectType", "PredefinedType", "type", "storey", "parts"]


def storey(element):
    """The name of the storey `element` is in, or that a whole it's part of is in."""
    while element is not None:
        container = element_util.get_container(element)
        while container is not None and not container.is_a("IfcBuildingStorey"):
            container = element_util.get_aggregate(container)
        if container is not None:
            return container.Name
        element = element_util.get_aggregate(element)
    return None


def assemblies(path):
    model = ifcopenshell.open(path)
    out = {}
    for assembly in model.by_type("IfcElementAssembly"):
        of_type = element_util.get_type(assembly)
        out[assembly.GlobalId] = {
            "name": assembly.Name,
            "ObjectType": assembly.ObjectType,
            "PredefinedType": assembly.PredefinedType,
            "type": of_type and (of_type.Name, of_type.Tag),
            "storey": storey(assembly),
            "parts": {part.Tag for rel in assembly.IsDecomposedBy for part in rel.RelatedObjects},
        }
    return out, {element.Tag for element in model.by_type("IfcElement")}


def main(ours_path, revit_path):
    (ours, our_tags), (revit, revit_tags) = assemblies(ours_path), assemblies(revit_path)
    both = ours.keys() & revit.keys()
    print(f"assemblies: Revit {len(revit)}, rvt-rs {len(ours)}; same GlobalId {len(both)}")
    for kind, count in sorted(Counter(revit[g]["PredefinedType"] or "none" for g in both).items()):
        of_kind = [g for g in both if (revit[g]["PredefinedType"] or "none") == kind]
        same = {f: sum(ours[g][f] == revit[g][f] for g in of_kind) for f in FIELDS}
        print(f"assemblies {kind} {count}, the same by: " + ", ".join(f"{f} {n}" for f, n in same.items()))
    if not both:
        return
    missing = [t for g in both for t in revit[g]["parts"] - ours[g]["parts"]]
    extra = [t for g in both for t in ours[g]["parts"] - revit[g]["parts"]]
    print(
        f"assembly parts: Revit {sum(len(revit[g]['parts']) for g in both)}, "
        f"only Revit's {len(missing)}, of these in rvt-rs's file {sum(t in our_tags for t in missing)}; "
        f"only rvt-rs's {len(extra)}, of these in Revit's file {sum(t in revit_tags for t in extra)}"
    )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
