#!/usr/bin/env python3
"""Compare an rvt-rs IFC's IfcSite latitude and longitude with Revit's export of the same model.

`rvt-ifc --site` writes the project's site as IfcSite RefLatitude and RefLongitude (#2218, RE-505), as
Revit's export does: degrees, minutes, seconds and millionths of a second, each cut toward zero and each
carrying the sign. Without `--site` rvt-rs writes neither. Usage:

    site_vs_ifc.py <rvt-rs.ifc> <revit-export.ifc>

Prints one line per angle, `EQUAL` when both files write the same four integers, `DIFFERENT` with the
difference in millionths of a second when both write it and they differ, `rvt-rs writes none` or `Revit
writes none` when one leaves it out, then a summary line. It never prints the angles themselves: Measure's
output is public, and a held-out model's or a sample's position stays out of it. The STEP text is read
directly (the first IFCSITE of each file), so a large export costs one pass over its text. Exit status 0
unless a file cannot be read.
"""
import re
import sys

SITE = re.compile(r"=\s*IFCSITE\s*\(", re.IGNORECASE)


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


def site_angles(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    match = SITE.search(text)
    if match is None:
        return None
    attrs = arguments(text, match.end() - 1)
    # IfcSite: ... CompositionType (8), RefLatitude (9), RefLongitude (10), counting from 0.
    return tuple(angle(attrs[i]) if len(attrs) > i else None for i in (9, 10))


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
    ours, theirs = site_angles(argv[1]), site_angles(argv[2])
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
    print(f"site: {equal} of 2 EQUAL")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
