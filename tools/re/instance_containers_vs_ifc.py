#!/usr/bin/env python3
"""Whether Revit's export has the family instances that only hold others (RE-556).

Its input is the JSON-lines output of `probes/examples/probe_re556_instance_containers.rs`:
the elements of rvt-rs's export that hold nested instances, are nested themselves, or whose
saved graphics hold no surface. Each is looked up by its Tag in Revit's own IFC export of
the same file: absent, there without a body, or there with one.

Prints counts by what the instance holds and whether it has a surface of its own, then by
IFC class for those that hold others and have none, and, with `--list`, up to 40 of each
that go against the majority.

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
    table, classes, listed = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter), {}
    for row in rows:
        bare = row["refusal"] == "no_saved_mesh"
        holds = "holds others" if row["subs"] else "nested" if row["super"] else "neither"
        if not row["instance"]:
            holds = "no family instance"
        kind = f"{holds}, {'no surface of its own' if bare else 'with a surface or not read'}"
        where = revit.get(str(row["id"]), "absent")
        table[kind][where] += 1
        listed.setdefault((kind, where), []).append(row)
        if bare and row["subs"]:
            classes[row["class"]][where] += 1
    print(f"elements looked up: {len(rows)}")
    for kind, counts in sorted(table.items()):
        print(f"  {kind}: " + ", ".join(f"{count} {where}" for where, count in counts.most_common()))
    print("those that hold others and have no surface of their own, by class:")
    for name, counts in sorted(classes.items()):
        print(f"  {name}: " + ", ".join(f"{count} {where}" for where, count in counts.most_common()))
    for (kind, where), found in sorted(listed.items()) if "--list" in sys.argv else []:
        most = table[kind].most_common(1)[0][0]
        if where != most:
            print(f"{kind}, {where} ({len(found)}):")
            for row in found[:LISTED]:
                print(f"    {row['id']} {row['class']} {row['name']} body {row['body']} subs {len(row['subs'])} super {row['super']}")


if __name__ == "__main__":
    main()
