#!/usr/bin/env python3
"""Compare the storey each element of an rvt-rs IFC is in with the storey
Revit's own IFC export of the same file puts it in.

Research tool for `reports/element-framing/RE-59-base-constraint-levels.md`.

An element's storey is the `IfcBuildingStorey` an
`IfcRelContainedInSpatialStructure` puts it in. A part aggregated under a
whole (a curtain wall's panels and mullions, a stair's flights) takes its
whole's storey. Elements are matched by `Tag`, the Revit ElementId.
Containment in anything other than a storey (the building, a space) counts
as no storey for rvt-rs and as that container for Revit. Storeys are matched by
name, and one of rvt-rs's whose name Revit's file does not have by `GlobalId`:
an export can name its storeys by another parameter than the Level's name.

With only the rvt-rs file, it counts the elements left off a storey.

Usage:

    python3 tools/re/storeys_vs_ifc.py [-v] [--any-copy] <rvt-rs.ifc> [<revit-export.ifc>]

For the elements in a different storey from Revit's it also counts, by
class, the `LevelBindSource` rvt-rs wrote and how many storeys above (+) or
below (-) Revit's it put them, both storeys ranked in Revit's own list by
`Elevation`; an rvt-rs storey whose name Revit's file does not have counts as
`not in Revit's` (#1842). Counts only: no names or Tags.

`-v` prints the elements whose storeys differ. Revit writes some elements
once per storey under one `Tag`: a multistory stair and its railings, and
every wall and column where the export splits them by level. The default
compares with one of them, and counts apart an element that is on the storey
of another; `--any-copy` counts that as equal. Needs IfcOpenShell (the version
tools/ci/requirements-ifc.txt pins).
"""

import collections
import sys

import ifcopenshell


def tag(entity):
    try:
        return entity.Tag
    except AttributeError:
        return None


def renamed(ours, revit):
    """The storeys of `ours` that `revit` has under another name: name -> its name there."""
    theirs = {storey.GlobalId: storey.Name for storey in revit.by_type("IfcBuildingStorey")}
    names = set(theirs.values())
    return {
        storey.Name: theirs[storey.GlobalId]
        for storey in ours.by_type("IfcBuildingStorey")
        if storey.Name not in names and storey.GlobalId in theirs
    }


def storeys(model, every=False, names=None):
    """Each element's storey name by Tag, or `<type>` for another container.

    With `every`, the set of storeys of all the elements sharing each Tag. `names`
    gives the storeys that go by another name (`renamed`)."""
    names = names or {}
    by_id = {}
    for rel in model.by_type("IfcRelContainedInSpatialStructure"):
        where = rel.RelatingStructure
        name = where.Name if where.is_a("IfcBuildingStorey") else f"<{where.is_a()}>"
        name = names.get(name, name)
        for element in rel.RelatedElements:
            by_id[element.id()] = name
    for _ in range(3):
        for rel in model.by_type("IfcRelAggregates"):
            whole = rel.RelatingObject
            if whole.id() in by_id:
                for part in rel.RelatedObjects:
                    by_id.setdefault(part.id(), by_id[whole.id()])
    out = {}
    for entity_id, name in by_id.items():
        key = tag(model.by_id(entity_id))
        if key:
            if every:
                out.setdefault(key, set()).add(name)
            else:
                out[key] = name
    return out


def storey_ranks(model):
    """Each storey's name -> its rank by `Elevation`, lowest 0."""
    found = sorted(model.by_type("IfcBuildingStorey"), key=lambda s: (s.Elevation or 0.0, s.id()))
    return {storey.Name: rank for rank, storey in enumerate(found)}


def bind_source(element):
    """The `LevelBindSource` rvt-rs wrote on `element`, or `-`."""
    for rel in getattr(element, "IsDefinedBy", None) or ():
        if not rel.is_a("IfcRelDefinesByProperties"):
            continue
        definition = rel.RelatingPropertyDefinition
        for prop in getattr(definition, "HasProperties", None) or ():
            if prop.Name == "LevelBindSource" and getattr(prop, "NominalValue", None) is not None:
                return str(prop.NominalValue.wrappedValue)
    return "-"


def on_storey(name):
    return name is not None and not name.startswith("<")


def main():
    args = [a for a in sys.argv[1:] if a not in ("-v", "--any-copy")]
    verbose = "-v" in sys.argv[1:]
    any_copy = "--any-copy" in sys.argv[1:]
    if not 1 <= len(args) <= 2:
        raise SystemExit(__doc__)
    ours = ifcopenshell.open(args[0])
    our_storeys = storeys(ours)
    elements = [e for e in ours.by_type("IfcElement") if not e.is_a("IfcOpeningElement")]
    missing = collections.Counter(e.is_a() for e in elements if not on_storey(our_storeys.get(tag(e))))
    print(f"{len(elements)} elements, {sum(missing.values())} not on a storey")
    for kind, count in missing.most_common():
        print(f"  {count:>5}  {kind}")
    if len(args) == 1:
        return
    revit_model = ifcopenshell.open(args[1])
    by_guid = renamed(ours, revit_model)
    if by_guid:
        print(f"{len(by_guid)} storeys matched by GlobalId, their names being others in Revit's export")
        our_storeys = storeys(ours, names=by_guid)
    theirs = storeys(revit_model, every=any_copy)
    copies = storeys(revit_model, every=True)
    their_ranks = storey_ranks(revit_model)
    verdicts = collections.Counter()
    differ = collections.Counter()
    by_source = collections.Counter()
    for element in elements:
        key = tag(element)
        if key not in theirs:
            continue
        mine, revit = our_storeys.get(key), theirs[key]
        if any_copy:
            revit = mine if mine in revit else sorted(revit, key=str)[0]
        if mine == revit:
            verdicts["same storey as Revit's"] += 1
        elif on_storey(mine) and mine in copies[key]:
            verdicts["the storey of another of Revit's elements with its Tag"] += 1
        elif not on_storey(mine):
            verdicts["on no storey; Revit's is " + ("a storey" if on_storey(revit) else "another container")] += 1
        elif not on_storey(revit):
            verdicts[f"on a storey; Revit contains it in {revit}"] += 1
        else:
            verdicts["a different storey from Revit's"] += 1
            differ[element.is_a()] += 1
            offset = (
                f"{their_ranks[mine] - their_ranks[revit]:+d}"
                if mine in their_ranks and revit in their_ranks
                else "not in Revit's"
            )
            by_source[(element.is_a(), bind_source(element), offset)] += 1
            if verbose:
                print(f"    {key} {element.is_a()}: {mine} vs Revit's {revit}")
    print("against Revit's export:")
    for what, count in verdicts.most_common():
        print(f"  {count:>5}  {what}")
    if differ:
        print("  different, by type: " + ", ".join(f"{k} {v}" for k, v in differ.most_common()))
        print("  different, by type, LevelBindSource and storeys from Revit's:")
        for (kind, source, offset), count in sorted(by_source.items(), key=lambda x: (-x[1], x[0])):
            print(f"    {count:>5}  {kind} | {source} | {offset}")


if __name__ == "__main__":
    main()
