#!/usr/bin/env python3
"""Each ramp flight's body volume against Revit's NetVolume (#2186, flight 1386050).

Revit's export writes Qto_RampFlightBaseQuantities.NetVolume on every flight,
including 1386050 on the BIM4LCA office terrain models, whose body rvt-rs draws
as an open mesh (edges used once) where IfcOpenShell meshes Revit's export
closed. A closed body's volume is its signed volume; an open one's depends on
where it is measured from, unless every open edge borders a zero-area crack.
This prints each file's volume unit, then, for each IfcRampFlight in either
file: Revit's NetVolume; the body's signed volume from the world origin and
from its own centroid; the count of edges used once; a replay of the crack
check tried in #2208 (at 1e-6 ft, and at 1e-5 to 1e-2 ft where that leaves
edges uncovered); and the body's summed area vector.

The replay reads IfcOpenShell's mesh of the written file, whose coordinates the
writer rounds to 0.000001 m and which can hold fewer triangles than rvt-rs's own
mesh (11,400 against 11,684 for flight 1386050). It does not reproduce the check
on the mesh the exporter tests; probes/examples/probe_2186_flight_crack_checks.rs
runs the same tests there.

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).
Usage:
    python3 tools/re/ramp_flight_volumes_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""
import collections
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element as element_util


def net_volume(flight):
    for name, props in element_util.get_psets(flight, qtos_only=True).items():
        if name == "Qto_RampFlightBaseQuantities" and "NetVolume" in props:
            return props["NetVolume"]
    return None


def signed_volume(verts, faces, origin):
    ox, oy, oz = origin
    total = 0.0
    for i in range(0, len(faces), 3):
        a, b, c = faces[i], faces[i + 1], faces[i + 2]
        ax, ay, az = verts[3 * a] - ox, verts[3 * a + 1] - oy, verts[3 * a + 2] - oz
        bx, by, bz = verts[3 * b] - ox, verts[3 * b + 1] - oy, verts[3 * b + 2] - oz
        cx, cy, cz = verts[3 * c] - ox, verts[3 * c + 1] - oy, verts[3 * c + 2] - oz
        total += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx)
    return total / 6.0


def open_edges(verts, faces):
    # Weld by position to 1e-6 m, so a body written as separate faces is read as one surface.
    key = {}
    ids = []
    for i in range(0, len(verts), 3):
        k = (round(verts[i], 6), round(verts[i + 1], 6), round(verts[i + 2], 6))
        ids.append(key.setdefault(k, len(key)))
    count = collections.Counter()
    for i in range(0, len(faces), 3):
        tri = [ids[faces[i]], ids[faces[i + 1]], ids[faces[i + 2]]]
        for j in range(3):
            e = tuple(sorted((tri[j], tri[(j + 1) % 3])))
            if e[0] != e[1]:
                count[e] += 1
    return sum(1 for n in count.values() if n == 1)


# The tolerances of the crack check tried in #2208 (03cb1c0c, removed), in metres: IfcOpenShell meshes in metres.
FOOT = 0.3048
WELD_M = 1e-6 * FOOT
CRACK_M = 1e-6 * FOOT
MAX_OPEN_EDGES = 5000


def crack_rule(verts, faces, crack_m=CRACK_M):
    """Replays the crack check tried in #2208 (03cb1c0c) on IfcOpenShell's mesh: (directed edges used more than
    once, open edges, open edges no opposite collinear open edge covers end to end). The check
    gave a volume only when the first and last were 0 and the open edges at most 5,000."""
    key, ids, pts = {}, [], []
    for i in range(0, len(verts), 3):
        p = (verts[i], verts[i + 1], verts[i + 2])
        k = tuple(round(c / WELD_M) for c in p)
        if k not in key:
            key[k] = len(pts)
            pts.append(p)
        ids.append(key[k])
    directed = collections.Counter()
    for i in range(0, len(faces), 3):
        a, b, c = ids[faces[i]], ids[faces[i + 1]], ids[faces[i + 2]]
        if a == b or b == c or c == a:
            continue
        for e in ((a, b), (b, c), (c, a)):
            directed[e] += 1
    repeated = sum(1 for n in directed.values() if n > 1)
    open_ = [e for e in directed if (e[1], e[0]) not in directed]
    if len(open_) > MAX_OPEN_EDGES:
        return repeated, len(open_), None
    uncovered = 0
    for f, t in open_:
        p, q = pts[f], pts[t]
        d = [q[j] - p[j] for j in range(3)]
        length = sum(x * x for x in d) ** 0.5
        if length <= crack_m:
            uncovered += 1
            continue
        u = [x / length for x in d]
        spans = []
        for g, h in open_:
            a, b = pts[g], pts[h]
            if sum((a[j] - b[j]) * u[j] for j in range(3)) <= 0:
                continue
            ends = []
            for x in (a, b):
                off = [x[j] - p[j] for j in range(3)]
                s_ = sum(off[j] * u[j] for j in range(3))
                gap = sum((off[j] - u[j] * s_) ** 2 for j in range(3)) ** 0.5
                ends.append((s_, gap))
            if ends[0][1] > crack_m or ends[1][1] > crack_m:
                continue
            spans.append((min(ends[0][0], ends[1][0]), max(ends[0][0], ends[1][0])))
        spans.sort()
        reached = 0.0
        for start, end in spans:
            if start > reached + crack_m:
                break
            reached = max(reached, end)
        if reached < length - crack_m:
            uncovered += 1
    return repeated, len(open_), uncovered


def short_open_edges(verts, faces, tol_m):
    """Open edges (after the rule's weld) no longer than tol_m: the replay counts these as
    uncovered, as the rule refuses them, so a high count at a wide tolerance can be these alone."""
    key, ids, pts = {}, [], []
    for i in range(0, len(verts), 3):
        p = (verts[i], verts[i + 1], verts[i + 2])
        k = tuple(round(c / WELD_M) for c in p)
        if k not in key:
            key[k] = len(pts)
            pts.append(p)
        ids.append(key[k])
    directed = set()
    for i in range(0, len(faces), 3):
        a, b, c = ids[faces[i]], ids[faces[i + 1]], ids[faces[i + 2]]
        if a == b or b == c or c == a:
            continue
        directed.update(((a, b), (b, c), (c, a)))
    return sum(
        1 for f, t in directed
        if (t, f) not in directed
        and sum((pts[t][j] - pts[f][j]) ** 2 for j in range(3)) ** 0.5 <= tol_m
    )


def area_vector(verts, faces):
    """Half the sum of the triangles' cross products. A closed surface sums to zero; an open
    one's signed volume moves by this vector dotted with the shift of the point summed from."""
    sx = sy = sz = 0.0
    for i in range(0, len(faces), 3):
        a, b, c = faces[i], faces[i + 1], faces[i + 2]
        ux, uy, uz = (verts[3 * b + j] - verts[3 * a + j] for j in range(3))
        vx, vy, vz = (verts[3 * c + j] - verts[3 * a + j] for j in range(3))
        sx += uy * vz - uz * vy
        sy += uz * vx - ux * vz
        sz += ux * vy - uy * vx
    return sx / 2, sy / 2, sz / 2


def volume_unit(model):
    for unit in model.by_type("IfcNamedUnit"):
        if unit.UnitType == "VOLUMEUNIT":
            prefix = getattr(unit, "Prefix", None) or ""
            return f"{prefix}{getattr(unit, 'Name', None) or unit.is_a()}"
    return "not stated"


def report(label, path):
    model = ifcopenshell.open(path)
    print(f"{label}: NetVolume unit {volume_unit(model)}; signed volumes are in cubic metres (IfcOpenShell meshes in metres)")
    settings = ifcopenshell.geom.settings()
    settings.set(settings.USE_WORLD_COORDS, True)
    for flight in sorted(model.by_type("IfcRampFlight"), key=lambda f: str(f.Tag)):
        try:
            shape = ifcopenshell.geom.create_shape(settings, flight)
            geometry = shape.geometry
            verts = list(geometry.verts)
            faces = list(geometry.faces)
        except Exception as error:  # a body IfcOpenShell cannot mesh is reported, not fatal
            print(f"{label} flight {flight.Tag}: no mesh ({error})")
            continue
        n = len(verts) // 3
        centroid = tuple(sum(verts[i::3]) / n for i in range(3)) if n else (0.0, 0.0, 0.0)
        v_world = signed_volume(verts, faces, (0.0, 0.0, 0.0))
        v_centre = signed_volume(verts, faces, centroid)
        nv = net_volume(flight)
        nv_text = "-" if nv is None else f"{nv:.6g}"
        print(
            f"{label} flight {flight.Tag}: NetVolume {nv_text}, signed volume {v_world:.6g} "
            f"(from the origin) {v_centre:.6g} (from its centroid), triangles {len(faces) // 3}, "
            f"edges used once {open_edges(verts, faces)}"
        )
        repeated, n_open, uncovered = crack_rule(verts, faces)
        print(
            f"  crack check on the file's mesh: directed edges used more than once {repeated}, open edges {n_open}, "
            f"uncovered {'over the cap' if uncovered is None else uncovered}"
        )
        if uncovered:
            # How far the open edges are from being covered: the same check at wider
            # tolerances, in feet. A diagnostic only; the rule's own is 1e-6 ft.
            widths = []
            for feet in (1e-5, 1e-4, 1e-3, 1e-2):
                short = short_open_edges(verts, faces, feet * FOOT)
                widths.append(f"{feet:g} ft {crack_rule(verts, faces, feet * FOOT)[2]} ({short} no longer than it)")
            print("  uncovered at wider tolerances: " + ", ".join(widths))
        ax, ay, az = area_vector(verts, faces)
        print(f"  summed area vector ({ax:.3g}, {ay:.3g}, {az:.3g}) m2: zero when the volume is the same from every point")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    report("rvt-rs", sys.argv[1])
    report("Revit", sys.argv[2])
    print("exit 0")


if __name__ == "__main__":
    main()
