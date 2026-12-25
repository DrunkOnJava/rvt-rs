#!/usr/bin/env python3
"""Score rvt-rs bodies drawn from Revit's saved display mesh against the
body Revit's own IFC export writes for the same element (W6, RE-78).

`saved_meshes_vs_ifc.py` compares only world boxes. This compares shapes:
for every element whose `BodySource` in the rvt-rs export is
`saved_graphics_mesh` and that Revit's export also holds (same `Tag`), it
meshes both in each file's own site frame, in Revit's internal feet, and
measures the volume and how far each body's vertices lie from the other's
surface. Per class, and under it per Revit type: how many have Revit's
volume within 1% and 0.01%, every vertex of each body within 0.01 ft
and 0.001 ft of the other's surface, and "ref on ours": every vertex of
Revit's body within 0.001 ft of rvt-rs's surface, which tells a mesh of
the same surface from a mesh of another one where Revit's export is the
coarser (RE-311). Then the elements furthest off.

A class with more than 300 such bodies is scored on the 300 whose Tag has the
smallest CRC-32 (`class_sample`), so a file with thousands of mullions fits the
time Measure allows. A body added to the class or taken from it moves at most
one other in or out; with the even stride by Tag used before, every chosen body
that sorted after it could move (#2114). Every distinct vertex of a scored body is tested (#2114): a stride of
at most 400 of them passed a body whose untested vertex failed a column, and
moved the columns when a mesh only gained vertices. The bodies are
scored one process each over the CPUs (RVT_MESH_WORKERS sets the count), by
the same arithmetic wherever a body runs, so the output does not depend on
it. Bodies exist in the default export of a Revit 2015 to 2027 file (#1191,
#1158); an export made with `--no-saved-meshes` prints none.

The bar (#1365, RE-331 section 8; Griffin, #1355): a body that both files
write as true curves (true_curves.py: an extrusion of a circle or of an outline
with an arc, and the like, and no mesh) is meshed again in both at one equal,
fine deflection (fine_mesh.py) and its verdict comes from that tessellation,
because IfcOpenShell's default one cuts the forms one circle takes into chords
that need not coincide (RE-327 section 11); every other body keeps the default
tessellation, so a saved mesh, which is triangles on rvt-rs's side, never
changes. When any body is decided by the fine tessellation the class table
gains a last column, how many of its bodies were, a line says how many in all,
and `fine` rows (below) show those bodies in both tessellations; when none is,
the output is what it was before #1365.

With RVT_SCORER_FINE_MESH=1 (#1355, RE-331) every scored body is also meshed a
second time in both files at the fine deflection, scored the same way, and
printed after everything above as `fine` rows: per class the same columns
beside "ref on ours" within 0.0015 and 0.002 ft and both directions within 1e-5
ft (two tessellations of one surface coincide), the median volume ratio and the
largest "ref on ours", then per class how many bodies hold "ref on ours" and
"0.001 ft" in the default tessellation, in the fine one, in both or in neither,
then the bodies that miss in the fine one. The verdicts of the class table are
those of the bar above either way.

A body whose volume is outside 1% of Revit's is also read shell by shell (#1658, volume_readings.py),
because Revit's export draws a round section as a polygon inscribed in the circle a saved mesh draws
with more segments, and writes some bodies with every face twice: a shell is `explained` when Revit's
end faces are such polygons and its volume ratio is their area ratio, `doubled` when its volume is
rvt-rs's once Revit's repeated triangles count once, and every other difference stays `other`. The
`shell readings:` line says how many bodies are read and how they come out, and a `reading` row
follows for each (the first 25 `other`, the first 5 of each other kind); a file with no such body
prints neither.

Needs IfcOpenShell and numpy.

Usage:

    python3 tools/re/mesh_bodies_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import collections
import concurrent.futures
import concurrent.futures.process
import multiprocessing
import os
import statistics
import sys

import ifcopenshell
import ifcopenshell.geom
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fine_mesh  # noqa: E402
import true_curves  # noqa: E402
import volume_readings  # noqa: E402
from ifc_common import mesh_parts, report_lost_items, site_frame, tag_sample  # noqa: E402
from roof_bodies_vs_ifc import shapes_of  # noqa: E402
from saved_meshes_vs_ifc import body_sources  # noqa: E402

SOURCE = "saved_graphics_mesh"
# A wrapper (family_extrusion_bodies_vs_ifc.py) can have each scored body of
# one file described while its model is open: DESCRIBE["ours"] or
# DESCRIBE["ref"] is a function of the element, and what it returns is kept
# for the wrapper in DESCRIBED[role][tag]. RESULT["scored"] is the scored rows.
DESCRIBE = {}
DESCRIBED = {}
RESULT = {}
# role -> Tag -> whether the body is made of true curves (true_curves.py), for the
# bodies `meshes` was asked to test; the fine tessellation decides a body both files
# write so. RESULT["decided_fine"] is the set of Tags it decided.
CURVES = {}
PAIR_BUDGET = 1_000_000
# surface_distance measures every pair up to this many, and beyond it prunes.
EXHAUSTIVE = 200_000
BLOCK = 8
SEEDS = 4
SLIVER = 1e-2
# Most elements scored per class (`class_sample`), so a file with thousands of
# mullions is scored in the time Measure allows.
CLASS_CAP = 300
# Fewer bodies than this are scored in this process: a forked worker has a
# cost of its own that a handful do not repay.
POOL_FROM = 16


def meshes(path, tags=None, source=None, model=None, role=None, settings=None, detect=None, parts_read=None):
    """Tag -> (class, ObjectType, triangles (T, 3, 3) in internal feet). With `detect` (True for
    every body, or the Tags to test) and a `role`, CURVES[role] says which bodies are made of
    true curves. A caller that meshes a file a few bodies at a time passes a list as
    `parts_read`, which takes the ids of the parts, and calls `report_lost_items` itself."""
    if model is None:
        model = ifcopenshell.open(path)
    frame = site_frame(model)
    if settings is None:
        settings = ifcopenshell.geom.settings()
        settings.set("use-world-coords", True)
    chosen = []
    for element in model.by_type("IfcElement"):
        if element.is_a("IfcOpeningElement") or not element.Tag:
            continue
        if tags is not None and element.Tag not in tags:
            continue
        parts = shapes_of(element)
        # A container `IfcRamp` has no body of its own: its `IfcRampFlight` carries it
        # (#2007). It counts as drawn from `source` where one of its parts is, so that
        # both exports read it through its parts alike, as before the flight existed.
        if source is not None and body_sources(element) != source and not (
            element.is_a("IfcRamp")
            and any(part is not element and body_sources(part) == source for part in parts)
        ):
            continue
        chosen.append((element, parts))
    shapes = mesh_parts(model, settings, [part for _, parts in chosen for part in parts], path)
    # A body that lost an item is still scored, as a part that fails is left out and its
    # element scored on the rest; the line says how many (#2133).
    part_ids = [part.id() for _, parts in chosen for part in parts]
    if parts_read is None:
        report_lost_items(f"meshes {os.path.basename(path) if path else '(model)'}", part_ids)
    else:
        parts_read.extend(part_ids)
    out, taken = {}, {}
    for element, parts in chosen:
        drawn = [part.id() for part in parts if part.id() in shapes]
        if not any(len(array) for part in drawn for array in shapes[part][1:]):
            continue
        # Revit writes a roof and the slab it consists of with one Tag, and the slab is the
        # body of both.
        held = taken.setdefault(element.Tag, set())
        triangles = [out[element.Tag][2]] if element.Tag in out else []
        for part in drawn:
            verts, faces = shapes[part]
            if part not in held and len(verts) and len(faces):
                triangles.append(frame(verts)[faces])
            held.add(part)
        triangles = np.concatenate(triangles)
        out[element.Tag] = (element.is_a(), element.ObjectType or "", triangles)
        if role in DESCRIBE:
            DESCRIBED.setdefault(role, {})[element.Tag] = DESCRIBE[role](element)
        if role is not None and detect and (detect is True or element.Tag in detect):
            flags = CURVES.setdefault(role, {})
            flags[element.Tag] = flags.get(element.Tag, True) and true_curves.is_true_curve_body(element)
    return out


def volume(triangles):
    """The enclosed volume, taken about the body's own centre: a mesh with
    cracks between its faces (each curved face is meshed on its own) has a
    signed volume that grows with its distance from the origin, as a closed
    mesh's does not (RE-311). The centre takes away only the origin's part:
    a body missing a face still differs by its open boundary's area vector
    times the centre's distance from it."""
    centre = triangles.reshape(-1, 3).mean(axis=0)
    a, b, c = triangles[:, 0] - centre, triangles[:, 1] - centre, triangles[:, 2] - centre
    return abs(np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6.0)


