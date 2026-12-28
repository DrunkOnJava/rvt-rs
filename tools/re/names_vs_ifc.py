#!/usr/bin/env python3
"""Compare the Name and ObjectType of each element in an rvt-rs IFC with
Revit's own IFC export of the same file.

Research tool for `reports/element-framing/RE-63-system-family-element-names.md`,
`RE-64-panel-walls-slab-edges-ramps.md` and `RE-65-stair-names.md`.

Elements are matched by `Tag`, the Revit ElementId. An `IfcOpeningElement`
carries the Tag of the element that cuts it, so openings are left out. An
element counts as a system-family element when Revit's Name starts with a
system family (Basic Wall, Curtain Wall, Floor, Pad, Slab Edge, Ramp,
Compound Ceiling, Basic Roof, Railing, ...), and as a family instance otherwise.

A storey has no Tag. It's matched by its GlobalId, or else by its Name (RE-622).
The project, its site and its building are one of each in both files, and every
text of theirs is compared (RE-658).

Usage:

    python3 tools/re/names_vs_ifc.py [-v] [--any-copy] <rvt-rs.ifc> <revit-export.ifc>

`-v` prints the system-family elements whose Name differs. Revit writes a
multistory stair once per storey with one `Tag`, naming the later copies
with a `:2` suffix; `--any-copy` counts a name equal when it equals any of
the elements sharing its `Tag`, where the default compares with the last.
Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).
"""

import collections
import pathlib
import re
import sys

import ifcopenshell

SYSTEM_FAMILIES = {
    "Basic Wall",
    "Curtain Wall",
    "Stacked Wall",
    "Floor",
    "Foundation Slab",
    "Pad",
    "Slab Edge",
    "Ramp",
    "Compound Ceiling",
    "Basic Ceiling",
    "Basic Roof",
    "Sloped Glazing",
    "Railing",
    "Assembled Stair",
    "Cast-In-Place Stair",
    "Precast Stair",
    "Model Text",
    "Wall Sweep",
}


def tag(entity):
    try:
        return entity.Tag
    except AttributeError:
        return None


def spacing_free(text):
    return "".join(ch for ch in text.casefold() if ch.isalnum())


BUILT_IN_NAMES = pathlib.Path(__file__).resolve().parents[2] / "src/built_in_names.rs"


def built_in_families(source):
    """What each built-in family is called, from the table in `src/built_in_names.rs`:
    each name with the languages it's a name in, and the English name it stands for there."""
    languages = re.findall(r'"([A-Z]{3})"', source.split("const LANGUAGES", 1)[1].split("];", 1)[0])
    called = collections.defaultdict(set)
    rows = re.findall(r'^    \("([^"]+)", \[(.*)\]\),$', source.split("const NAMES", 1)[1], re.M)
    for english, names in rows:
        called[english].add((english, "ENU"))
        for language, name in zip(languages, re.findall(r'"([^"]*)"', names)):
            called[name].add((english, language))
    changed = source.split("const CHANGED", 1)[1].split("];", 1)[0]
    for english, language, name in re.findall(r'\("([^"]+)", "([A-Z]{3})", [^"]+"([^"]+)"\)', changed):
        called[name].add((english, language))
    return called


def languages_of(ours, theirs, called):
    """The languages in which two exports name one built-in family, or None where the two
    names aren't one family's."""
    pairs = {
        (mine[1], other[1])
        for mine in called.get(ours, ())
        for other in called.get(theirs, ())
        if mine[0] == other[0]
    }
    if not pairs:
        return None
    return tuple("/".join(sorted({pair[k] for pair in pairs})) for k in (0, 1))


def object_type_pattern(ours, theirs, called=None):
    """How two differing ObjectType values relate, in fixed words (#1472).

    The words say nothing of the values, so a held-out model's census can leave the runner.
    Two names of one built-in family say in which languages they are (RE-622).
    """
    if not ours:
        return "rvt-rs writes none"
    if not theirs:
        return "Revit writes none"
    if ours.casefold() == theirs.casefold():
        return "case only"
    if spacing_free(ours) == spacing_free(theirs):
        return "spacing or punctuation only"
    ours_family, _, ours_type = ours.partition(":")
    theirs_family, _, theirs_type = theirs.partition(":")
    if ":" not in theirs and theirs == ours_type:
        return "Revit's is the type part of rvt-rs's"
    if ":" not in ours and ours == theirs_type:
        return "rvt-rs's is the type part of Revit's"
    if theirs.startswith(ours):
        return "Revit's extends rvt-rs's"
    if ours.startswith(theirs):
        return "rvt-rs's extends Revit's"
    if ":" in ours and ":" in theirs:
        if ours_family == theirs_family:
            return "same family, other type"
        if ours_type == theirs_type:
            languages = languages_of(ours_family, theirs_family, called or {})
            if languages:
                return f"same built-in family, in {languages[0]} here and {languages[1]} there"
            return "other family, same type"
    return "other"


