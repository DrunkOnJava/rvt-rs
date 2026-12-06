#!/usr/bin/env python3
"""Stair and flight types in Revit's own IFC export, beside rvt-rs's (#2110).

Usage: stair_types_vs_ifc.py RVT_RS_IFC REVIT_IFC

Prints, for each file, the exporter named in its header and the counts of
(IfcStairType | IfcStairFlightType, PredefinedType, ElementType), then the
occurrences' PredefinedType counts. Then (#2297), for each IfcStair and
IfcStairFlight paired by Tag whose type object differs between the files,
one row: the Tag, each side's occurrence PredefinedType, and the Tag,
PredefinedType, ElementType and GlobalId of the type object typing it (or
"untyped"), and per type Tag how many type objects each side writes, with
each side's type Names where the two differ, and each differing
occurrence's Name and ObjectType (#2297). No places. A research lister: Measure runs it only when
a run names it.
"""
import collections
import sys

import ifcopenshell


def describe(label, path):
    model = ifcopenshell.open(path)
    header = model.header.file_name
    print(f"{label}: {header.originating_system} | {header.preprocessor_version}")
    for entity in ("IfcStairType", "IfcStairFlightType"):
        counts = collections.Counter((t.PredefinedType, t.ElementType) for t in model.by_type(entity))
        for (predefined, element_type), n in sorted(counts.items(), key=lambda x: (-x[1], str(x[0]))):
            print(f"  {entity} PredefinedType={predefined} ElementType={element_type!r}: {n}")
        if not counts:
            print(f"  {entity}: none")
    for entity in ("IfcStair", "IfcStairFlight"):
        counts = collections.Counter(e.PredefinedType for e in model.by_type(entity))
        print(f"  {entity} occurrences by PredefinedType: {dict(sorted(counts.items(), key=lambda x: str(x[0])))}")


def typed_by(model, entity):
    """Tag -> (occurrence PredefinedType, type Tag, type PredefinedType, ElementType, type GlobalId)."""
    rows = {}
    for element in model.by_type(entity):
        relating = None
        for rel in getattr(element, "IsTypedBy", None) or ():
            relating = rel.RelatingType
        typed = ("untyped",) if relating is None else (
            relating.Tag, relating.PredefinedType, relating.ElementType, relating.GlobalId)
        rows.setdefault(element.Tag, []).append((element.PredefinedType, *typed))
    return rows


def by_tag(rvt_rs_path, revit_path):
    rvt_rs, revit = ifcopenshell.open(rvt_rs_path), ifcopenshell.open(revit_path)
    for entity in ("IfcStair", "IfcStairFlight"):
        ours, theirs = typed_by(rvt_rs, entity), typed_by(revit, entity)
        differ = [tag for tag in sorted(set(ours) | set(theirs), key=str)
                  if sorted(map(str, ours.get(tag, []))) != sorted(map(str, theirs.get(tag, [])))]
        print(f"{entity} by Tag: {len(set(ours) & set(theirs))} paired, "
              f"{len(differ)} whose occurrence or type object differs")
        for tag in differ:
            print(f"  Tag {tag}: Revit {theirs.get(tag, 'absent')} | rvt-rs {ours.get(tag, 'absent')}")
            named = lambda model: [(e.Name, e.ObjectType) for e in model.by_type(entity) if e.Tag == tag]
            print(f"    Name, ObjectType: Revit {named(revit)} | rvt-rs {named(rvt_rs)}")
    for entity in ("IfcStairType", "IfcStairFlightType"):
        count = lambda model: collections.Counter(t.Tag for t in model.by_type(entity))
        ours, theirs = count(rvt_rs), count(revit)
        split = {tag: (theirs.get(tag, 0), ours.get(tag, 0)) for tag in set(ours) | set(theirs)
                 if ours.get(tag, 0) != theirs.get(tag, 0)}
        print(f"{entity} objects per type Tag that differ (Revit, rvt-rs): {dict(sorted(split.items(), key=str))}")
        for tag in sorted(split, key=str):
            names = lambda model: sorted(str(t.Name) for t in model.by_type(entity) if t.Tag == tag)
            print(f"  {entity} Tag {tag} Names: Revit {names(revit)} | rvt-rs {names(rvt_rs)}")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    describe("Revit's export", sys.argv[2])
    describe("rvt-rs", sys.argv[1])
    by_tag(sys.argv[1], sys.argv[2])


if __name__ == "__main__":
    main()
