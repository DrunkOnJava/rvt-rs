#!/usr/bin/env python3
"""Compare the room or MEP space each element of an rvt-rs IFC is in with the one
Revit's own IFC export of the same file puts it in.

Research tool for `reports/element-framing/RE-551-rooms-of-elements.md`.

An element is in a space where an `IfcRelContainedInSpatialStructure` puts it in an
`IfcSpace`. Elements are matched by `Tag`, the Revit ElementId, and spaces by GlobalId,
or, where the two files share none for a space, by the `Name` (the room's number) that one
space of each file has.

Usage:

    python3 tools/re/rooms_vs_ifc.py [-v] <rvt-rs.ifc> <revit-export.ifc>

Counts only: no names or Tags. `-v` prints the elements that differ. Needs IfcOpenShell
(the version tools/ci/requirements-ifc.txt pins).
"""

import collections
import sys

import ifcopenshell


def spaces_of(model):
    """Every `IfcSpace` by GlobalId, with its `Name`."""
    return {space.GlobalId: space.Name for space in model.by_type("IfcSpace")}


def contained(model):
    """The classes and spaces of the elements of each Tag: `None` for one in no space."""
    space = {}
    for rel in model.by_type("IfcRelContainedInSpatialStructure"):
        where = rel.RelatingStructure
        if where.is_a("IfcSpace"):
            for element in rel.RelatedElements:
                space[element.id()] = where.GlobalId
    out = collections.defaultdict(list)
    for element in model.by_type("IfcElement"):
        if element.Tag and not element.is_a("IfcOpeningElement"):
            out[element.Tag].append((element.is_a(), space.get(element.id())))
    return out


def same_spaces(ours, theirs):
    """Each rvt-rs space's GlobalId -> Revit's."""
    by_name = collections.defaultdict(list)
    for guid, name in theirs.items():
        if guid not in ours:
            by_name[name].append(guid)
    names = collections.Counter(name for guid, name in ours.items() if guid not in theirs)
    match = {guid: guid for guid in ours if guid in theirs}
    for guid, name in ours.items():
        if guid not in match and names[name] == 1 and len(by_name[name]) == 1:
            match[guid] = by_name[name][0]
    return match


def main():
    args = [a for a in sys.argv[1:] if a != "-v"]
    verbose = "-v" in sys.argv[1:]
    if len(args) != 2:
        raise SystemExit(__doc__)
    ours, theirs = (ifcopenshell.open(path) for path in args)
    match = same_spaces(spaces_of(ours), spaces_of(theirs))
    our_spaces, their_spaces = contained(ours), contained(theirs)
    verdicts = collections.Counter()
    by_class = collections.defaultdict(collections.Counter)
    for tag, elements in our_spaces.items():
        if tag not in their_spaces:
            continue
        revit = {space for _, space in their_spaces[tag] if space}
        for kind, space in elements:
            if space and match.get(space) in revit:
                what = "in Revit's space"
            elif space and revit:
                what = "in another space than Revit's"
            elif space:
                what = "in a space, where Revit has none"
            elif revit:
                what = "in no space, where Revit has one"
            else:
                what = "in none, as in Revit's"
            verdicts[what] += 1
            by_class[what][kind] += 1
            if verbose and what not in ("in Revit's space", "in none, as in Revit's"):
                print(f"    {tag} {kind}: {what}")
    print(f"{sum(verdicts.values())} elements in both files, {len(match)} spaces")
    for what, count in verdicts.most_common():
        kinds = ", ".join(f"{k} {v}" for k, v in by_class[what].most_common(12))
        print(f"  {count:>6}  {what}" + (f": {kinds}" if what != "in none, as in Revit's" else ""))


if __name__ == "__main__":
    main()
