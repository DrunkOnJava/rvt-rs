#!/usr/bin/env python3
"""Per beam, Revit's Length, Span, Slope and Roll against the location line rvt-rs reads from its element data (#1697).

Reads the output of `probes/examples/probe_1697_beam_lines.rs`, one `beam <ElementId> ...` line per
structural-framing element, and Revit's IFC export of the same model. Pairs each `IfcBeam` by `Tag` with the
probe's beam of that ElementId. For each beam with a line it takes

    Length, Span  the line's length (the probe's feet, in the export's length unit);
    Slope         the line's angle to the horizontal, atan2(|dz|, horizontal run);
    Roll          the Cross-Section Rotation the probe read, in the export's angle unit,

and says whether `Qto_BeamBaseQuantities.Length`, `Pset_BeamCommon.Span`, `Slope` and `Roll` of Revit's beam
equal them (a relative 1e-6 or 1e-6 ft for lengths, 1e-6 of a turn for angles). The beams are counted by the
group the exporter puts them in: a line attached (its body is a box along the line, and the properties of
`add_beam_length` apply), a line read but not attached, a column-cut beam, and no line in the data; and by whether
Revit's export holds each of the four values. `--list` names the beams where a value differs, or where Revit holds
a value the line does not give.

A probe may also print `beam <ElementId> cut run <feet>` for a beam a column cuts (RE-122,
`probes/examples/probe_2044_cut_beam_lines.rs`): the cut box's extent along the line. For such a beam the scorer
also says whether Revit's `Length` and `Span` equal that run instead of the line's length (#2044).

Every summary line starts `beam lines:` and holds counts beside fixed words, which the held-out scrub keeps; the
lines `--list` adds name an ElementId and are dropped there. Revit's export in IFC2X3, which has no `Qto_` sets,
is not scored.

Usage:

    python3 tools/re/beam_lines_vs_ifc.py <probe output> <revit-export.ifc> [--list]

Needs IfcOpenShell.
"""

import collections
import math
import re
import sys

import ifcopenshell
import ifcopenshell.util.element
import ifcopenshell.util.unit

FEET_METRES = 0.3048
LINE = re.compile(
    r"^beam (\d+) line 1 attached (\d) cut (\d) rotation (\S+) inside (\S+) closes (\S+) "
    r"start (\S+) (\S+) (\S+) end (\S+) (\S+) (\S+) length (\S+)$"
)
NO_LINE = re.compile(r"^beam (\d+) line 0 attached (\d) cut (\d)$")
CUT_RUN = re.compile(r"^beam (\d+) cut run (\S+)$")


def read_probe(path):
    beams = {}
    for line in open(path):
        line = line.strip()
        m = LINE.match(line)
        if m:
            tag, attached, cut, rotation, inside, closes, *rest = m.groups()
            values = [float(v) for v in rest]
            start, end, length = values[0:3], values[3:6], values[6]
            beams[tag] = {
                "line": True,
                "attached": attached == "1",
                "cut": cut == "1",
                "rotation": None if rotation == "none" else float(rotation),
                "inside": inside,
                "closes": closes,
                "start": start,
                "end": end,
                "length": length,
            }
            continue
        m = NO_LINE.match(line)
        if m:
            tag, attached, cut = m.groups()
            beams[tag] = {"line": False, "attached": attached == "1", "cut": cut == "1"}
            continue
        m = CUT_RUN.match(line)
        if m and m.group(1) in beams:
            beams[m.group(1)]["cut_run"] = float(m.group(2))
    return beams


def angle_unit(model):
    """Radians per unit of the export's plane angle unit."""
    try:
        return ifcopenshell.util.unit.calculate_unit_scale(model, "PLANEANGLEUNIT")
    except Exception:  # noqa: BLE001
        return math.pi / 180.0


def length_unit(model):
    """Metres per unit of the export's length unit."""
    return ifcopenshell.util.unit.calculate_unit_scale(model)


def equal_length(a, b, unit_feet):
    return abs(a - b) <= max(1e-6 * max(abs(a), abs(b)), 1e-6 * unit_feet)


