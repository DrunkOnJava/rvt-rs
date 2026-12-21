#!/usr/bin/env python3
"""Pair each framing element's stored structural usage with a Revit IFC export's class by Tag (#2283).

Reads the `element tag=<id> usage=<value> rvt-rs=<CLASS>` lines that
`probes/examples/probe_2283_framing_usage_by_tag.rs` prints, and every element of the export
with a numeric `Tag`, openings and other feature elements left out (one opening of
`rst_advanced` carries a beam's Tag). For each stored usage it prints how many elements rvt-rs
writes as each class, with the class and `PredefinedType` the export gives the same Tag; then the
export's beams and members whose Tag the probe did not print, and the Tags two or more of the
export's elements share, by class.

Usage:

    python3 tools/re/framing_usage_vs_ifc.py <probe-output.txt> <revit-export.ifc> [--list]

`--list` is what Measure passes to a probe's scorer and changes nothing here. Every line is
counts and IFC names only.
"""

import collections
import re
import sys

import ifcopenshell
import ifcopenshell.util.element

ELEMENT = re.compile(r"element tag=(\d+) usage=(\S+) rvt-rs=(\S+)$")


def probe_rows(path):
    control, rows = None, {}
    with open(path) as lines:
        for line in lines:
            line = line.rstrip("\n")
            if line.startswith("framing written="):
                control = line
            match = ELEMENT.match(line)
            if match:
                rows[match.group(1)] = (match.group(2), match.group(3))
    return control, rows


def predefined(element):
    value = getattr(element, "PredefinedType", None)
    if value in (None, "NOTDEFINED", "USERDEFINED"):
        kind = ifcopenshell.util.element.get_type(element)
        value = getattr(kind, "PredefinedType", None) if kind else value
    return value or "-"


def main():
    args = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    if len(args) != 2:
        sys.exit(__doc__)
    control, rows = probe_rows(args[0])
    model = ifcopenshell.open(args[1])
    by_tag = collections.defaultdict(list)
    for element in model.by_type("IfcElement"):
        if element.is_a("IfcFeatureElement"):
            continue
        tag = element.Tag
        if tag and str(tag).isdigit():
            by_tag[str(tag)].append(element)

    print(control or "framing written=? (no control line in the probe output)")
    table = collections.Counter()
    for tag, (usage, ours) in rows.items():
        found = by_tag.get(tag, [])
        if len(found) == 1:
            theirs = f"{found[0].is_a()} {predefined(found[0])}"
        elif found:
            theirs = "shared-tag " + "+".join(sorted(e.is_a() for e in found))
        else:
            theirs = "absent"
        table[(usage, ours, theirs)] += 1
    print("framing usage | count | rvt-rs | revit")

    def order(item):
        usage = item[0][0]
        return (not usage.isdigit(), int(usage) if usage.isdigit() else 0, item[0])

    for (usage, ours, theirs), count in sorted(table.items(), key=order):
        print(f"framing usage {usage} | {count} | {ours} | {theirs}")

    unread = collections.Counter()
    for tag, found in by_tag.items():
        if tag in rows:
            continue
        for element in found:
            if element.is_a("IfcBeam") or element.is_a("IfcMember"):
                unread[f"{element.is_a()} {predefined(element)}"] += 1
    total = sum(unread.values())
    print(f"framing usage export beams and members the probe did not print: {total}")
    for kind, count in sorted(unread.items()):
        print(f"framing usage   {kind}: {count}")
    shared = collections.Counter(
        "+".join(sorted({e.is_a() for e in found}))
        for found in by_tag.values()
        if len(found) > 1
    )
    print(
        f"framing usage export Tags shared by two or more elements: {sum(shared.values())}"
    )
    for classes, count in shared.most_common():
        print(f"framing usage   {classes}: {count}")


if __name__ == "__main__":
    main()
