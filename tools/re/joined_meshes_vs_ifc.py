#!/usr/bin/env python3
"""Where Revit's own export ends each wall and beam, against the mesh Revit saved for it and the
body rvt-rs draws (#1839).

Reads the output of `probes/examples/probe_joined_meshes.rs` for a model and Revit's IFC export of
the same save. Each element is paired by ElementId with Revit's `Tag`, and three bodies are measured
along and across the long side of the smallest rectangle round Revit's own body in plan: Revit's,
the saved mesh's and rvt-rs's. A body's ends are Revit's where both lie within 0.001 ft of them, and
`near` where the worse one lies within 5 cm.

It prints, for each class and for each way the saved mesh closes, how many of the elements have
their ends, faces and heights where Revit has them, from the mesh and from the body; then how far
apart in plan the mesh and the body are (within 0.001 ft, within 5 cm, over 5 cm) and, in each band,
which of the two is Revit's; and how many of the closed meshes hold Revit's volume (1 in 10,000).
For each way a body is drawn it says how its volume compares with Revit's, which is how a hollow
section drawn solid shows: its ends, faces and heights are all right.
For a beam drawn along its line it says what its mesh lacks to be the whole beam (RE-581), which
decides where the mesh isn't closed fine, and the least share of its section or a side that a mesh
closed fine covers: that one is whole, so it says how the measure does on whole beams.
"Revit's is the body" over 5 cm counts the elements a rule that takes the mesh would make worse
against Revit's export. Counts only, unless `--list` names the elements, which then needs a model
whose ElementIds may be shown.

Usage:

    python3 tools/re/joined_meshes_vs_ifc.py <probe.txt> <revit-export.ifc> [--list [N]]
"""

import collections
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mesh_bodies_vs_ifc import meshes, volume  # noqa: E402

EXACT = 0.001
NEAR = 0.05 / 0.3048
SAME_VOLUME = 1e-4
SAME_BODY = 0.01
WHOLE = 0.99  # `WHOLE` of src/ifc/mesh_beam_ends.rs


def points(text):
    return None if text == "-" else np.array([[float(v) for v in p.split(",")] for p in text.split(";")])


def span(text):
    return None if text == "-" else tuple(float(v) for v in text.split(","))


def read_probe(path):
    rows = {}
    with open(path, encoding="utf-8", errors="replace") as lines:
        for line in lines:
            if not line.startswith("joined "):
                continue
            _, tag, *fields = line.split()
            row = dict(field.split("=", 1) for field in fields)
            row["hull"], row["body"] = points(row["hull"]), points(row["body"])
            row["z"], row["body_z"] = span(row["z"]), span(row["body_z"])
            rows[tag] = row
    return rows


def hull(xy):
    """The convex hull of plan points, counter-clockwise."""
    ordered = sorted(set(map(tuple, np.round(xy, 9))))
    if len(ordered) < 3:
        return np.array(ordered)

    def side(run):
        chain = []
        for p in run:
            while len(chain) >= 2 and (
                (chain[-1][0] - chain[-2][0]) * (p[1] - chain[-2][1])
                - (chain[-1][1] - chain[-2][1]) * (p[0] - chain[-2][0])
            ) <= 0:
                chain.pop()
            chain.append(p)
        return chain[:-1]

    return np.array(side(ordered) + side(reversed(ordered)))


def long_axis(corners):
    """The direction of the long side of the smallest rectangle round a plan hull."""
    best = None
    for a, b in zip(corners, np.roll(corners, -1, axis=0)):
        length = math.hypot(*(b - a))
        if length < 1e-9:
            continue
        d = (b - a) / length
        along, across = corners @ d, corners @ np.array([-d[1], d[0]])
        width, depth = np.ptp(along), np.ptp(across)
        if best is None or width * depth < best[0]:
            best = (width * depth, d if width >= depth else np.array([-d[1], d[0]]))
    return None if best is None else best[1]


def apart(xy, z, theirs_xy, theirs_z, d):
    """How far a body's ends, faces and heights lie from Revit's, the worse of each pair."""
    n = np.array([-d[1], d[0]])
    out = []
    for axis in (d, n):
        a, b = xy @ axis, theirs_xy @ axis
        out.append(max(abs(a.min() - b.min()), abs(a.max() - b.max())))
    out.append(max(abs(z[0] - theirs_z[0]), abs(z[1] - theirs_z[1])))
    return out


