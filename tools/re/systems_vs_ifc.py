#!/usr/bin/env python3
"""Score the MEP systems rvt-rs writes against Revit's own IFC export (RE-538).

Pairs the systems of the two files (IfcSystem, IfcDistributionSystem and IfcDistributionCircuit; an
IfcZone is one in IFC4 and is not read) by GlobalId, and counts how many hold the same name,
ObjectType, class, PredefinedType, Pset_DistributionSystemCommon.Reference, elements (by Tag) and
ports (by the ElementId and connector index their names end in). A Revit export in IFC2X3 has no
IfcDistributionSystem: only what it can hold is compared. Prints counts alone, so the same lines are
kept of a held-out model.

Needs IfcOpenShell.

Usage:

    python3 tools/re/systems_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import re
import sys

import ifcopenshell

CLASSES = {"IfcSystem", "IfcDistributionSystem", "IfcDistributionCircuit"}
PORT = re.compile(r"(\d+_\d+)$")


def reference(system):
    for rel in getattr(system, "IsDefinedBy", ()) or ():
        definition = getattr(rel, "RelatingPropertyDefinition", None)
        if definition is not None and definition.is_a("IfcPropertySet"):
            for prop in definition.HasProperties:
                if prop.Name == "Reference" and prop.is_a("IfcPropertySingleValue"):
                    return prop.NominalValue and prop.NominalValue.wrappedValue
    return None


def systems(path):
    model = ifcopenshell.open(path)
    out = {}
    for system in model.by_type("IfcSystem"):
        if system.is_a() not in CLASSES:
            continue
        groups = system.IsGroupedBy
        members = [o for rel in (groups if isinstance(groups, tuple) else (groups,)) for o in rel.RelatedObjects]
        ports = [o for o in members if o.is_a("IfcPort")]
        out[system.GlobalId] = {
            "name": system.Name,
            "ObjectType": system.ObjectType or None,
            "class": system.is_a(),
            "PredefinedType": getattr(system, "PredefinedType", None),
            "Reference": reference(system),
            "elements": {o.Tag for o in members if o.is_a("IfcElement")},
            "ports": {(m := PORT.search(o.Name or "")) and m[1] or o.GlobalId for o in ports},
        }
    return out, model.schema


def main(ours_path, revit_path):
    (ours, _), (revit, schema) = systems(ours_path), systems(revit_path)
    both = ours.keys() & revit.keys()
    print(f"systems: Revit {len(revit)}, rvt-rs {len(ours)}; same GlobalId {len(both)}")
    if not both:
        return
    fields = ["name", "ObjectType", "class", "PredefinedType", "Reference", "elements", "ports"]
    if schema.startswith("IFC2X3"):
        fields = ["name", "ObjectType", "elements", "ports"]
    same = {f: sum(ours[g][f] == revit[g][f] for g in both) for f in fields}
    print("systems the same by: " + ", ".join(f"{f} {n}" for f, n in same.items()))
    for field in ("elements", "ports"):
        only_revit = sum(len(revit[g][field] - ours[g][field]) for g in both)
        only_ours = sum(len(ours[g][field] - revit[g][field]) for g in both)
        total = sum(len(revit[g][field]) for g in both)
        print(f"system {field}: Revit {total}, only Revit's {only_revit}, only rvt-rs's {only_ours}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