def axis_length(beam):
    """The length, in the export's length unit, of the curve of the beam's Axis representation (a mapped item's
    too), read as straight segments through its points; None where it has none."""
    for representation in beam.Representation.Representations if beam.Representation else ():
        if representation.RepresentationIdentifier != "Axis":
            continue
        items = list(representation.Items)
        while items:
            item = items.pop(0)
            if item.is_a("IfcMappedItem"):
                items += list(item.MappingSource.MappedRepresentation.Items)
                continue
            if item.is_a("IfcPolyline"):
                points = [point.Coordinates for point in item.Points]
            elif item.is_a("IfcIndexedPolyCurve"):
                points = item.Points.CoordList
            elif item.is_a("IfcTrimmedCurve") and item.BasisCurve.is_a("IfcLine"):
                return trimmed_line_length(item)
            else:
                continue
            return sum(math.dist(p, q) for p, q in zip(points, points[1:]))
    return None


def trimmed_line_length(curve):
    """The length of an `IfcTrimmedCurve` on an `IfcLine` (Revit 26.2 writes a beam's Axis so on `modelo_bim`), from
    its two trims: both points, or both parameters times the line's vector magnitude; None for a mixed pair."""
    line = curve.BasisCurve

    def trim(select):
        for value in select:
            if value.is_a("IfcCartesianPoint"):
                return "point", value.Coordinates
            if value.is_a("IfcParameterValue"):
                return "parameter", value.wrappedValue
        return None, None

    (kind1, value1), (kind2, value2) = trim(curve.Trim1), trim(curve.Trim2)
    if kind1 == kind2 == "point":
        return math.dist(value1, value2)
    if kind1 == kind2 == "parameter":
        return abs(value2 - value1) * line.Dir.Magnitude
    return None


def axis_items(beam):
    """The IFC classes of the items in the beam's Axis representations, a mapped item's own items in its place."""
    classes = []
    for representation in beam.Representation.Representations if beam.Representation else ():
        if representation.RepresentationIdentifier != "Axis":
            continue
        items = list(representation.Items)
        while items:
            item = items.pop(0)
            if item.is_a("IfcMappedItem"):
                items += list(item.MappingSource.MappedRepresentation.Items)
                continue
            if item.is_a("IfcTrimmedCurve"):
                kinds = "/".join(
                    next((value.is_a() for value in select), "none") for select in (item.Trim1, item.Trim2)
                )
                classes.append(f"IfcTrimmedCurve on {item.BasisCurve.is_a()} trims {kinds}")
            else:
                classes.append(item.is_a())
    return classes


def decade(feet):
    """The power of ten a distance in feet is at most, as `<=1e-3`; `0` for none."""
    if feet <= 0:
        return "0"
    return f"<=1e{max(-12, min(6, math.ceil(math.log10(feet))))}"


def group_of(beam):
    if not beam["line"]:
        return "cut by a column, no line" if beam["cut"] else "no line in its data"
    if beam["cut"]:
        return "cut by a column"
    if beam["attached"]:
        return "line attached"
    return "line read, not attached"