def shell_volumes(triangles):
    """The signed volume of each set of triangles joined through shared
    vertices (to 1e-6 ft), largest first."""
    keys = [tuple(np.round(v * 1e6).astype(np.int64)) for v in triangles.reshape(-1, 3)]
    parent = {}

    def find(k):
        while parent.setdefault(k, k) != k:
            parent[k] = parent[parent[k]]
            k = parent[k]
        return k

    for i in range(0, len(keys), 3):
        root = find(keys[i])
        for k in keys[i + 1 : i + 3]:
            parent[find(k)] = root
    centre = triangles.reshape(-1, 3).mean(axis=0)
    a, b, c = triangles[:, 0] - centre, triangles[:, 1] - centre, triangles[:, 2] - centre
    signed = np.einsum("ij,ij->i", a, np.cross(b, c)) / 6.0
    shells = collections.defaultdict(float)
    for i, v in enumerate(signed):
        shells[find(keys[3 * i])] += float(v)
    return sorted(shells.values(), key=lambda v: -abs(v))


def dot(x, y):
    return np.einsum("...k,...k->...", x, y)


def segment_distances(p, a, b):
    ab = b - a
    t = dot(p - a, ab) / np.maximum(dot(ab, ab), 1e-24)
    q = a + np.clip(t, 0.0, 1.0)[..., None] * ab
    return np.linalg.norm(p - q, axis=-1)


