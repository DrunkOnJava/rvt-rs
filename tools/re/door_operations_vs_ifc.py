#!/usr/bin/env python3
"""Score which way rvt-rs says each door opens against Revit's own IFC export (RE-542).

Pairs the doors of the two files by Tag and compares the OperationType of their types (an
IfcDoorStyle in IFC2X3). IFC4X3 writes DOUBLE_PANEL_ where IFC4 writes DOUBLE_DOOR_, so the two
count as one. IFC2X3 has no SWING_FIXED_LEFT and SWING_FIXED_RIGHT, and Revit writes NOTDEFINED for
them there. Prints counts alone, so the same lines are kept of a held-out model.

Needs IfcOpenShell.

Usage:

    python3 tools/re/door_operations_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import sys
from collections import Counter

import ifcopenshell
import ifcopenshell.util.element


def operations(path):
    model = ifcopenshell.open(path)
    out = {}
    for door in model.by_type("IfcDoor"):
        kind = ifcopenshell.util.element.get_type(door)
        operation = getattr(kind, "OperationType", None) or "NOTDEFINED"
        out[door.Tag] = operation.replace("DOUBLE_PANEL_", "DOUBLE_DOOR_")
    return out


def main(ours_path, revit_path):
    ours, revit = operations(ours_path), operations(revit_path)
    both = ours.keys() & revit.keys()
    print(f"doors: Revit {len(revit)}, rvt-rs {len(ours)}; both {len(both)}")
    tally = Counter(
        "neither" if ours[tag] == revit[tag] == "NOTDEFINED"
        else "same" if ours[tag] == revit[tag]
        else "revit" if ours[tag] == "NOTDEFINED"
        else "ours" if revit[tag] == "NOTDEFINED"
        else "another"
        for tag in both
    )
    print(
        f"door operations: the same {tally['same']}, another {tally['another']}, "
        f"only Revit's {tally['revit']}, only rvt-rs's {tally['ours']}, neither {tally['neither']}"
    )
    print(f"door operations, Revit: {dict(sorted(Counter(revit[t] for t in both).items()))}")
    print(f"door operations, rvt-rs: {dict(sorted(Counter(ours[t] for t in both).items()))}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