def slope(points):
    """Whether a body's long axis runs level or sloped, by more than a degree."""
    axis = np.linalg.svd(points - points.mean(axis=0), full_matrices=False)[2][0]
    return "sloped" if abs(axis[2]) > math.sin(math.radians(1)) else "level"


def lacks(row):
    """What a mesh lacks to be the whole beam, by the numbers the probe read; None where it read none."""
    if row.get("ends", "-") == "-":
        return None
    least = min(float(v) for v in row["ends"].split(","))
    missing = []
    if row["section"] != "same":
        missing.append("another section than the beam's")
    if least < WHOLE:
        missing.append(f"an end covered {'under half' if least < 0.5 else 'by half or more, not 99%'}")
    if float(row["sides"]) < WHOLE:
        missing.append("a side covered under 99%")
    return ", ".join(missing) or f"nothing, {'cut square' if row['cut'] == 'square' else 'another cut'}"


def held_volume(ours, revits):
    """How a body's volume compares with Revit's."""
    ratio = ours / revits
    if abs(ratio - 1) <= SAME_BODY:
        return "Revit's, within 1%"
    return "over 1.5 times Revit's" if ratio > 1.5 else "under two thirds of Revit's" if ratio < 2 / 3 else "nearer than that"


def word(distance):
    return "Revit's" if distance <= EXACT else "near" if distance <= NEAR else "off"