def triangle_terms(triangles):
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    ab, ac = b - a, c - a
    normal = np.cross(ab, ac)
    length = np.linalg.norm(normal, axis=1)
    unit = normal / np.maximum(length, 1e-24)[:, None]
    d00, d01, d11 = dot(ab, ab), dot(ab, ac), dot(ac, ac)
    denom = np.where(length > 1e-12, d00 * d11 - d01 * d01, 1.0)
    return a, b, c, unit, length, d00, d01, d11, denom


def distances(p, terms):
    """Distance from points `p` (..., 1, 3) to triangles whose terms broadcast with them."""
    a, b, c, unit, length, d00, d01, d11, denom = terms
    ab, ac = b - a, c - a
    ap = p - a
    height = dot(ap, unit)
    q = ap - height[..., None] * unit
    d20 = dot(q, ab)
    d21 = dot(q, ac)
    v = (d11 * d20 - d01 * d21) / denom
    w = (d00 * d21 - d01 * d20) / denom
    inside = (v >= -1e-9) & (w >= -1e-9) & (v + w <= 1 + 1e-9) & (length > 1e-12)
    plane = np.where(inside, np.abs(height), np.inf)
    return np.minimum.reduce([plane, segment_distances(p, a, b), segment_distances(p, b, c), segment_distances(p, c, a)])


def morton(centres):
    """The order of points along a Z-order curve, so triangles near each other are near in the order."""
    lo, hi = centres.min(axis=0), centres.max(axis=0)
    cells = ((centres - lo) / np.maximum(hi - lo, 1e-12) * 1023).astype(np.uint64)
    code = np.zeros(len(centres), dtype=np.uint64)
    for bit in range(10):
        for axis in range(3):
            code |= ((cells[:, axis] >> np.uint64(bit)) & np.uint64(1)) << np.uint64(3 * bit + axis)
    return np.argsort(code, kind="stable")