def storey_pairs(ours_file, revit_file):
    """Each storey of rvt-rs's file that Revit's has too, with Revit's."""
    revit = revit_file.by_type("IfcBuildingStorey")
    by_id = {storey.GlobalId: storey for storey in revit}
    by_name = {storey.Name: storey for storey in revit}
    for storey in ours_file.by_type("IfcBuildingStorey"):
        theirs = by_id.get(storey.GlobalId) or by_name.get(storey.Name)
        if theirs is not None:
            yield storey, theirs


def tree_tops(model):
    """The project, its site and its building, by class. A site can hold others, such as a
    wind turbine or a parking bay, which are elements in Revit."""
    tops = {}
    for kind in ("IfcProject", "IfcSite", "IfcBuilding"):
        found = [e for e in model.by_type(kind) if kind == "IfcProject" or e.CompositionType == "ELEMENT"]
        if len(found) == 1:
            tops[kind] = found[0]
        else:
            print(f"  {kind}: {len(found)} in the file, so it isn't compared")
    return tops


def main():
    args = [a for a in sys.argv[1:] if a not in ("-v", "--any-copy")]
    verbose = "-v" in sys.argv[1:]
    any_copy = "--any-copy" in sys.argv[1:]
    if len(args) != 2:
        raise SystemExit(__doc__)
    called = built_in_families(BUILT_IN_NAMES.read_text(encoding="utf-8"))
    theirs = {}
    copies = collections.defaultdict(list)
    # Both files stay bound while their instances are in use: IfcOpenShell
    # 0.9 frees a file its instances outlive (#773).
    revit_file, ours_file = ifcopenshell.open(args[1]), ifcopenshell.open(args[0])
    for e in revit_file.by_type("IfcElement"):
        if tag(e) and not e.is_a("IfcOpeningElement"):
            theirs[tag(e)] = e
            copies[tag(e)].append(e)
    counts = collections.Counter()
    patterns = collections.Counter()
    for element in ours_file.by_type("IfcElement"):
        if element.is_a("IfcOpeningElement"):
            continue
        revit = theirs.get(tag(element))
        if revit is None:
            continue
        family = (revit.Name or "").split(":")[0]
        kind = "system family" if family in SYSTEM_FAMILIES else "family instance"
        candidates = copies[tag(element)] if any_copy else [revit]
        name = (
            "Name equal"
            if any(element.Name == c.Name for c in candidates)
            else "Name differs"
        )
        object_type = (
            "ObjectType equal"
            if any(
                getattr(element, "ObjectType", None) == getattr(c, "ObjectType", None)
                for c in candidates
            )
            else "ObjectType differs"
        )
        counts[(kind, element.is_a(), name, object_type)] += 1
        if object_type == "ObjectType differs":
            pattern = object_type_pattern(
                getattr(element, "ObjectType", None),
                getattr(revit, "ObjectType", None),
                called,
            )
            patterns[(kind, element.is_a(), "ObjectType pattern: " + pattern)] += 1
        if verbose and kind == "system family" and name == "Name differs":
            print(f"    {tag(element)} {element.is_a()}: {element.Name} vs Revit's {revit.Name}")
    for storey, revit in storey_pairs(ours_file, revit_file):
        same_type = storey.ObjectType == revit.ObjectType
        key = (
            "storey",
            storey.is_a(),
            "Name equal" if storey.Name == revit.Name else "Name differs",
            "ObjectType equal" if same_type else "ObjectType differs",
        )
        counts[key] += 1
        if not same_type:
            pattern = object_type_pattern(storey.ObjectType, revit.ObjectType, called)
            patterns[("storey", storey.is_a(), "ObjectType pattern: " + pattern)] += 1
    revit_tops = tree_tops(revit_file)
    for kind, top in tree_tops(ours_file).items():
        for text in ("Name", "Description", "ObjectType", "LongName", "Phase"):
            if kind in revit_tops and hasattr(top, text):
                same = getattr(top, text) == getattr(revit_tops[kind], text)
                counts[("top of the tree", kind, f"{text} {'equal' if same else 'differs'}")] += 1
    for key, count in sorted(counts.items(), key=lambda kv: -kv[1]):
        print(f"  {count:>5}  {' | '.join(key)}")
    for key, count in sorted(patterns.items(), key=lambda kv: (-kv[1], kv[0])):
        print(f"  {count:>5}  {' | '.join(key)}")


if __name__ == "__main__":
    main()
