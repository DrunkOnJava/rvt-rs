#!/usr/bin/env python3
"""How far each element's surface lies from Revit's own at most, class by class: every
element that Revit's IFC export of a model gives a body, against rvt-rs's export of it.

For every element with a body in both exports (`IfcElement`, matched by Tag; a stair, ramp
or curtain wall by its parts) it takes points all over the one body's surface, and finds how
far each is from the nearest point of the other's. The farthest of them all, either way, is
how far the two are apart. It says, class by class, how many are within 1 mm, 5 mm and 5 cm,
how many are further, and to how many rvt-rs gives no body.

Two exports can cut a round pipe into facets of their own, and a wall into layers. The first
sets the surfaces apart by as much as the coarser facets leave out, so by a few millimetres.
The second doesn't count: a face between two pieces of one body isn't part of its surface.

After the table comes every element more than 5 mm apart, the farthest first.

Usage:

    python3 tools/re/surfaces_apart_vs_ifc.py rvt-rs.ifc revit.ifc
"""

import collections
import os
import sys

import ifcopenshell
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bodies_by_class_vs_ifc import outer_area  # noqa: E402
from ifc_common import ITEM_FAILURES, report_lost_items  # noqa: E402
from mesh_bodies_vs_ifc import meshes  # noqa: E402

MM_PER_FT = 304.8
BOUNDS_MM = (1.0, 5.0, 50.0)
# The points lie about this far apart on a face, feet, and a body has no more than this many.
SPACING_FT, MOST_POINTS = 0.4, 1200
# Bodies meshed and held at once, of each export.
BATCH = 256
# How far to either side of a face to look for the inside of the body, feet.
BESIDE_FT = 5e-3


def normals(triangles):
    return np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])


