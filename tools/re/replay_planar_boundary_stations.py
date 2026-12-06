"""Check the public RE1 Mechanical trim witness with a built observer."""

from collections import Counter, defaultdict
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory


PUBLIC_TAG = 439148
SOURCE_SHA256 = "d559720177aa0ec435133f804e7c45d60da2deb9d5585bb3d55f4830139c014b"
WELDS_FT = (1e-7, 1e-9, 1e-10)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def read_buffers(folder):
    points = (folder / f"{PUBLIC_TAG}.f64").read_bytes()
    indices = (folder / f"{PUBLIC_TAG}.u32").read_bytes()
    ledger = json.loads((folder / f"{PUBLIC_TAG}.ledger.json").read_text())
    vertices = list(struct.iter_unpack("<ddd", points))
    faces = list(struct.iter_unpack("<III", indices))
    start = 0
    carriers = defaultdict(list)
    for row in ledger:
        end = start + row["triangles"]
        key = row["source_owner"], row["carrier"]
        carriers[key].extend(tuple(vertices[i] for i in face) for face in faces[start:end])
        start = end
    require(start == len(faces), "carrier ledger and triangle buffer differ")
    return points, carriers


def topology(triangles, tolerance):
    origin = triangles[0][0]
    usage = Counter()
    for points in triangles:
        a, b, c = [tuple(round((x - o) / tolerance) for x, o in zip(p, origin)) for p in points]
        require(len({a, b, c}) == 3, "collapsed triangle")
        usage.update(((a, b), (b, c), (c, a)))
    one_sided = 0
    for a, b in {tuple(sorted((u, v))) for u, v in usage}:
        counts = usage[a, b], usage[b, a]
        require(counts in ((1, 1), (1, 0), (0, 1)), "nonmanifold or same-direction edge")
        one_sided += sum(counts) == 1
    return one_sided


def main(before_probe, after_probe, source):
    require(hashlib.sha256(source.read_bytes()).hexdigest() == SOURCE_SHA256,
            "expected the public RE1 Mechanical RVT from the rvt-rs witness registry")
    with TemporaryDirectory(prefix="public-planar-witness-") as scratch:
        parent = Path(scratch)
        arms = []
        for name, probe in (("before", before_probe), ("after", after_probe)):
            folder = parent / name
            env = {k: os.environ[k] for k in ("PATH", "TMPDIR", "LC_ALL", "LANG") if k in os.environ}
            env["RVT_MESH_WORKERS"] = "1"
            row = json.loads(subprocess.check_output([probe, source, folder, str(PUBLIC_TAG)], env=env))
            require(not row["diagnostics"] and row["unbounded"] == 0, "partial Saved result")
            arms.append(read_buffers(folder))
        (points_before, before), (points_after, after) = arms
        require(points_before == points_after, "authored vertex buffer changed")
        require(before.keys() == after.keys(), "carrier set changed")
        changed = [key for key, mesh in before.items() if mesh != after[key]]
        require(len(changed) == 1, "expected exactly one affected carrier")
        old, new = (side[changed[0]] for side in (before, after))
        require((len(old), len(new)) == (27, 28), "unexpected carrier triangle counts")
        for tolerance in WELDS_FT:
            require(topology(old, tolerance) == 3 and topology(new, tolerance) == 0,
                    f"expected three to zero one-sided edges at {tolerance:g} ft")
        print(json.dumps({"publicElementId": PUBLIC_TAG, "oneSidedEdges": [3, 0],
                          "carrierTriangles": [27, 28], "vertexBufferIdentical": True}))


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("usage: replay_planar_boundary_stations.py BASE_PROBE HEAD_PROBE RE1-Mechanical.rvt")
    main(*map(Path, sys.argv[1:]))