def main():
    args = sys.argv[1:]
    listing = 0
    if "--list" in args:
        at = args.index("--list")
        listing = int(args[at + 1]) if len(args) > at + 1 and args[at + 1].isdigit() else 40
        args = args[:at]
    if len(args) != 2:
        raise SystemExit(__doc__)
    rows = read_probe(args[0])
    theirs = meshes(args[1], tags=set(rows))
    counts = collections.defaultdict(collections.Counter)
    choice = collections.defaultdict(collections.Counter)
    kinds = collections.defaultdict(collections.Counter)
    volumes = collections.defaultdict(collections.Counter)
    held_back = collections.defaultdict(collections.Counter)
    bodies = collections.defaultdict(collections.Counter)
    whole = collections.Counter()
    covers = collections.defaultdict(list)
    listed = []
    unpaired = collections.Counter()
    for tag, row in rows.items():
        if tag not in theirs:
            unpaired[row["type"]] += 1
            continue
        triangles = theirs[tag][2]
        revit = triangles.reshape(-1, 3)
        corners = hull(revit[:, :2])
        d = long_axis(corners) if len(corners) >= 3 else None
        if d is None:
            unpaired[row["type"] + " whose Revit body has no plan area"] += 1
            continue
        z = (revit[:, 2].min(), revit[:, 2].max())
        head = (row["type"], row["closed"], "faces with no loop" if row["loopless"] != "0" else "every face has a loop")
        counts[head]["elements"] += 1
        far = {}
        for name, xy, own_z in (("mesh", row["hull"], row["z"]), ("body", row["body"], row["body_z"])):
            if xy is None or own_z is None:
                counts[head][f"{name}: none"] += 1
                continue
            far[name] = apart(xy, own_z, corners, z, d)
            for what, distance in zip(("ends", "faces", "heights"), far[name]):
                counts[head][f"{name}: {what} {word(distance)}"] += 1
        revits = volume(triangles)
        if row.get("body_volume", "-") != "-" and revits > 0:
            with_mesh = "no saved mesh" if row["closed"] == "-" else "a saved mesh"
            bodies[(row["type"], with_mesh, row["source"])][held_volume(float(row["body_volume"]), revits)] += 1
        if row["closed"] in ("fine", "coarse"):
            ours = float(row["volume"])
            same = revits > 0 and abs(ours - revits) <= SAME_VOLUME * revits
            volumes[head]["Revit's volume" if same else "another volume"] += 1
        if len(far) < 2:
            continue
        if (lack := lacks(row)) is not None:
            where = " and ".join(f"{name}'s ends {word(far[name][0])}" for name in ("mesh", "body"))
            whole[(row["type"], row["closed"], lack, where)] += 1
            if row["closed"] == "fine" and row["section"] == "same":
                covers[row["type"]].append(min(float(v) for v in [*row["ends"].split(","), row["sides"]]))
        if far["mesh"][0] <= EXACT < far["body"][0]:
            pieces = "one piece" if row.get("pieces") == "1" else "several pieces"
            runs = "" if row["type"].startswith("IFCWALL") else f", {slope(revit)}"
            held_back[(row["type"], row["closed"], row["source"])][
                f"{row['status']}, first diagnostic {row['why']}, {pieces}{runs}"
            ] += 1
        n = np.array([-d[1], d[0]])
        parted = max(
            max(abs((row["hull"] @ axis).min() - (row["body"] @ axis).min()), abs((row["hull"] @ axis).max() - (row["body"] @ axis).max()))
            for axis in (d, n)
        )
        band = "within 0.001 ft" if parted <= EXACT else "within 5 cm" if parted <= NEAR else "over 5 cm"
        mesh, body = max(far["mesh"][:2]), max(far["body"][:2])
        verdict = (
            "both" if mesh <= EXACT and body <= EXACT
            else "the mesh" if mesh <= EXACT
            else "the body" if body <= EXACT
            else "neither, the mesh nearer" if mesh < body
            else "neither, the body nearer"
        )
        choice[head][f"mesh and body {band} of each other in plan, Revit's is {verdict}"] += 1
        if parted <= EXACT:
            continue
        kinds[(row["type"], row["closed"], band, verdict)][row["source"]] += 1
        listed.append((round(parted, 4), tag, row["type"], row["closed"], row["loopless"], verdict, row["source"],
                       [round(v, 4) for v in far["mesh"]], [round(v, 4) for v in far["body"]]))
    print(f"joined meshes: {len(rows)} elements in the probe, {sum(c['elements'] for c in counts.values())} with a body in Revit's export")
    for what, n in sorted(unpaired.items()):
        print(f"joined meshes:   not scored {n} {what}")
    for head in sorted(counts):
        label = f"{head[0]}, saved mesh closed {head[1]}, {head[2]}"
        c = counts[head]
        print(f"joined meshes: {label}: {c['elements']} elements")
        for name in ("mesh", "body"):
            for what in ("ends", "faces", "heights"):
                values = {w: c[f"{name}: {what} {w}"] for w in ("Revit's", "near", "off")}
                if any(values.values()):
                    print(f"joined meshes:   {name} {what}: " + "; ".join(f"{w} {n}" for w, n in values.items()))
            if c[f"{name}: none"]:
                print(f"joined meshes:   {name}: none {c[f'{name}: none']}")
        for what, n in sorted(choice[head].items()):
            print(f"joined meshes:   {what} {n}")
        for what, n in sorted(volumes[head].items()):
            print(f"joined meshes:   closed mesh, {what} {n}")
    for (kind, closed, band, verdict), sources in sorted(kinds.items()):
        print(
            f"joined meshes: {kind}, closed {closed}, mesh and body {band} of each other, Revit's is {verdict}, by body: "
            + "; ".join(f"{s} {n}" for s, n in sources.most_common())
        )
    for (kind, closed, source), reasons in sorted(held_back.items()):
        for reason, n in reasons.most_common():
            print(f"joined meshes: {kind}, closed {closed}, body {source}, mesh ends are Revit's and body ends aren't: {reason}: {n}")
    for (kind, with_mesh, source), held in sorted(bodies.items()):
        print(f"joined meshes: {kind} with {with_mesh}, drawn from {source}, its volume against Revit's: " + "; ".join(f"{w} {n}" for w, n in held.most_common()))
    for (kind, closed, lack, where), n in sorted(whole.items()):
        print(f"joined meshes: {kind}, closed {closed}, to be the whole beam the mesh lacks {lack}; {where}: {n}")
    for kind, shares in sorted(covers.items()):
        under = sum(share < WHOLE for share in shares)
        print(f"joined meshes: {kind}, closed fine, the section the beam's: the least covered is {min(shares):.4f}, under {WHOLE} on {under} of {len(shares)}")
    for row in sorted(listed, reverse=True)[:listing]:
        print("  ", *row)


if __name__ == "__main__":
    main()
