#!/usr/bin/env python3
"""Score the model groups rvt-rs writes against Revit's own IFC export (RE-599).

Pairs the model groups of the two files by GlobalId: each IfcGroup whose ObjectType is
`<family>:<type>` with the family `Model Group`. Revit writes that in its own language. So its family
is the one that the groups of rvt-rs have there, and it's left out of the names compared. Rebar
groups are of another family. Counts how many have the same name and ObjectType, and hold the same
elements (by Tag), the same number of openings and the same other groups (by GlobalId). An element
that only one of the files holds can't be in the other's group, so those are counted apart. Prints
counts alone, so the same lines are kept of a held-out model.

Needs IfcOpenShell.

Usage:

    python3 tools/re/groups_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import sys

import ifcopenshell

FAMILY = "Model Group"


def without_family(name):
    return (name or "").partition(":")[2]


def groups_with_a_type(path):
    model = ifcopenshell.open(path)
    out = {}
    for group in model.by_type("IfcGroup", include_subtypes=False):
        # Revit also groups the Areas of an area scheme, with no ObjectType.
        family, colon, _ = (group.ObjectType or "").partition(":")
        if not colon:
            continue
        by = group.IsGroupedBy
        members = [o for rel in (by if isinstance(by, tuple) else (by,)) for o in rel.RelatedObjects]
        openings = [o for o in members if o.is_a("IfcOpeningElement")]
        out[group.GlobalId] = {
            "family": family,
            "name": without_family(group.Name),
            "ObjectType": without_family(group.ObjectType),
            "elements": {o.Tag for o in members if o.is_a("IfcElement") and o not in openings},
            "openings": len(openings),
            "groups": {o.GlobalId for o in members if o.is_a("IfcGroup")},
        }
    return out, {element.Tag for element in model.by_type("IfcElement")}


def main(ours_path, revit_path):
    (ours, our_tags), (revit, revit_tags) = groups_with_a_type(ours_path), groups_with_a_type(revit_path)
    ours = {guid: group for guid, group in ours.items() if group["family"] == FAMILY}
    families = {revit[guid]["family"] for guid in ours.keys() & revit.keys()} or {FAMILY}
    revit = {guid: group for guid, group in revit.items() if group["family"] in families}
    both = ours.keys() & revit.keys()
    print(f"model groups: Revit {len(revit)}, rvt-rs {len(ours)}; same GlobalId {len(both)}")
    if not both:
        return
    fields = ["name", "ObjectType", "elements", "openings", "groups"]
    same = {f: sum(ours[g][f] == revit[g][f] for g in both) for f in fields}
    print("model groups the same by: " + ", ".join(f"{f} {n}" for f, n in same.items()))
    missing = [t for g in both for t in revit[g]["elements"] - ours[g]["elements"]]
    extra = [t for g in both for t in ours[g]["elements"] - revit[g]["elements"]]
    print(
        f"model group elements: Revit {sum(len(revit[g]['elements']) for g in both)}, "
        f"only Revit's {len(missing)}, of these in rvt-rs's file {sum(t in our_tags for t in missing)}; "
        f"only rvt-rs's {len(extra)}, of these in Revit's file {sum(t in revit_tags for t in extra)}"
    )
    print(
        f"model group openings: Revit {sum(revit[g]['openings'] for g in both)}, "
        f"rvt-rs {sum(ours[g]['openings'] for g in both)}"
    )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
