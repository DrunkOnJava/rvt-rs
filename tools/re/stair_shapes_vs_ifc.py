#!/usr/bin/env python3
"""Each stair's runs and landings against the PredefinedType Revit's export
gives the stair, and the one rvt-rs writes (#2110).

Takes the output of `probes/examples/probe_2110_run_types.rs`, whose `run`
lines give each run's ElementId and the classes of the run cells its graph
holds, and Revit's IFC export. For every `IfcStair` in Revit's export it reads
the flights and slabs Revit aggregates under it, the cell class of each flight
whose Tag is a run the probe printed, and the stair's PredefinedType (the
occurrence's, or its type's where the occurrence gives NOTDEFINED or none). Where
rvt-rs's export of the same model sits beside the probe output (`model.ifc`, as
in a Measure model folder), it adds the PredefinedType rvt-rs writes on the
`IfcStair` with the same Tag. It counts each (Revit's type, rvt-rs's type, the
runs' cells, the number of slabs) and, with `--list`, prints each stair.

A stair with no flight whose run the probe read (a floor or ladder Revit writes
as `IfcStair`, say) is counted apart: its shape is not read here.

Needs IfcOpenShell.

Usage:

    python3 tools/re/stair_shapes_vs_ifc.py <probe.txt> <revit.ifc> [--list]
"""

import collections
import os
import re
import sys

import ifcopenshell

SHORT = {
    "StairsStraightRunCell": "straight",
    "StairsSpiralRunCell": "spiral",
    "StairsSketchedRunCell": "sketched",
    "StairsWinderRunCell": "winder",
}


def stair_type(stair):
    occurrence = getattr(stair, "PredefinedType", None)
    if occurrence and occurrence != "NOTDEFINED":
        return occurrence
    for rel in getattr(stair, "IsTypedBy", None) or []:
        value = getattr(rel.RelatingType, "PredefinedType", None)
        if value:
            return value
    return occurrence or "-"


def parts(stair):
    out = []
    for rel in stair.IsDecomposedBy or []:
        out.extend(rel.RelatedObjects)
    return out


def main():
    # Measure passes a probe scorer `--list` after its two paths.
    paths = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    if len(paths) != 2:
        sys.exit(__doc__)
    cells = {}
    for line in open(paths[0], encoding="utf-8"):
        match = re.match(r"run (\d+) .* cells (\S+)", line)
        if match:
            cells[match.group(1)] = SHORT.get(match.group(2), match.group(2))
    revit = ifcopenshell.open(paths[1])
    ours_path = os.path.join(os.path.dirname(os.path.abspath(paths[0])), "model.ifc")
    ours = {}
    if os.path.exists(ours_path):
        # Held for the loop: an instance whose file is collected loses its
        # inverse attributes ("Instance #N not found").
        ours_file = ifcopenshell.open(ours_path)
        for stair in ours_file.by_type("IfcStair"):
            if stair.Tag:
                ours[stair.Tag] = stair_type(stair)
    else:
        print("rvt-rs's export not found beside the probe output; its column reads '?'")
    table = collections.Counter()
    unread = collections.Counter()
    rows = []
    for stair in revit.by_type("IfcStair"):
        flights = [p for p in parts(stair) if p.is_a("IfcStairFlight")]
        slabs = [p for p in parts(stair) if p.is_a("IfcSlab")]
        read = [cells[f.Tag] for f in flights if f.Tag in cells]
        theirs = stair_type(stair)
        mine = ours.get(stair.Tag, "none") if ours or os.path.exists(ours_path) else "?"
        if not read:
            unread[(theirs, mine)] += 1
            continue
        shape = "+".join(sorted(read)) + ("" if len(read) == len(flights) else f"+{len(flights) - len(read)} unread")
        key = (theirs, mine, shape, len(slabs))
        table[key] += 1
        rows.append((stair.Tag, *key))
    print("stairs with a run read, by Revit's type, rvt-rs's, the runs' cells and the slabs Revit aggregates:")
    for (theirs, mine, shape, n), count in sorted(table.items()):
        print(f"  {count:4d}  Revit {theirs:<24} rvt-rs {mine:<24} runs {shape:<28} slabs {n}")
    print("stairs with no run read here, by Revit's type and rvt-rs's:")
    for (theirs, mine), count in sorted(unread.items()):
        print(f"  {count:4d}  Revit {theirs:<24} rvt-rs {mine}")
    if "--list" in sys.argv[1:]:
        for tag, theirs, mine, shape, n in sorted(rows):
            print(f"stair {tag} Revit {theirs} rvt-rs {mine} runs {shape} slabs {n}")


if __name__ == "__main__":
    main()