def surface_distance(points, triangles):
    """The largest distance from any of `points` to the nearest triangle.

    Exact, not approximate: for each point the nearest distance is the minimum of
    `distances` over a set of triangles that holds every one that could be nearest,
    and each of them is measured by the very arithmetic that measures all of them in
    a small job (`EXHAUSTIVE` pairs or fewer, and any input that is not finite), so
    the result is the same float.

    A triangle is left out for a point only when a lower bound on its distance
    exceeds the nearest distance already found for that point plus a slack. The
    slack is 1e-6 ft and 4e-9 of the extent, the largest of any coordinate and any
    triangle edge. It has to cover two things. `inside` takes a point up to 1e-9 of
    two edges outside the triangle in its plane (or 1e-9 past the third) as inside
    and measures it by its plane alone, so the distance computed for it falls short
    of the distance to the triangle, which the bounds are on, by up to 1e-9 times
    the sum of two edges: under 2e-9 of the extent. And the rounding of these
    distances, which is many orders of magnitude smaller.

    The bounds hold for every triangle but the slivers (the sine of the angle between
    two edges under SLIVER, whose computed plane is not reliable) and the zero-area
    ones (which have no plane, so only their box bounds them): the distance to a
    block of eight neighbouring triangles' box, then to a triangle's box, and for a
    triangle with a plane the distance to its plane combined with that to the side
    planes of its edges. A sliver's `inside` cannot be trusted, so a point is measured
    against it unless the point is further than the nearest distance found plus the
    slack from both its box (which bounds the distances to its edges) and its plane
    (`distances` gives the plane's distance only for a point it takes as `inside`,
    and then as exactly this height).
    """
    terms = triangle_terms(triangles)
    n = len(points)
    if n * len(triangles) <= EXHAUSTIVE or not (np.isfinite(points).all() and np.isfinite(triangles).all()):
        worst = 0.0
        step = max(1, PAIR_BUDGET // len(triangles))
        for start in range(0, n, step):
            nearest = distances(points[start : start + step][:, None, :], terms).min(axis=1)
            worst = max(worst, float(nearest.max()))
        return worst
    a, b, c, unit, length, d00, d01, d11, denom = terms
    sliver = (length > 1e-12) & (length < SLIVER * np.sqrt(d00 * d11))
    flat = (length > 1e-12) & ~sliver
    lo = np.minimum(np.minimum(a, b), c)
    hi = np.maximum(np.maximum(a, b), c)
    extent = max(float(np.abs(triangles).max()), float(np.abs(points).max()), float(np.sqrt(max(d00.max(), d11.max()))))
    slack = 1e-6 + 4e-9 * extent
    sides = []
    for start, end in ((a, b), (b, c), (c, a)):
        out = np.cross(end - start, unit)
        sides.append((start, out / np.maximum(np.linalg.norm(out, axis=1), 1e-24)[:, None]))
    order = morton((lo + hi) / 2)
    order = np.concatenate([order, np.full(-len(order) % BLOCK, order[-1])])
    blocks = order.reshape(-1, BLOCK)
    block_lo, block_hi = lo[blocks].min(axis=1), hi[blocks].max(axis=1)
    seeds = min(SEEDS, len(blocks))
    nearest = np.empty(n)
    step = max(1, PAIR_BUDGET // len(blocks))
    for start in range(0, n, step):
        p = points[start : start + step]
        gap = np.maximum(np.maximum(block_lo[None] - p[:, None], p[:, None] - block_hi[None]), 0.0)
        bound = np.sqrt(dot(gap, gap))
        rows = np.arange(len(p))
        seed = np.argpartition(bound, seeds - 1, axis=1)[:, :seeds] if seeds < len(blocks) else np.tile(np.arange(seeds), (len(p), 1))
        best = np.full(len(p), np.inf)
        for column in range(seeds):
            best = np.minimum(best, distances(p[:, None, :], tuple(x[blocks[seed[:, column]]] for x in terms)).min(axis=1))
            bound[rows, seed[:, column]] = np.inf
        pair_rows, pair_blocks = np.nonzero(bound <= (best + slack)[:, None])
        done = 0
        while done < len(pair_rows):
            stop = int(np.searchsorted(pair_rows, pair_rows[min(len(pair_rows) - 1, done + PAIR_BUDGET // BLOCK)], side="right"))
            row = np.repeat(pair_rows[done:stop], BLOCK)
            tri = blocks[pair_blocks[done:stop]].reshape(-1)
            done = stop
            q = p[row]
            gap = np.maximum(np.maximum(lo[tri] - q, q - hi[tri]), 0.0)
            floor = np.sqrt(dot(gap, gap))
            height = dot(q - a[tri], unit[tri])
            outside = np.zeros(len(tri))
            for corner, side in sides:
                outside = np.maximum(outside, dot(q - corner[tri], side[tri]))
            floor = np.where(flat[tri], np.maximum(floor, np.sqrt(height * height + outside * outside)), floor)
            first = np.flatnonzero(np.r_[True, row[1:] != row[:-1]])
            lowest = np.minimum.reduceat(floor, first)
            group = np.repeat(np.arange(len(first)), np.diff(np.r_[first, len(row)]))
            pick = np.flatnonzero(floor == lowest[group])
            pick = pick[np.unique(group[pick], return_index=True)[1]]
            best[row[pick]] = np.minimum(best[row[pick]], distances(q[pick][:, None, :], tuple(x[tri[pick]][:, None] for x in terms))[:, 0])
            keep = floor <= best[row] + slack
            row, tri = row[keep], tri[keep]
            np.minimum.at(best, row, distances(p[row][:, None, :], tuple(x[tri][:, None] for x in terms))[:, 0])
        nearest[start : start + step] = best
    slivers = np.flatnonzero(sliver)
    if len(slivers):
        near = tuple(x[slivers] for x in terms)
        near_lo, near_hi = lo[slivers], hi[slivers]
        step = max(1, (PAIR_BUDGET // 4) // len(slivers))
        for start in range(0, n, step):
            p = points[start : start + step]
            held = nearest[start : start + step]
            gap = np.maximum(np.maximum(near_lo[None] - p[:, None], p[:, None] - near_hi[None]), 0.0)
            floor = np.minimum(np.sqrt(dot(gap, gap)), np.abs(dot(p[:, None, :] - near[0][None], near[3][None])))
            row, col = np.nonzero(floor <= (held + slack)[:, None])
            for done in range(0, len(row), PAIR_BUDGET):
                r, c = row[done : done + PAIR_BUDGET], col[done : done + PAIR_BUDGET]
                np.minimum.at(held, r, distances(p[r][:, None, :], tuple(x[c][:, None] for x in near))[:, 0])
    return float(nearest.max())


def class_sample(tags, cap=CLASS_CAP):
    """The Tags of one class's bodies that are scored (`ifc_common.tag_sample`)."""
    return tag_sample(tags, cap)


def vertices(triangles):
    """The body's distinct vertices in lexicographic order: the rows of `np.unique(axis=0)`,
    found by a sort that does not compare structured values. Vertices equal but for the
    sign of a zero are one vertex here as there; the one kept may differ from
    `np.unique`'s, and a zero's sign changes no distance."""
    points = triangles.reshape(-1, 3)
    points = points[np.lexsort((points[:, 2], points[:, 1], points[:, 0]))]
    return points[np.r_[True, (points[1:] != points[:-1]).any(axis=1)]]


SCORING = {}
WORKER = {}


def in_worker():
    WORKER["parent"] = os.getppid()


def score_pair(tag):
    """(volume ratio, Revit's vertices to rvt-rs's surface, rvt-rs's to Revit's) for one body."""
    # An OOM-killed parent leaves its workers with the queued bodies: stop at the next one.
    if "parent" in WORKER and os.getppid() != WORKER["parent"]:
        os._exit(1)
    our_triangles, ref_triangles = SCORING["ours"][tag][2], SCORING["ref"][tag][2]
    ref_volume, our_volume = volume(ref_triangles), volume(our_triangles)
    ratio = our_volume / ref_volume if ref_volume > 0 else float("inf")
    to_ours = surface_distance(vertices(ref_triangles), our_triangles)
    to_ref = surface_distance(vertices(our_triangles), ref_triangles)
    return ratio, to_ours, to_ref


def score_all(ours, ref, tags):
    """`score_pair` of each of `tags`, in their order, spread over the CPUs:
    each body is scored alone, by the same arithmetic wherever it runs, so
    what is printed does not depend on the number of workers."""
    SCORING.update(ours=ours, ref=ref)
    cpus = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count() or 1
    try:
        workers = int(os.environ.get("RVT_MESH_WORKERS") or cpus)
    except ValueError:
        workers = cpus
    workers = min(workers, len(tags))
    results = None
    if workers > 1 and len(tags) >= POOL_FROM:
        # The heaviest first, so the last body does not run alone. A forked
        # worker flushes the buffered output it inherits when it ends.
        order = sorted(range(len(tags)), key=lambda i: -(len(ours[tags[i]][2]) + len(ref[tags[i]][2])))
        sys.stdout.flush()
        sys.stderr.flush()
        try:
            with concurrent.futures.ProcessPoolExecutor(
                workers, mp_context=multiprocessing.get_context("fork"), initializer=in_worker
            ) as pool:
                done = list(pool.map(score_pair, [tags[i] for i in order], chunksize=1))
            results = [None] * len(tags)
            for i, result in zip(order, done):
                results[i] = result
        except concurrent.futures.process.BrokenProcessPool:
            print("mesh_bodies_vs_ifc: a worker died, so the bodies are scored one after another", file=sys.stderr)
            results = None
    if results is None:
        results = [score_pair(tag) for tag in tags]
    SCORING.clear()
    return results


def held(default, fine):
    """Which of the two tessellations a body holds a bar in."""
    return "both" if default and fine else "default only" if default else "fine only" if fine else "neither"


def score_fine(pool, ours_fine, ref_fine, ours, ref, default_scores):
    """(Tag -> scores in the fine tessellation, the Tags whose meshes differ from the default
    ones) for the bodies of `pool` meshed finely in both files. A body whose two meshes are
    the triangles of the default ones (a faceted body, which the deflection does not touch)
    keeps its default scores: the same triangles give the same scores."""
    tags = sorted(set(pool) & set(ours_fine) & set(ref_fine) & set(default_scores), key=lambda t: (len(t), t))
    moved = [
        t
        for t in tags
        if not (np.array_equal(ours_fine[t][2], ours[t][2]) and np.array_equal(ref_fine[t][2], ref[t][2]))
    ]
    fine_scores = {t: default_scores[t] for t in tags}
    fine_scores.update(zip(moved, score_all(ours_fine, ref_fine, moved)))
    return fine_scores, set(moved)


def fine_block(fine_scores, moved, ref, default_scores):
    """Print the `fine` rows of the bodies scored in the fine tessellation beside the default
    ones (#1355, #1365). Returns the fine scores like `scored`."""
    tags = sorted(fine_scores, key=lambda t: (len(t), t))
    print()
    print(
        f"fine tessellation: {fine_mesh.LABEL}, both files; {len(tags)} of {len(default_scores)} bodies meshed in both,"
        f" {len(moved)} of them meshed differently"
    )
    if not tags:
        return []
    rows = collections.defaultdict(collections.Counter)
    ratios = collections.defaultdict(list)
    largest = collections.defaultdict(float)
    changes = collections.defaultdict(collections.Counter)
    scored = []
    for tag in tags:
        ratio, to_ours, to_ref = fine_scores[tag]
        cls, object_type, _ = ref[tag]
        far = max(to_ours, to_ref)
        d_ratio, d_to_ours, d_to_ref = default_scores[tag]
        d_far = max(d_to_ours, d_to_ref)
        for key in (cls, "total"):
            row = rows[key]
            row["n"] += 1
            row["differ"] += tag in moved
            row["vol 1%"] += abs(ratio - 1) <= 0.01
            row["vol 0.01%"] += abs(ratio - 1) <= 1e-4
            row["0.01 ft"] += far <= 0.01
            row["0.001 ft"] += far <= 0.001
            row["ref on ours"] += to_ours <= 0.001
            row["ref 0.0015"] += to_ours <= 0.0015
            row["ref 0.002"] += to_ours <= 0.002
            row["1e-5 ft"] += far <= 1e-5
            ratios[key].append(ratio)
            largest[key] = max(largest[key], to_ours)
            changes[key]["ref " + held(d_to_ours <= 0.001, to_ours <= 0.001)] += 1
            changes[key]["0.001 ft " + held(d_far <= 0.001, far <= 0.001)] += 1
        scored.append((far, tag, cls, object_type, ratio, to_ours, to_ref))
    order = sorted((k for k in rows if k != "total"), key=lambda c: (-rows[c]["n"], c)) + ["total"]
    print(
        f"fine {'class':<28} {'n':>6} {'vol 1%':>7} {'vol .01%':>8} {'0.01 ft':>8} {'0.001 ft':>8}"
        f" {'ref on ours':>11} {'ref .0015':>9} {'ref .002':>8} {'1e-5 ft':>8}  median volume ratio, largest ref on ours (ft)"
    )
    for cls in order:
        row = rows[cls]
        print(
            f"fine {cls:<28} {row['n']:>6} {row['vol 1%']:>7} {row['vol 0.01%']:>8} {row['0.01 ft']:>8} {row['0.001 ft']:>8}"
            f" {row['ref on ours']:>11} {row['ref 0.0015']:>9} {row['ref 0.002']:>8} {row['1e-5 ft']:>8}"
            f"  {statistics.median(ratios[cls]):.4f} {largest[cls]:.6f}"
        )
    print(
        f"fine change {'class':<28} {'n':>6} {'differ':>6}  bodies meshed differently; then holding 'ref on ours' (0.001 ft):"
        " both, default only, fine only, neither; then the same for both directions within 0.001 ft"
    )
    for cls in order:
        row, change = rows[cls], changes[cls]
        counts = [change[f"{bar} {kind}"] for bar in ("ref", "0.001 ft") for kind in ("both", "default only", "fine only", "neither")]
        print(f"fine change {cls:<28} {row['n']:>6} {row['differ']:>6} " + " ".join(f"{v:>6}" for v in counts))
    misses = sorted((s for s in scored if s[5] > 0.001), key=lambda s: -s[5])
    print(f"fine bodies that miss 'ref on ours': {len(misses)}")
    for far, tag, cls, object_type, ratio, to_ours, to_ref in misses[:15]:
        d_ratio, d_to_ours, d_to_ref = default_scores[tag]
        print(
            f"  fine {tag} {cls} '{object_type}': Revit's vertices to rvt-rs's surface {to_ours:.4g} ft"
            f" (default {d_to_ours:.4g}), rvt-rs's to Revit's {to_ref:.4g} ft (default {d_to_ref:.4g}),"
            f" volume ratio {ratio:.4f} (default {d_ratio:.4f})"
        )
    return scored


def read_shells(scored, decided, ours, ref):
    """The `shell readings` block (#1658, RE-397 section 5.2): each body whose volume is outside 1% of
    Revit's, read shell by shell by volume_readings.py. Revit's export draws a round section as a
    polygon inscribed in the circle a saved mesh draws with more segments, so the two volumes differ
    by the ratio of the two polygons' areas with no body wrong, and the vertices of the two meshes lie
    the polygon's sagitta from each other's surface (0.134 of the radius for a hexagon, 0.29 for a
    quadrilateral: the KAI-3 posts' are 0.06 ft); and it writes some bodies with every face twice, so
    that their volume is twice the body's. A shell is `explained` only where Revit's end faces are such
    polygons (to 0.001 ft) and its volume ratio is their area ratio, and `doubled` only where its
    volume is rvt-rs's once Revit's repeated triangles count once; every other difference stays
    `other`, so no vertex-distance pre-filter is asked. Prints nothing for a file with no such body.
    Returns the counts by verdict."""
    eligible = [s for s in scored if abs(s[4] - 1) > 0.01 and s[1] not in decided]
    if not eligible:
        return {}
    readings = []
    for far, tag, cls, object_type, ratio, to_ours, to_ref in sorted(eligible, key=lambda s: (len(s[1]), s[1])):
        reading = volume_readings.read_body(ours[tag][2], ref[tag][2], far)
        readings.append((volume_readings.verdict(reading), tag, cls, object_type, ratio, reading))
    counts = collections.Counter(kind for kind, *_ in readings)
    print(
        f"shell readings: {len(readings)} volume outliers read shell by shell:"
        f" {counts['explained']} explained by inscribed end faces,"
        f" {counts['doubled']} explained by faces Revit's export holds twice,"
        f" {counts['other']} another reason, {counts['unread']} unread"
    )
    shown = collections.Counter()
    for kind, tag, cls, object_type, ratio, reading in readings:
        if shown[kind] >= (25 if kind == "other" else 5):
            continue
        shown[kind] += 1
        if "unread" in reading:
            print(f"  reading {tag} {cls} '{object_type}': unread ({reading['unread']})")
            continue
        parts = []
        for name in ("equal", "doubled", "explained", "other"):
            members = [r for r in reading["shells"] if r[0] == name]
            if not members:
                continue
            text = f"{name} {len(members)}"
            if name != "equal":
                text += f" (volume ratio {min(r[1] for r in members):.4f}..{max(r[1] for r in members):.4f}"
                areas = [r[2] for r in members if r[2] is not None]
                if areas:
                    text += f", end-face area ratio {min(areas):.4f}..{max(areas):.4f}"
                repeated = sum(r[4] for r in members)
                if repeated:
                    text += f", {repeated} triangles of Revit's repeat another"
                reasons = sorted({r[3] for r in members if r[3]})
                if reasons:
                    text += ": " + "; ".join(reasons)
                text += ")"
            parts.append(text)
        if reading["unpaired_ours"] or reading["unpaired_ref"]:
            parts.append(f"no partner: rvt-rs {reading['unpaired_ours']}, Revit {reading['unpaired_ref']}")
        print(f"  reading {tag} {cls} '{object_type}': volume ratio {ratio:.4f}, {kind}: " + ", ".join(parts))
    return dict(counts)


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    model = ifcopenshell.open(sys.argv[1])
    by_class = collections.defaultdict(list)
    for element in model.by_type("IfcElement"):
        if element.Tag and not element.is_a("IfcOpeningElement") and body_sources(element) == SOURCE:
            by_class[element.is_a()].append(element.Tag)
    chosen = set()
    for cls, tags in by_class.items():
        picked = class_sample(tags)
        chosen.update(picked)
        if len(picked) < len(set(tags)):
            print(f"{cls}: {len(set(tags))} bodies, {len(picked)} scored by the smallest CRC-32 of their Tag")
    study = fine_mesh.enabled()
    CURVES.clear()
    ours = meshes(sys.argv[1], tags=chosen, source=SOURCE, model=model, role="ours", detect=True)
    curve_ours = {t for t, flag in CURVES.get("ours", {}).items() if flag}
    ours_fine = {}
    if study or curve_ours:
        ours_fine = meshes(
            sys.argv[1], tags=set(ours) if study else curve_ours, source=SOURCE, model=model, settings=fine_mesh.settings()
        )
    del model
    ref_model = ifcopenshell.open(sys.argv[2]) if (study or curve_ours) else None
    ref = meshes(sys.argv[2], tags=set(ours), model=ref_model, role="ref", detect=curve_ours)
    curve_set = {t for t in curve_ours if CURVES.get("ref", {}).get(t)}
    ref_fine = {}
    if study or curve_set:
        ref_fine = meshes(sys.argv[2], tags=set(ours) if study else curve_set, model=ref_model, settings=fine_mesh.settings())
    del ref_model
    print(f"{SOURCE} bodies scored: {len(ours)}; in Revit's export {len(ref)}")
    tags = sorted(set(ours) & set(ref), key=lambda t: (len(t), t))
    default_scores = dict(zip(tags, score_all(ours, ref, tags)))
    fine_scores, fine_moved = score_fine(
        set(ours_fine) & set(ref_fine) if study else curve_set, ours_fine, ref_fine, ours, ref, default_scores
    )
    decided = {t for t in curve_set if t in fine_scores}
    scores = {t: fine_scores[t] if t in decided else default_scores[t] for t in tags}
    if decided:
        print(f"decided by the fine tessellation (both files write true curves): {len(decided)} of {len(tags)} bodies")
    rows = collections.defaultdict(lambda: collections.defaultdict(collections.Counter))
    ratios = collections.defaultdict(list)
    scored = []
    for tag in tags:
        ratio, to_ours, to_ref = scores[tag]
        cls, object_type, _ = ref[tag]
        far = max(to_ours, to_ref)
        for key in ("", object_type) if object_type else ("",):
            row = rows[cls][key]
            row["n"] += 1
            row["fine"] += tag in decided
            row["vol 1%"] += abs(ratio - 1) <= 0.01
            row["vol 0.01%"] += abs(ratio - 1) <= 1e-4
            row["0.01 ft"] += far <= 0.01
            row["0.001 ft"] += far <= 0.001
            row["ref on ours"] += to_ours <= 0.001
        ratios[cls].append(ratio)
        scored.append((far, tag, cls, object_type, ratio, to_ours, to_ref))
    RESULT["scored"] = scored
    RESULT["decided_fine"] = decided
    last = f"  {'decided by fine':>15}" if decided else ""
    print(
        f"{'class':<28} {'n':>6} {'vol 1%':>7} {'vol .01%':>8} {'0.01 ft':>8} {'0.001 ft':>8}"
        f" {'ref on ours':>11}  median volume ratio" + last
    )
    for cls in sorted(rows, key=lambda c: -rows[c][""]["n"]):
        row = rows[cls][""]
        print(
            f"{cls:<28} {row['n']:>6} {row['vol 1%']:>7} {row['vol 0.01%']:>8} {row['0.01 ft']:>8} {row['0.001 ft']:>8}"
            f" {row['ref on ours']:>11}  {statistics.median(ratios[cls]):.4f}" + (f"  {row['fine']:>15}" if decided else "")
        )
        types = sorted((k for k in rows[cls] if k), key=lambda k: -rows[cls][k]["n"])
        for key in types[:6]:
            t = rows[cls][key]
            print(
                f"    {t['n']:>5} {t['vol 1%']:>7} {t['vol 0.01%']:>8} {t['0.01 ft']:>8} {t['0.001 ft']:>8}"
                f" {t['ref on ours']:>11}  " + (f"{'':>6}  {t['fine']:>15}  " if decided else "") + key
            )
    scored.sort(reverse=True)
    for far, tag, cls, object_type, ratio, to_ours, to_ref in scored[:15]:
        print(
            f"  {tag} {cls} '{object_type}': volume ratio {ratio:.4f}, Revit's vertices to rvt-rs's surface"
            f" {to_ours:.4g} ft, rvt-rs's to Revit's {to_ref:.4g} ft" + (" (fine tessellation)" if tag in decided else "")
        )
    # Bodies whose surfaces agree but whose enclosed volumes do not, which
    # the distance ranking above does not reach.
    outliers = sorted((abs(s[4] - 1), s) for s in scored if abs(s[4] - 1) > 0.01)
    for _, (far, tag, cls, object_type, ratio, to_ours, to_ref) in outliers[-15:]:
        print(
            f"  volume {tag} {cls} '{object_type}': volume ratio {ratio:.4f},"
            f" farthest vertex {far:.4g} ft" + (" (fine tessellation)" if tag in decided else "")
        )
        for side, triangles in (
            ("rvt-rs", (ours_fine if tag in decided else ours)[tag][2]),
            ("Revit", (ref_fine if tag in decided else ref)[tag][2]),
        ):
            shells = shell_volumes(triangles)
            listed = " ".join(f"{v:.4f}" for v in shells[:8])
            print(f"    {side} shells {len(shells)}, signed volumes (cubic ft): {listed}")
    RESULT["shell_readings"] = read_shells(scored, decided, ours, ref)
    if study:
        RESULT["scored_fine"] = fine_block(fine_scores, fine_moved, ref, default_scores)
    elif decided:
        fine_block(fine_scores, fine_moved, ref, default_scores)
    return 0


if __name__ == "__main__":
    sys.exit(main())
