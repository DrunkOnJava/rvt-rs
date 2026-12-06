#!/usr/bin/env python3
"""Whether a sketched stair run's stored path is the centre line of the
flight body Revit's export writes for it (#2110).

revit-ifc counts a sketched run as a flight only when its path is one segment
(`StairsExporter.GetValidatedStairType`, CLEANROOM.md source 5), and rvt-rs
reads the path's segments from the run's `StairsSketchedRunCell`
(`m_oPathSegments`). Takes the output of `probes/examples/probe_2110_run_types.rs`,
whose `sketched-path` lines give each segment's end points in Revit's internal
feet, and Revit's IFC export. For each run with such lines it meshes Revit's
`IfcStairFlight` with the same Tag, brings it into the internal frame
(`ifc_common.site_frame`) and prints its box, each axis-aligned segment's inset
from the nearest parallel side of the box, each end's distance from the nearest
side, and how many of the body's triangles cover three points inside the path's
turn (between the two ends, a tenth, a fifth and three tenths of the way to the
middle segment). A centre line of a run that turns at each end sits the same
distance (half the run's width) inside three sides, ends on the fourth, and
leaves the inside of the turn empty.

Needs IfcOpenShell and NumPy.

Usage:

    python3 tools/re/sketched_paths_vs_ifc.py <probe.txt> <revit.ifc> [--list]
"""

import collections
import os
import re
import sys

import ifcopenshell
import ifcopenshell.geom
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ifc_common import report_mesh_error, site_frame  # noqa: E402

FEET = 0.3048


def covered(point, tris):
    def side(p, a, b):
        return (p[0] - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (p[1] - b[1])

    n = 0
    for a, b, c in tris:
        d1, d2, d3 = side(point, a, b), side(point, b, c), side(point, c, a)
        if not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0)):
            n += 1
    return n


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 2:
        sys.exit(__doc__)
    probe, revit = args
    paths = collections.defaultdict(list)
    for line in open(probe, errors="replace"):
        m = re.match(r"sketched-path (\d+) (\d+) GLine from (\S+) to (\S+)", line)
        if m:
            a = [float(x) for x in m.group(3).split(",")]
            b = [float(x) for x in m.group(4).split(",")]
            paths[m.group(1)].append((a, b))
    if not paths:
        print("sketched paths: none in the probe output")
        return
    # Held for the whole read: IfcOpenShell frees entities with their file.
    model = ifcopenshell.open(revit)
    frame = site_frame(model)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    flights = {str(f.Tag): f for f in model.by_type("IfcStairFlight") if getattr(f, "Tag", None)}
    for run, segments in sorted(paths.items()):
        flight = flights.get(run)
        if flight is None:
            print(f"sketched path {run}: no IfcStairFlight with this Tag in Revit's export")
            continue
        try:
            shape = ifcopenshell.geom.create_shape(settings, flight)
        except Exception as error:  # noqa: BLE001 - reported, not hidden
            report_mesh_error(error)
            continue
        verts = frame(np.array(shape.geometry.verts, dtype=float).reshape(-1, 3))
        faces = np.array(shape.geometry.faces, dtype=int).reshape(-1, 3)
        tris = [tuple(verts[i][:2] for i in face) for face in faces]
        x0, y0 = verts[:, 0].min(), verts[:, 1].min()
        x1, y1 = verts[:, 0].max(), verts[:, 1].max()
        insets = []
        for a, b in segments:
            if abs(a[1] - b[1]) < 1e-6:
                insets.append(min(a[1] - y0, y1 - a[1]))
            elif abs(a[0] - b[0]) < 1e-6:
                insets.append(min(a[0] - x0, x1 - a[0]))
            else:
                insets.append(float("nan"))
        ends = []
        for p in (segments[0][0], segments[-1][1]):
            ends.append(min(p[0] - x0, x1 - p[0], p[1] - y0, y1 - p[1]))
        e = [(segments[0][0][k] + segments[-1][1][k]) / 2 for k in range(2)]
        mid = segments[len(segments) // 2]
        mm = [(mid[0][k] + mid[1][k]) / 2 for k in range(2)]
        inside = [covered([e[k] + t * (mm[k] - e[k]) for k in range(2)], tris) for t in (0.1, 0.2, 0.3)]
        shown = " ".join(f"{d:.3f} ft ({d * FEET:.3f} m)" for d in insets)
        print(
            f"sketched path {run}: box x {x0:.3f}..{x1:.3f} y {y0:.3f}..{y1:.3f} ft; "
            f"insets {shown}; ends to nearest side {ends[0]:.3f} {ends[1]:.3f} ft; "
            f"inside the turn covered by {','.join(map(str, inside))} triangles"
        )


if __name__ == "__main__":
    main()
