#!/usr/bin/env python3
"""RE-495's row 6 measure for #2214 on a file with Revit's export: for every body whose
mesh differs between two rvt-rs exports (base and head), how many of Revit's vertices lie
more than 0.001 ft from rvt-rs's surface, on each side, and the farthest. Uses
tools/re/mesh_bodies_vs_ifc.py's own meshing (site frame undone) and distances.

Usage: snowdon_count.py <repo> <base.ifc> <head.ifc> <revit.ifc>
"""
import os
import sys

repo, base, head, revit = sys.argv[1:5]
sys.path.insert(0, os.path.join(repo, "tools", "re"))
import numpy as np  # noqa: E402
import mesh_bodies_vs_ifc as M  # noqa: E402

BAR = float(os.environ.get("BAR", "0.001"))


def beyond(points, triangles):
    terms = M.triangle_terms(triangles)
    count, worst = 0, 0.0
    step = max(1, M.PAIR_BUDGET // len(triangles))
    for start in range(0, len(points), step):
        nearest = M.distances(points[start:start + step][:, None, :], terms).min(axis=1)
        count += int((nearest > BAR).sum())
        worst = max(worst, float(nearest.max()))
    return count, worst


import ifc_body_diff as D  # noqa: E402

# The bodies that moved, by text (no geometry kernel): a different face-set fingerprint.
old, new = D.read(base), D.read(head)
moved = sorted(
    {old[g][1] for g in old if g in new and old[g][1] and old[g][4] != new[g][4]}
)
print(f"objects moved by their face sets: {len(moved)}", flush=True)
B = M.meshes(base, tags=set(moved))
H = M.meshes(head, tags=set(moved))
R = M.meshes(revit, tags=set(moved))
worse = better = same = 0
for tag in moved:
    if tag not in R or tag not in B or tag not in H:
        print(f"{tag}: meshed on base {tag in B}, head {tag in H}, Revit {tag in R}")
        continue
    points = M.vertices(R[tag][2])
    (nb, wb), (nh, wh) = beyond(points, B[tag][2]), beyond(points, H[tag][2])
    worse += nh > nb
    better += nh < nb
    same += nh == nb
    line = f"{tag} {B[tag][0]} '{B[tag][1]}': Revit vertices {len(points)}, beyond {BAR} ft {nb} -> {nh}, farthest {wb:.6f} -> {wh:.6f}"
    if os.environ.get("REVERSE") == "1":
        # rvt-rs's vertices against Revit's surface, on each side.
        (rb, _), (rh, _) = beyond(M.vertices(B[tag][2]), R[tag][2]), beyond(M.vertices(H[tag][2]), R[tag][2])
        line += f"; rvt-rs vertices beyond {BAR} ft of Revit's surface {rb} -> {rh}"
    print(line)
print(f"moved {len(moved)}; with Revit body {worse + better + same}: worse {worse}, better {better}, same {same}")
