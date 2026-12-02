#!/usr/bin/env python3
"""Compare an rvt-rs IFC's site (IfcSite latitude, longitude and turn, and true north) with Revit's export of it.

`rvt-ifc --site` writes the project's site as IfcSite RefLatitude and RefLongitude (#2218, RE-505), as
Revit's export does: degrees, minutes, seconds and millionths of a second, each cut toward zero and each
carrying the sign. It also turns the IfcSite placement and writes true north as +y, as Revit's export does.
The placement's turn (its x axis's angle in plan) is compared directly, and so is its location in metres (each
file's length unit read from its unit assignment): rvt-rs leaves the site at the internal origin, so a project
whose internal origin sits away from its shared one reads DIFFERENT there (#2218). North is compared too, each file's taken
into its own site's frame (the context's TrueNorth turned back by the placement's turn; an absent TrueNorth
is +y, as IFC4 defines it), within 1e-6 degrees. Without `--site` rvt-rs writes no latitude, longitude or
TrueNorth, and its placement is not turned. Usage:

    site_vs_ifc.py <rvt-rs.ifc> <revit-export.ifc>

Prints one line per angle, `EQUAL` when both files write the same four integers, `DIFFERENT` with the
difference in millionths of a second when both write it and they differ, `rvt-rs writes none` or `Revit
writes none` when one leaves it out, then a summary line. It never prints the angles themselves: Measure's
output is public, and a held-out model's or a sample's position stays out of it. The STEP text is read
directly (the first IFCSITE of each file), so a large export costs one pass over its text. Exit status 0
unless a file cannot be read.
"""
import math
import re
import sys

SITE = re.compile(r"=\s*IFCSITE\s*\(", re.IGNORECASE)
ROW = re.compile(r"#(\d+)\s*=\s*([A-Za-z0-9_]+)\s*\(")
KEPT = ("IFCSITE", "IFCLOCALPLACEMENT", "IFCAXIS2PLACEMENT3D", "IFCDIRECTION", "IFCGEOMETRICREPRESENTATIONCONTEXT",
        "IFCUNITASSIGNMENT", "IFCSIUNIT", "IFCCONVERSIONBASEDUNIT")
SI_PREFIX = {"$": 1.0, "MILLI": 1e-3, "CENTI": 1e-2, "DECI": 1e-1, "KILO": 1e3}
FEET = {"FOOT": 0.3048, "INCH": 0.0254}


def arguments(text, start):
    """The top-level attributes of the entity whose `(` is at `start`, as raw strings."""
    parts, depth, quoted, current = [], 0, False, []
    i = start + 1
    while i < len(text):
        c = text[i]
        if quoted:
            current.append(c)
            if c == "'":
                if i + 1 < len(text) and text[i + 1] == "'":
                    current.append("'")
                    i += 1
                else:
                    quoted = False
        elif c == "'":
            quoted = True
            current.append(c)
        elif c == "(":
            depth += 1
            current.append(c)
        elif c == ")":
            if depth == 0:
                parts.append("".join(current).strip())
                return parts
            depth -= 1
            current.append(c)
        elif c == "," and depth == 0:
            parts.append("".join(current).strip())
            current = []
        else:
            current.append(c)
        i += 1
    raise ValueError("unterminated IFCSITE")


def read_rows(path):
    """The rows of the few entity types this reads, by id: (type, attributes). A row may span lines, as some
    exporters wrap long ones, so the DATA section is read as one text."""
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    rows = {"": ("TEXT", [text])}
    data = re.search(r"^\s*DATA\s*;", text, re.IGNORECASE | re.MULTILINE)
    for match in ROW.finditer(text, data.end() if data else 0):
        if match.group(2).upper() in KEPT:
            rows[match.group(1)] = (match.group(2).upper(), arguments(text, match.end() - 1))
    return rows


def direction(rows, ref):
    row = rows.get(ref.lstrip("#")) if ref and ref.startswith("#") else None
    if row is None or row[0] != "IFCDIRECTION":
        return None
    return [float(v) for v in re.findall(r"-?[0-9.]+(?:E[-+]?[0-9]+)?", row[1][0], re.IGNORECASE)]


def metres_per_unit(rows):
    """The file's length unit in metres, from its unit assignment; None when not read."""
    for kind, attrs in rows.values():
        if kind != "IFCUNITASSIGNMENT":
            continue
        for ref in re.findall(r"#(\d+)", attrs[0]):
            unit = rows.get(ref)
            if not unit or ".LENGTHUNIT." not in unit[1]:
                continue
            if unit[0] == "IFCSIUNIT" and len(unit[1]) > 3 and unit[1][3].strip(".") == "METRE":
                return SI_PREFIX.get(unit[1][2].strip("."))
            if unit[0] == "IFCCONVERSIONBASEDUNIT" and len(unit[1]) > 2:
                return FEET.get(unit[1][2].strip("'").upper())
    return None


