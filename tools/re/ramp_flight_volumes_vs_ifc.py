#!/usr/bin/env python3
"""Each ramp flight's body volume against Revit's NetVolume (#2186, flight 1386050).

Revit's export writes Qto_RampFlightBaseQuantities.NetVolume on every flight,
including 1386050 on the BIM4LCA office terrain models, whose body rvt-rs draws
as an open mesh (edges used once) where Revit's export is closed. A closed body's
volume is its signed volume; an open one's depends on where it is measured
from, unless every open edge borders a zero-area crack. This prints, for each
IfcRampFlight in either file, Revit's NetVolume, and the body's signed volume
measured from two origins (the world origin and the body's own centroid),
with the count of edges used once.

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


def report(label, path):
    model = ifcopenshell.open(path)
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


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    report("rvt-rs", sys.argv[1])
    report("Revit", sys.argv[2])
    print("exit 0")


if __name__ == "__main__":
    main()
