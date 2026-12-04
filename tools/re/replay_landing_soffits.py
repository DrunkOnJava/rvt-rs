#!/usr/bin/env python3
"""Replay the opt-in RE-214 soffit repair on four published BIM4LCA pairs.

Build the probe with `cargo build --locked --release -p rvt-probes --example
probe_re214_landing_soffits`. Run this script with the probe path and the
directory containing the RVT and IFC files verified by bim4lca-measure.tsv.
See tools/ci/fetch-bim4lca.py for downloading the public Measure corpus.

The metric is the maximum distance of vertices, edge midpoints and triangle
centroids to the other mesh, in both directions. Coordinates are internal feet.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import file_digest
from itertools import product
import json
import os
from pathlib import Path
import subprocess

import ifcopenshell
import ifcopenshell.geom
import numpy as np

from ifc_common import body_leaves, site_frame


FLAT = "partition_landing_slab"
JOINED = "native_landing_soffit_join"
TOLERANCE_FEET = 0.0033
COUNTS = {"Concrete_As-Built": 21, "Timber_As-Built": 5,
          "Concrete_BuildingPermit": 21, "Timber_BuildingPermit": 4}


def verify_fixture(path, registry):
    with path.open("rb") as stream:
        actual = file_digest(stream, "sha256").hexdigest(), path.stat().st_size
    if actual != registry[path.name]:
        raise ValueError(f"Public fixture checksum or size mismatch for {path.name}")


def probe(binary, rvt, enabled):
    env = {**os.environ, "RVT_RESEARCH_LANDING_SOFFIT": str(int(enabled))}
    output = subprocess.check_output([binary, rvt], env=env, timeout=120)
    result = {}
    for line in output.splitlines():
        row = json.loads(line)
        if row["id"] in result:
            raise ValueError(f"Repeated native owner {row['id']}")
        result[row["id"]] = row
    return output, result


def reference(owner, settings, transform):
    geometry = ifcopenshell.geom.create_shape(settings, owner).geometry
    leaves = {leaf.id() for leaf in body_leaves(owner)}
    item_ids = np.asarray(geometry.item_ids)
    if not leaves or not leaves.issubset(set(item_ids)):
        raise ValueError(f"Incomplete IFC body on {owner.Tag}")
    vertices = np.asarray(geometry.verts).reshape(-1, 3)
    faces = np.asarray(geometry.faces).reshape(-1, 3)[np.isin(item_ids, list(leaves))]
    used, inverse = np.unique(faces, return_inverse=True)
    return transform(vertices[used]), inverse.reshape(-1, 3)


def samples(xyz, faces):
    a, b, c = xyz[faces].transpose(1, 0, 2)
    return np.concatenate((xyz, (a + b) / 2, (b + c) / 2, (c + a) / 2, (a + b + c) / 3))


def squared_distance_to_mesh(points, vertices, faces):
    """Exact closest point to each triangle for a bounded batch of samples."""
    a, b, c = vertices[faces].transpose(1, 0, 2)
    normal = np.cross(b - a, c - a)
    normal_squared = np.einsum("ij,ij->i", normal, normal)
    if (normal_squared <= 0).any():
        raise ValueError("Degenerate triangle in a comparison mesh")
    maxima = []
    for batch in np.array_split(points, max(1, (len(points) + 63) // 64)):
        ap = batch[:, None, :] - a
        perpendicular = np.einsum("bti,ti->bt", ap, normal)
        distance_squared = perpendicular**2 / normal_squared
        inside = np.ones_like(distance_squared, dtype=bool)
        boundaries = []
        for start, end in ((a, b), (b, c), (c, a)):
            segment = end - start
            delta = batch[:, None, :] - start
            side = np.einsum("bti,ti->bt", np.cross(segment, delta), normal)
            inside &= side >= 0
            u = np.einsum("bti,ti->bt", delta, segment) / np.einsum("ti,ti->t", segment, segment)
            difference = delta - np.clip(u, 0, 1)[..., None] * segment
            boundaries.append(np.einsum("bti,bti->bt", difference, difference))
        distances = np.where(inside, distance_squared, np.minimum.reduce(boundaries))
        maxima.append(distances.min(axis=1).max())
    return max(maxima)


def authored_shell(row):
    vertices = np.array(row["positions"])
    triangles = np.array(row["triangles"])
    n = len(triangles) // 2
    if len(triangles) != 2 * n or not np.array_equal(triangles[n:], triangles[:n, [0, 2, 1]]):
        raise ValueError(f"Unexpected two-sided display layout on {row['id']}")
    triangles = triangles[:n]
    for grid, phase in product((1e-10, 1e-9, 1e-7), (0.125, 0.625)):
        _, index = np.unique(np.floor((vertices - vertices.min(axis=0)) / grid + phase),
                             axis=0, return_inverse=True)
        welded = index[triangles]
        edges = Counter((a, b) for face in welded for a, b in zip(face, np.roll(face, -1)))
        if any(a == b or count != 1 or edges[b, a] != 1 for (a, b), count in edges.items()):
            raise ValueError(f"Landing shell does not close on {row['id']} at {grid:g} feet")
    return vertices, triangles


def replay(binary, rvt, ifc_path, expected):
    _, baseline = probe(binary, rvt, False)
    candidate_bytes, candidate = probe(binary, rvt, True)
    repeat, _ = probe(binary, rvt, True)
    if candidate_bytes != repeat or baseline.keys() != candidate.keys():
        raise ValueError("Nondeterministic results or changed native owner set")
    flat = {key for key, row in baseline.items() if row["source"] == FLAT}
    touched = {key for key in baseline if baseline[key] != candidate[key]}
    if len(flat) != expected or touched != flat:
        raise ValueError(f"Expected {expected} changed landings and found {len(touched)}")
    for key in flat:
        a, b = baseline[key], candidate[key]
        if b["source"] != JOINED or (a["parent"], a.get("globalId")) != (b["parent"], b.get("globalId")):
            raise ValueError(f"Changed aggregation or source provenance on {key}")

    ifc = ifcopenshell.open(str(ifc_path))
    reference_owners = defaultdict(list)
    for slab in ifc.by_type("IfcSlab"):
        if slab.Tag in flat and body_leaves(slab):
            reference_owners[slab.Tag].append(slab)
    transform = site_frame(ifc)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    result = []
    for key in sorted(flat):
        (owner,) = reference_owners[key]
        ref = reference(owner, settings, transform)
        new = authored_shell(candidate[key])
        forward = squared_distance_to_mesh(samples(*new), *ref)**0.5
        reverse = squared_distance_to_mesh(samples(*ref), *new)**0.5
        if max(forward, reverse) > TOLERANCE_FEET:
            raise ValueError(f"Landing {key} exceeds {TOLERANCE_FEET} ft")
        result.append({"id": key, "towardRevitFt": forward, "fromRevitFt": reverse})
    return {"fixture": rvt.stem, "unchangedControls": len(baseline) - len(flat), "landings": result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path)
    parser.add_argument("models", type=Path)
    args = parser.parse_args()
    registry_path = Path(__file__).resolve().parents[2] / "research/bim4lca-measure.tsv"
    registry = {}
    for line in registry_path.read_text().splitlines():
        if line.startswith("entry\t"):
            _, path, digest, size = line.split("\t")
            registry[Path(path).name] = digest, int(size)
    result = []
    for name, count in COUNTS.items():
        stem = "ARK_NordicLCA_Office_" + name
        rvt = args.models / f"{stem}.rvt"
        ifc = args.models / f"{stem}_Revit.ifc"
        verify_fixture(rvt, registry)
        verify_fixture(ifc, registry)
        result.append(replay(args.probe.resolve(), rvt, ifc, count))
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