def main():
    probe = read_probe(sys.argv[1])
    listing = "--list" in sys.argv
    model = ifcopenshell.open(sys.argv[2])
    if model.schema == "IFC2X3":
        print("Revit's export is IFC2X3, which has no Qto_ sets: not scored")
        return
    metre = length_unit(model)
    radian = angle_unit(model)
    revit = {}
    for beam in model.by_type("IfcBeam"):
        if beam.is_a() != "IfcBeam" or not beam.Tag:
            continue
        psets = ifcopenshell.util.element.get_psets(beam)
        common = psets.get("Pset_BeamCommon", {})
        qto = psets.get("Qto_BeamBaseQuantities", {})
        revit[str(beam.Tag)] = {
            "Length": qto.get("Length"),
            "Span": common.get("Span"),
            "Slope": common.get("Slope"),
            "Roll": common.get("Roll"),
            "Axis": axis_length(beam),
            "AxisItems": axis_items(beam),
        }
    paired = [t for t in revit if t in probe]
    print(
        f"beam lines: beams in Revit's export {len(revit)}, in the probe {len(probe)}, paired by ElementId {len(paired)}; "
        f"length unit {metre:g} m, angle unit {radian:g} rad"
    )
    unit_feet = FEET_METRES / metre
    table = collections.defaultdict(collections.Counter)
    rows = []
    for tag in paired:
        beam, theirs = probe[tag], revit[tag]
        group = group_of(beam)
        t = table[group]
        t["beams"] += 1
        for name in ("Length", "Span", "Slope", "Roll"):
            t[f"Revit holds {name}"] += theirs[name] is not None
        if not beam["line"]:
            continue
        line_length = beam["length"] * unit_feet
        dx = [beam["end"][k] - beam["start"][k] for k in range(3)]
        run = math.hypot(dx[0], dx[1])
        slope = math.atan2(abs(dx[2]), run) / radian
        roll = None if beam["rotation"] is None else beam["rotation"] / radian
        verdict = {}
        for name, mine in (("Length", line_length), ("Span", line_length), ("Slope", slope), ("Roll", roll)):
            theirs_value = theirs[name]
            if theirs_value is None:
                verdict[name] = "Revit holds none"
            elif mine is None:
                verdict[name] = "not read"
            elif name in ("Length", "Span"):
                verdict[name] = "equal" if equal_length(mine, theirs_value, unit_feet) else "different"
            else:
                verdict[name] = "equal" if abs(mine - theirs_value) <= 1e-6 * (2 * math.pi / radian) else "different"
            t[f"{name} {verdict[name]}"] += 1
        if beam["cut"]:
            # #2044: on a beam a column cuts, Revit's Length and Span need not agree, so which one its Axis curve
            # gives is counted, and how many lines are not level (a Slope of 0 on a level line proves little).
            t["lines not level"] += abs(dx[2]) > 1e-9
            for item in theirs["AxisItems"] or ["none"]:
                t[f"Axis items {item}"] += 1
            if theirs["Axis"] is not None:
                t["Revit holds an Axis curve"] += 1
                t[f"Axis curve {'equal' if equal_length(line_length, theirs['Axis'], unit_feet) else 'different'} to the line"] += 1
                for name in ("Length", "Span"):
                    if theirs[name] is not None:
                        same = "equal" if equal_length(theirs["Axis"], theirs[name], unit_feet) else "different"
                        t[f"Axis curve {same} to Revit's {name}"] += 1
        if beam.get("cut_run") is not None:
            run = beam["cut_run"] * unit_feet
            for name in ("Length", "Span"):
                if theirs[name] is not None:
                    same = "equal" if equal_length(run, theirs[name], unit_feet) else "different"
                    t[f"{name} against the cut run {same}"] += 1
                    # RE-122 held the cut box to Revit's within 1e-3 m, looser than `equal_length`, so how far each
                    # candidate is from Revit's value is counted by decade, in feet.
                    for candidate, mine in (("the line", line_length), ("the cut run", run)):
                        off = abs(mine - theirs[name]) / unit_feet
                        t[f"{name} off {candidate} by {decade(off)} ft"] += 1
        if listing and ("different" in verdict.values() or "not read" in verdict.values()):
            rows.append((group, tag, theirs, line_length, slope, roll, verdict))
    for group in sorted(table):
        t = table[group]
        print(f"beam lines: {group}: {t['beams']} beams")
        for name in ("Length", "Span", "Slope", "Roll"):
            parts = ", ".join(
                f"{label} {t[f'{name} {label}']}"
                for label in ("equal", "different", "not read", "Revit holds none")
                if t[f"{name} {label}"]
            )
            print(f"beam lines: {group} {name}: Revit holds {t[f'Revit holds {name}']}; {parts or 'no beam with a line'}")
        axis = ", ".join(
            f"{key} {t[key]}"
            for key in sorted(t)
            if key.startswith(("Axis curve", "Axis items")) or key in ("Revit holds an Axis curve", "lines not level")
        )
        if axis:
            print(f"beam lines: {group}: {axis}")
        for name in ("Length", "Span"):
            run = ", ".join(
                f"{label} {t[f'{name} against the cut run {label}']}"
                for label in ("equal", "different")
                if t[f"{name} against the cut run {label}"]
            )
            if run:
                print(f"beam lines: {group} {name} against the cut box's run: {run}")
            for candidate in ("the line", "the cut run"):
                prefix = f"{name} off {candidate} by "
                offs = sorted((key[len(prefix):], n) for key, n in t.items() if key.startswith(prefix))
                if offs:
                    print(f"beam lines: {group} {name} off {candidate}: " + ", ".join(f"{k} {n}" for k, n in offs))
    for group, tag, theirs, line_length, slope, roll, verdict in rows[:40]:
        print(
            f"  {group} {tag}: Revit Length {theirs['Length']} Span {theirs['Span']} Slope {theirs['Slope']} "
            f"Roll {theirs['Roll']}; line Length {line_length:.6f} Slope {slope:.6f} Roll {roll}; {verdict}"
        )


if __name__ == "__main__":
    main()