def point(rows, ref):
    """An IfcCartesianPoint's coordinates, found by its id in the file's text."""
    if not ref or not ref.startswith("#"):
        return None
    match = re.search(rf"^#{ref[1:]}\s*=\s*IFCCARTESIANPOINT\s*\(\s*\(([^)]*)\)", rows[""][1][0], re.IGNORECASE | re.MULTILINE)
    return [float(v) for v in match.group(1).split(",")] if match else None


def site_angles(path):
    """(latitude, longitude, north): the compound angles as written, and north's angle in degrees in the
    site's own frame, counter-clockwise from its x axis; None for what the file does not write."""
    rows = read_rows(path)
    site = next((attrs for kind, attrs in rows.values() if kind == "IFCSITE"), None)
    if site is None:
        return None
    # IfcSite: ... ObjectPlacement (5), CompositionType (8), RefLatitude (9), RefLongitude (10), from 0.
    latitude, longitude = (angle(site[i]) if len(site) > i else None for i in (9, 10))
    context = next((attrs for kind, attrs in rows.values()
                    if kind == "IFCGEOMETRICREPRESENTATIONCONTEXT" and len(attrs) > 5 and attrs[1] == "'Model'"), None)
    north_vector = direction(rows, context[5]) if context and context[5] != "$" else [0.0, 1.0]
    placement_turn = 0.0
    location = None
    placement = rows.get(site[5].lstrip("#")) if site[5].startswith("#") else None
    if placement and placement[0] == "IFCLOCALPLACEMENT" and placement[1][1].startswith("#"):
        axis = rows.get(placement[1][1].lstrip("#"))
        unit = metres_per_unit(rows)
        at = point(rows, axis[1][0]) if axis else None
        if at is not None and unit is not None:
            location = [v * unit for v in (at + [0.0, 0.0, 0.0])[:3]]
        if axis and len(axis[1]) > 2 and axis[1][2] != "$":
            x = direction(rows, axis[1][2])
            if x:
                placement_turn = math.degrees(math.atan2(x[1], x[0]))
    north = None
    if north_vector:
        north = (math.degrees(math.atan2(north_vector[1], north_vector[0])) - placement_turn) % 360.0
    return latitude, longitude, north, context is not None and context[5] != "$", placement_turn, location


def angle(raw):
    if raw in ("$", "*", ""):
        return None
    numbers = re.findall(r"-?\d+", raw)
    return tuple(int(n) for n in numbers) if raw.startswith("(") else None


def micro(parts):
    """A compound angle in millionths of a second; the parts carry the sign."""
    d, m, s, u = (list(parts) + [0, 0, 0, 0])[:4]
    return ((d * 60 + m) * 60 + s) * 1_000_000 + u


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        ours, theirs = site_angles(argv[1]), site_angles(argv[2])
    except (ValueError, IndexError, KeyError) as error:
        # The class only: a held-out model's text must not reach Measure's output.
        print(f"site: NOT MEASURED (a file could not be parsed: {type(error).__name__})")
        return 0
    if ours is None or theirs is None:
        print(f"site: NOT MEASURED (no IFCSITE in {'the rvt-rs file' if ours is None else 'the export'})")
        return 0
    equal = 0
    for name, a, b in (("latitude", ours[0], theirs[0]), ("longitude", ours[1], theirs[1])):
        if a is None and b is None:
            verdict = "neither writes it"
        elif a is None:
            verdict = "rvt-rs writes none"
        elif b is None:
            verdict = "Revit writes none"
        elif a == b:
            verdict = "EQUAL"
            equal += 1
        else:
            verdict = f"DIFFERENT by {abs(micro(a) - micro(b))} millionths of a second"
        print(f"site {name}: {verdict}")
    gap = abs((ours[4] - theirs[4] + 180.0) % 360.0 - 180.0)
    turn = "EQUAL within 1e-6 deg" if gap < 1e-6 else f"DIFFERENT by {gap:.6f} deg"
    equal += gap < 1e-6
    print(f"site turn: {turn}")
    if ours[5] is None or theirs[5] is None:
        position = "NOT MEASURED (a length unit not read)"
    else:
        apart = math.dist(ours[5], theirs[5])
        position = "EQUAL within 1e-6 m" if apart < 1e-6 else f"DIFFERENT by {apart:.3f} m"
        equal += apart < 1e-6
    print(f"site position: {position}")
    if not ours[3]:
        north = "rvt-rs writes none"
    elif ours[2] is None or theirs[2] is None:
        north = "NOT MEASURED (a TrueNorth that is not an IfcDirection)"
    else:
        gap = abs((ours[2] - theirs[2] + 180.0) % 360.0 - 180.0)
        north = "EQUAL within 1e-6 deg" if gap < 1e-6 else f"DIFFERENT by {gap:.6f} deg"
        equal += gap < 1e-6
    print(f"site north: {north}")
    print(f"site: {equal} of 5 EQUAL")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
