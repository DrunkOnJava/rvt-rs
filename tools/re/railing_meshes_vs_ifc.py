#!/usr/bin/env python3
"""Whether Revit's body of a railing is its own saved mesh, or its own mesh
with the meshes of the rails it names (#1635, RE-509 section 2).

Reads the lines of `probe_1635_railing_meshes` (one per railing and per
continuous rail, each with its triangles in document feet) and Revit's IFC
export, and prints for each railing, by `Tag`: the volume and surface area
of Revit's body, of the railing's own mesh, and of its mesh with its rails'
meshes added, and the second's ratio to Revit's. Volume and area need no
frame: the probe's feet and Revit's metres are compared after conversion.

Usage:

    target/ci/examples/probe_1635_railing_meshes MODEL.rvt > railings.jsonl
    python3 -I tools/re/railing_meshes_vs_ifc.py railings.jsonl REVIT.ifc
"""

import collections
import json
import sys

import ifcopenshell
import ifcopenshell.geom
import numpy as np

FOOT = 0.3048


def measure(vertices, triangles):
    """Volume (closed-mesh signed sum) and area of triangles over vertices."""
    if not len(triangles):
        return 0.0, 0.0
    a, b, c = (vertices[triangles[:, i]] for i in range(3))
    volume = abs(np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6)
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
    return volume, area


def revit_bodies(path):
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    out = {}
    model = ifcopenshell.open(path)  # held: its entities do not keep it alive
    for railing in model.by_type("IfcRailing"):
        try:
            shape = ifcopenshell.geom.create_shape(settings, railing)
        except RuntimeError:
            continue
        vertices = np.array(shape.geometry.verts).reshape(-1, 3) / FOOT
        triangles = np.array(shape.geometry.faces).reshape(-1, 3)
        out[railing.Tag] = (railing.Name, *measure(vertices, triangles))
    return out


def probe_bodies(path):
    own = {}
    rails = collections.defaultdict(list)
    for line in open(path):
        row = json.loads(line)
        triangles = row["triangles"]
        if row["role"] == "railing":
            own[str(row["railing"])] = triangles
        else:
            rails[str(row["railing"])].extend(triangles)
    out = {}
    for tag, triangles in own.items():
        with_rails = triangles + rails[tag]
        out[tag] = tuple(
            measure(np.array(t, dtype=float).reshape(-1, 3), np.arange(3 * len(t)).reshape(-1, 3))
            for t in (triangles, with_rails)
        ) + (bool(rails[tag]),)
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    ours = probe_bodies(sys.argv[1])
    revit = revit_bodies(sys.argv[2])
    print("tag\tname\trevit_ft3\town_ft3\twith_rails_ft3\town/revit\twith_rails/revit\thas_rails")
    for tag in sorted(ours, key=int):
        if tag not in revit:
            print(f"{tag}\t-\tnot in Revit's export")
            continue
        name, volume, _ = revit[tag]
        (own, _), (with_rails, _), has_rails = ours[tag]
        print(
            f"{tag}\t{name}\t{volume:.3f}\t{own:.3f}\t{with_rails:.3f}"
            f"\t{own / volume:.3f}\t{with_rails / volume:.3f}\t{has_rails}"
        )


if __name__ == "__main__":
    main()
