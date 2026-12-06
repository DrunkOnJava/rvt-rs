#!/usr/bin/env python3
"""Each stair run's cell class against the PredefinedType Revit's export gives
its flight's type (#2110).

Takes the output of `probes/examples/probe_2110_run_types.rs`, whose `run`
lines give each run's ElementId and the classes of the run cells its graph
holds, and Revit's IFC export. For every `IfcStairFlight` whose Tag is a run
the probe printed, it counts each (cell class, PredefinedType of the
`IfcStairFlightType` Revit relates the flight to) and lists every flight that
breaks the reading: a sketched cell under a named shape, or a straight,
spiral or winder cell under any value but STRAIGHT, SPIRAL or WINDER.

Needs IfcOpenShell.

Usage:

    python3 tools/re/run_cells_vs_ifc.py <probe.txt> <revit.ifc> [--list]
"""

import collections
import re
import sys

import ifcopenshell

EXPECTED = {
    "StairsStraightRunCell": {"STRAIGHT"},
    "StairsSpiralRunCell": {"SPIRAL"},
    "StairsWinderRunCell": {"WINDER"},
    "StairsSketchedRunCell": {"NOTDEFINED", "USERDEFINED"},
}


def main():
    # Measure passes a probe scorer `--list` after its two paths.
    paths = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    if len(paths) != 2:
        sys.exit(__doc__)
    cells = {}
    for line in open(paths[0], encoding="utf-8"):
        match = re.match(r"run (\d+) .* cells (\S+)$", line.strip())
        if match:
            cells[match[1]] = match[2]
    model = ifcopenshell.open(paths[1])
    tally = collections.Counter()
    breaks = []
    unpaired = 0
    for flight in model.by_type("IfcStairFlight"):
        cell = cells.get(str(flight.Tag))
        if cell is None:
            unpaired += 1
            continue
        relating = None
        for rel in getattr(flight, "IsTypedBy", None) or ():
            relating = rel.RelatingType
        predefined = relating.PredefinedType if relating is not None else "untyped"
        tally[(cell, predefined)] += 1
        if predefined not in EXPECTED.get(cell, set()):
            breaks.append((flight.Tag, cell, predefined))
    print(f"runs printed by the probe: {len(cells)}; Revit flights paired by Tag: {sum(tally.values())}, not paired: {unpaired}")
    for (cell, predefined), n in sorted(tally.items()):
        print(f"  {cell} -> {predefined}: {n}")
    print(f"flights that break the reading: {len(breaks)}")
    for tag, cell, predefined in breaks:
        print(f"  Tag {tag}: {cell} -> {predefined}")


if __name__ == "__main__":
    main()
