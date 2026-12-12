#!/usr/bin/env python3
"""Whether the runs whose native records name a stair are the flights Revit's
export aggregates under it (#2110).

revit-ifc types a stair from every run `Stairs.GetStairsRuns` lists
(`StairsExporter.GetValidatedStairType`, CLEANROOM.md source 5), so a rule that
names a stair's type from its runs needs all of them. Takes the output of
`probes/examples/probe_2110_run_types.rs`, whose `run-stair` lines give each
run record's ElementId and the stair its `m_stairsId` names, and Revit's IFC
export. For every `IfcStair` in Revit's export that aggregates an
`IfcStairFlight`, it compares the flights' Tags with the runs naming the stair:
equal, or different (Revit's flights not named, runs naming it that Revit does
not write as its flights). Runs naming a stair Revit does not export are
counted apart. With `--list`, each stair that differs is printed.

Needs IfcOpenShell.

Usage:

    python3 tools/re/stair_runs_vs_ifc.py <probe.txt> <revit.ifc> [--list]
"""

import collections
import re
import sys

import ifcopenshell


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    listing = "--list" in sys.argv[1:]
    if len(args) != 2:
        sys.exit(__doc__)
    probe, revit = args
    named = collections.defaultdict(set)
    for line in open(probe, errors="replace"):
        m = re.match(r"run-stair (\d+) stair (-?\d+) ", line)
        if m:
            named[m.group(2)].add(m.group(1))
    # Held for the whole read: IfcOpenShell frees entities with their file.
    model = ifcopenshell.open(revit)
    flights = {}
    for stair in model.by_type("IfcStair"):
        tag = getattr(stair, "Tag", None)
        if not tag:
            continue
        parts = set()
        for rel in getattr(stair, "IsDecomposedBy", None) or []:
            for part in rel.RelatedObjects:
                if part.is_a("IfcStairFlight") and getattr(part, "Tag", None):
                    parts.add(str(part.Tag))
        if parts:
            flights[str(tag)] = parts
    equal, differ = 0, []
    for tag, parts in sorted(flights.items()):
        runs = named.get(tag, set())
        if runs == parts:
            equal += 1
        else:
            differ.append((tag, sorted(parts - runs), sorted(runs - parts)))
    apart = sorted(stair for stair in named if stair not in flights)
    print(f"stair runs: {len(flights)} Revit stairs with flights; runs naming the stair equal its flights on {equal}, differ on {len(differ)}")
    print(f"stair runs: {len(apart)} stairs named by runs that have no flights in Revit's export ({sum(len(named[s]) for s in apart)} runs)")
    if listing:
        for tag, missing, extra in differ:
            print(f"differ stair {tag} flights not named {','.join(missing) or '-'} runs not flights {','.join(extra) or '-'}")


if __name__ == "__main__":
    main()