def points_on(triangles):
    """Points on the triangles, with the unit normal of the face each is on: every corner, and
    points all over a face by its area."""
    across = normals(triangles)
    twice = np.linalg.norm(across, axis=1)
    triangles, across, twice = (kept[twice > 1e-9] for kept in (triangles, across, twice))
    if not len(triangles):
        return np.empty((0, 3)), np.empty((0, 3))
    unit = across / twice[:, None]
    count = np.ceil(twice / 2 / SPACING_FT**2).astype(int)
    if count.sum() > MOST_POINTS:
        count = np.maximum(1, count * MOST_POINTS // count.sum())
    face = np.repeat(np.arange(len(triangles)), count)
    # The golden ratio's steps cover a face evenly, and the same way in every run.
    step = np.arange(len(face))
    u, v = (0.5 + step * 0.7548776662466927) % 1, (0.5 + step * 0.5698402909980532) % 1
    over = u + v > 1
    u, v = np.where(over, 1 - u, u), np.where(over, 1 - v, v)
    a, b, c = triangles[face].transpose(1, 0, 2)
    inner = a + u[:, None] * (b - a) + v[:, None] * (c - a)
    corners = triangles.reshape(-1, 3)
    points = np.concatenate([corners, inner])
    of = np.concatenate([np.repeat(np.arange(len(triangles)), 3), face])
    if len(points) > 2 * MOST_POINTS:
        kept = np.linspace(0, len(points) - 1, 2 * MOST_POINTS).astype(int)
        points, of = points[kept], of[kept]
    return points, unit[of]


def distances(points, triangles):
    """How far each point is from the nearest of the triangles."""
    a, b, c = triangles.transpose(1, 0, 2)
    ab, ac = b - a, c - a
    n = np.cross(ab, ac)
    nn = np.einsum("ij,ij->i", n, n)
    flat = nn > 1e-18
    found = np.full(len(points), np.inf)
    size = max(1, 1_000_000 // max(1, len(triangles)))
    for first in range(0, len(points), size):
        p = points[first : first + size, None]
        best = np.full((p.shape[0], len(triangles)), np.inf)
        for start, side in ((a, ab), (a, ac), (b, c - b)):
            length = np.maximum(np.einsum("ij,ij->i", side, side), 1e-30)
            off = p - start
            t = np.clip(np.einsum("ptk,tk->pt", off, side) / length, 0, 1)
            off -= t[..., None] * side
            np.minimum(best, np.einsum("ptk,ptk->pt", off, off), out=best)
        off = p - a
        w = np.einsum("ptk,tk->pt", np.cross(ab, off), n)
        v = np.einsum("ptk,tk->pt", np.cross(off, ac), n)
        inside = flat & (v >= 0) & (w >= 0) & (v + w <= nn)
        height = np.einsum("ptk,tk->pt", off, n) ** 2 / np.maximum(nn, 1e-30)
        best = np.where(inside, np.minimum(best, height), best)
        found[first : first + size] = np.sqrt(best.min(axis=1))
    return found


def within(points, triangles):
    """Whether each point is inside the closed surface, by the angle it's seen under."""
    turns = np.zeros(len(points))
    size = max(1, 1_000_000 // max(1, len(triangles)))
    for first in range(0, len(points), size):
        a, b, c = (triangles[None] - points[first : first + size, None, None]).transpose(2, 0, 1, 3)
        la, lb, lc = (np.linalg.norm(x, axis=2) for x in (a, b, c))
        above = np.einsum("ptk,ptk->pt", a, np.cross(b, c))
        below = (
            la * lb * lc
            + np.einsum("ptk,ptk->pt", a, b) * lc
            + np.einsum("ptk,ptk->pt", b, c) * la
            + np.einsum("ptk,ptk->pt", c, a) * lb
        )
        turns[first : first + size] = np.arctan2(above, below).sum(axis=1) / (2 * np.pi)
    return np.abs(turns) > 0.5


def surface(triangles):
    """Points all over the body's outside. A face that two of its pieces share isn't."""
    points, unit = points_on(triangles)
    area = float(np.linalg.norm(normals(triangles), axis=1).sum()) / 2
    if len(points) and outer_area(triangles - triangles.reshape(-1, 3).mean(axis=0)) < 0.999 * area:
        beside = [within(points + way * BESIDE_FT * unit, triangles) for way in (1, -1)]
        points = points[~(beside[0] & beside[1])]
    return points


def apart(ours, revit):
    """How far apart two bodies' surfaces are at most, millimetres."""
    far = [distances(surface(one), other).max(initial=0.0) for one, other in ((ours, revit), (revit, ours))]
    return max(far) * MM_PER_FT


def compare(our_path, revit_path):
    """The class of each element with a body in Revit's export by Tag, and how far apart the two
    are, or None where rvt-rs gives it no body."""
    ours, revit = ifcopenshell.open(our_path), ifcopenshell.open(revit_path)
    tags = sorted(
        {e.Tag for e in revit.by_type("IfcElement") if e.Tag and not e.is_a("IfcOpeningElement")}
    )
    os.environ.pop("RVT_MESH_CACHE", None)
    parts = {our_path: [], revit_path: []}
    ITEM_FAILURES.clear()
    batches = -(-len(tags) // BATCH)
    for first in range(batches):
        batch = set(tags[first::batches])
        mine, theirs = (
            meshes(path, tags=batch, model=model, parts_read=parts[path])
            for path, model in ((our_path, ours), (revit_path, revit))
        )
        for tag, (kind, _, triangles) in theirs.items():
            yield tag, kind, apart(mine[tag][2], triangles) if tag in mine else None
    for path, read in parts.items():
        report_lost_items(f"meshes {os.path.basename(path)}", read)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    heads = [*(f"{bound:g} mm" for bound in BOUNDS_MM), "further", "none"]
    counts, listed = collections.defaultdict(collections.Counter), []
    for tag, kind, far in compare(*sys.argv[1:3]):
        word = "none" if far is None else next(
            (head for head, bound in zip(heads, BOUNDS_MM) if far <= bound), "further"
        )
        counts[kind][word] += 1
        if far is None or far > BOUNDS_MM[1]:
            listed.append((-1.0 if far is None else far, kind, tag))
    print(f"{'surfaces within':<28}{'Revit':>8}" + "".join(f"{head:>9}" for head in heads))
    total = collections.Counter()
    for kind, count in sorted(counts.items(), key=lambda row: (-sum(row[1].values()), row[0])):
        total.update(count)
        print(f"{kind:<28}{sum(count.values()):>8}" + "".join(f"{count[head]:>9}" for head in heads))
    print(f"{'total':<28}{sum(total.values()):>8}" + "".join(f"{total[head]:>9}" for head in heads))
    for far, kind, tag in sorted(listed, reverse=True):
        print(f"{kind} {tag} " + ("no body" if far < 0 else f"{far:.1f} mm"))


if __name__ == "__main__":
    main()
