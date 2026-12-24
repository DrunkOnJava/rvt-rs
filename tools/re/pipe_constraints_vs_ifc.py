#!/usr/bin/env python3
"""Hold a pipe's `Constraints`, as its own record gives them, against Revit's own
IFC export with Revit's property sets, by Tag (RE-606).

Reads the `pipe` and `level` lines `probes/examples/probe_re606_pipe_constraints.rs`
prints and, for every pipe justified at its centre, gives each value of Revit's
`Constraints` set from its line, its outer and inner diameters, its reference level
and the elevations of its two ends above it, as RE-371 gives a duct's:

- Start and End Middle Elevation: the record's two offsets;
- a lower or upper end's Centerline Elevation: that end's offset; its Bottom and Top:
  the centreline less and plus half the outer diameter times the cosine of the slope;
  its Invert and Obvert: the same with the inner diameter;
- Middle Elevation: the offset of the end its `m_iEndReference` names;
- Slope: the rise over the run, 0 where the rise is under 6e-5 ft and none where
  the run is, as Revit's export gives it;
- Reference Level: the level's name; Horizontal and Vertical Justification: Center and
  Middle.

For each value it prints how many pipes have Revit's (lengths to 0.001 ft, the slope to
1e-6 of itself), how many differ and how many Revit writes and the record does not give, then the
first pipes that differ. Counts and parameter names only.

Given rvt-rs's own export with `--revit-property-sets` in place of the probe's
output, it holds the `Constraints` that export writes instead.

Usage:

    python3 tools/re/pipe_constraints_vs_ifc.py <probe-output.txt> <revit-export.ifc>
    python3 tools/re/pipe_constraints_vs_ifc.py <rvt-rs-export.ifc> <revit-export.ifc>
"""

import collections
import math
import re
import sys

import ifcopenshell
import ifcopenshell.util.element
import ifcopenshell.util.unit

FEET = 0.3048
LENGTH_TOLERANCE = 0.001
RATIO_TOLERANCE = 1e-6
# Revit leaves the slope off a pipe whose run is under this, and writes 0 for one
# whose rise is: measured on Snowdon Plumbing 2025, runs to 3.6e-5 ft unsloped and
# from 1.0e-4 ft sloped, rises to 3.3e-6 ft flat and from 7.1e-4 ft not (RE-606).
SLOPE_TOLERANCE_FEET = 6e-5
PIPE = re.compile(
    r"pipe (\d+) start (\S+) end (\S+) outer (\S+) inner (\S+) level (-?\d+) offsets (\S+),(\S+) reference (\S+) justify (\S+),(\S+)$"
)
LEVEL = re.compile(r"level (\d+) (.+)$")


def number(text):
    return None if text == "-" else float(text)


def point(text):
    return None if text == "-" else [float(v) for v in text.split(",")]


def read_probe(path):
    pipes, levels = {}, {}
    with open(path) as lines:
        for line in lines:
            line = line.rstrip("\n")
            match = PIPE.match(line)
            if match:
                tag, start, end, outer, inner, level, first, second, reference, across, up = match.groups()
                pipes[tag] = {
                    "start": point(start),
                    "end": point(end),
                    "outer": number(outer),
                    "inner": number(inner),
                    "level": level,
                    "offsets": (number(first), number(second)),
                    "reference": reference,
                    "justify": (across, up),
                }
                continue
            match = LEVEL.match(line)
            if match:
                levels[match.group(1)] = match.group(2)
    return pipes, levels


def given(pipe, levels):
    """Revit's Constraints for a pipe, as its record gives them, or {} where its
    justification is not centred or a value it needs is missing."""
    start, end, outer, inner = pipe["start"], pipe["end"], pipe["outer"], pipe["inner"]
    first, second = pipe["offsets"]
    if pipe["justify"] != ("0", "0") or None in (start, end, outer, inner, first, second):
        return {}
    length = math.dist(start, end)
    run = math.hypot(end[0] - start[0], end[1] - start[1])
    if not length > 0:
        return {}
    across = run / length
    lower, upper = (first, second) if start[2] <= end[2] else (second, first)
    values = {
        "Start Middle Elevation": first,
        "End Middle Elevation": second,
        "Middle Elevation": second if pipe["reference"] == "1" else first,
        "Horizontal Justification": "Center",
        "Vertical Justification": "Middle",
    }
    for word, centre in (("Lower", lower), ("Upper", upper)):
        values[f"{word} End Centerline Elevation"] = centre
        values[f"{word} End Bottom Elevation"] = centre - outer / 2 * across
        values[f"{word} End Top Elevation"] = centre + outer / 2 * across
        values[f"{word} End Invert Elevation"] = centre - inner / 2 * across
        values[f"{word} End Obvert Elevation"] = centre + inner / 2 * across
    if pipe["level"] in levels:
        values["Reference Level"] = levels[pipe["level"]]
    if run >= SLOPE_TOLERANCE_FEET:
        rise = abs(end[2] - start[2])
        values["Slope"] = rise / run if rise >= SLOPE_TOLERANCE_FEET else 0.0
    return values


def revit_constraints(path):
    model = ifcopenshell.open(path)
    scale = ifcopenshell.util.unit.calculate_unit_scale(model) / FEET
    out = {}
    for element in model.by_type("IfcPipeSegment"):
        constraints = ifcopenshell.util.element.get_psets(element).get("Constraints")
        if constraints is None:
            continue
        values = {}
        for name, value in constraints.items():
            if name == "id":
                continue
            values[name] = value * scale if isinstance(value, float) and "Elevation" in name else value
        out[str(element.Tag)] = values
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    revit = revit_constraints(sys.argv[2])
    if sys.argv[1].lower().endswith(".ifc"):
        exported = revit_constraints(sys.argv[1])
        pipes = {tag: tag for tag in exported}
        given_by = lambda tag: exported[tag]  # noqa: E731
    else:
        pipes, levels = read_probe(sys.argv[1])
        given_by = lambda tag: given(pipes[tag], levels)  # noqa: E731
    tally = collections.defaultdict(collections.Counter)
    first = {}
    paired = 0
    for tag, theirs in revit.items():
        if tag not in pipes:
            tally["(pipe)"]["not given"] += 1
            continue
        paired += 1
        mine = given_by(tag)
        for name, value in theirs.items():
            if name not in mine:
                tally[name]["not given"] += 1
                continue
            ours = mine[name]
            if name == "Slope":
                same = abs(ours - value) <= RATIO_TOLERANCE * max(1.0, abs(value))
            elif isinstance(value, float):
                same = abs(ours - value) <= LENGTH_TOLERANCE
            else:
                same = ours == value
            tally[name]["equal" if same else "differ"] += 1
            if not same:
                first.setdefault(name, f"{tag}: {ours!r} from the record, {value!r} in Revit's export")
        for name in mine:
            if name not in theirs:
                tally[name]["not in Revit's export"] += 1
    print(f"pipes: {len(revit)} with Constraints in Revit's export, {paired} given, {len(pipes)} given in all")
    for name in sorted(tally):
        counts = tally[name]
        print(f"{name}: " + ", ".join(f"{word} {counts[word]}" for word in ("equal", "differ", "not given", "not in Revit's export") if counts[word]))
    for name, text in sorted(first.items()):
        print(f"  first differing {name}: {text}")


if __name__ == "__main__":
    main()
