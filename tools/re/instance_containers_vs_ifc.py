#!/usr/bin/env python3
"""Whether Revit's export has the family instances that draw nothing (RE-557).

Its input is the JSON-lines output of `probes/examples/probe_re557_instance_containers.rs`:
the elements rvt-rs leaves out for drawing nothing, and those of its export that hold nested
instances, are nested themselves, or whose saved graphics hold no surface. Each is looked up
by its Tag in Revit's own IFC export of the same file: absent, there without a body, or there
with one.

Prints counts by what rvt-rs does with the instance and what it holds and, with `--list`, up
to 40 of those left out that Revit writes and of those written with no surface that it doesn't.

Usage:
    python3 tools/re/instance_containers_vs_ifc.py containers.jsonl revit.ifc [--list]
"""

import collections
import json
import sys

import ifcopenshell

LISTED = 40


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if len(args) != 2:
        raise SystemExit(__doc__)
    rows = [json.loads(line) for line in open(args[0]) if line.startswith("{")]
    revit = {}
    for element in ifcopenshell.open(args[1]).by_type("IfcElement"):
        if element.Tag and not element.is_a("IfcOpeningElement"):
            revit[element.Tag] = "with a body" if element.Representation else "without a body"
    table, against = collections.defaultdict(collections.Counter), []
    for row in rows:
        found = revit.get(str(row["id"]), "absent")
        holds = "holds others" if row["subs"] else "nested" if row["super"] else "neither"
        if row.get("left_out"):
            does = "left out, draws nothing"
            wrong = found != "absent"
        elif row["refusal"] == "no_saved_mesh":
            does = "written, no surface"
            wrong = found == "absent"
        else:
            does = "written, with a surface"
            wrong = False
        table[(does, holds)][found] += 1
        if wrong:
            against.append((does, row["id"], row.get("name"), found))
    print("family instances, by what rvt-rs does and what they hold, in Revit's export:")
    for (does, holds), counts in sorted(table.items()):
        said = ", ".join(f"{found} {count}" for found, count in counts.most_common())
        print(f"  {sum(counts.values()):>6}  {does}; {holds}: {said}")
    print(f"against Revit's export: {len(against)}")
    if "--list" in sys.argv[1:]:
        for does, tag, name, found in against[:LISTED]:
            print(f"    {tag} {name}: {does}; {found}")


if __name__ == "__main__":
    main()
