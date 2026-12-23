#!/usr/bin/env python3
"""Compare the public all-planar Saved corner to its same-save Revit IFC.

Requires IfcOpenShell and NumPy, plus the public RVT and paired IFC named in
research/bim4lca-measure.tsv. The probe leaves the model files untouched.
"""

import argparse
from collections import Counter
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess

import ifcopenshell
import ifcopenshell.geom
import numpy as np

from ifc_common import site_frame
from mesh_bodies_vs_ifc import surface_distance

CASE = "ARK_NordicLCA_Housing_Concrete_As-Built"
TAG = 2000732
GLOBAL_ID = "1SJEvIPHXEr9ZFNzoyL4bE"
OPTION = "RVT_RESEARCH_PLANAR_CORNER"


def verify_fixture(path, expected_name):
    catalog = Path(__file__).resolve().parents[2] / "research/bim4lca-measure.tsv"
    hashes = {
        Path(row[1]).name: row[2]
        for line in catalog.read_text().splitlines()
        if (row := line.split("\t"))[0] == "entry"
    }
    with path.open("rb") as source:
        digest = file_digest(source, "sha256").hexdigest()
    if digest != hashes[expected_name]:
        raise ValueError(f"checksum does not match the public fixture {expected_name}")
    return digest


def run(probe, source, enabled):
    env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "LANG", "LC_ALL") if key in os.environ}
    env["RVT_MESH_WORKERS"] = "1"
    if not enabled:
        env[OPTION] = "0"
    data = subprocess.check_output(
        [probe, source, str(TAG), "--mesh"], env=env, timeout=180
    )
    row = json.loads(data)
    assert row["id"] == TAG
    return row


def samples(points, faces):
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    edges = np.unique(np.sort(edges, axis=1), axis=0)
    return np.concatenate([points, points[edges].mean(axis=1), points[faces].mean(axis=1)])


def require_closed(points, faces):
    _, point_id = np.unique(points, axis=0, return_inverse=True)
    incidence = Counter()
    for triangle in point_id[faces]:
        a, b, c = (int(point) for point in triangle)
        assert len({a, b, c}) == 3
        incidence.update([(a, b), (b, c), (c, a)])
    assert incidence
    assert all(count == 1 and incidence[b, a] == 1 for (a, b), count in incidence.items())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("probe", "rvt", "ifc"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    rvt_sha256 = verify_fixture(args.rvt, f"{CASE}.rvt")
    ifc_sha256 = verify_fixture(args.ifc, f"{CASE}_Revit.ifc")
    base = run(args.probe, args.rvt, False)
    candidate = run(args.probe, args.rvt, True)
    assert candidate == run(args.probe, args.rvt, True)
    assert any("disconnected UV boundary" in item for item in base["diagnostics"])
    assert not candidate["diagnostics"] and candidate["unbounded"] == 0
    assert candidate["triangles"] == 66

    points = np.asarray(candidate["mesh"]["vertices"], dtype=float)
    faces = np.asarray(candidate["mesh"]["triangles"], dtype=int)
    require_closed(points, faces)
    reference = ifcopenshell.open(str(args.ifc))
    product = reference.by_guid(GLOBAL_ID)
    assert product.is_a("IfcSpace") and product.Name.endswith(f":{TAG}")
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    shape = ifcopenshell.geom.create_shape(settings, product)
    ref_points = site_frame(reference)(np.asarray(shape.geometry.verts).reshape(-1, 3))
    ref_faces = np.asarray(shape.geometry.faces, dtype=int).reshape(-1, 3)
    assert len(ref_faces) == 66
    forward = surface_distance(samples(points, faces), ref_points[ref_faces])
    reverse = surface_distance(samples(ref_points, ref_faces), points[faces])
    assert max(forward, reverse) < 1e-5
    print(json.dumps({
        "rvtSha256": rvt_sha256, "ifcSha256": ifc_sha256,
        "triangles": len(faces), "closedDirectedShell": True, "repeatedMeshIdentical": True,
        "candidateToRevitFt": forward, "revitToCandidateFt": reverse,
    }, indent=2))


if __name__ == "__main__":
    main()
