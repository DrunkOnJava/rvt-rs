#!/usr/bin/env python3
"""Replay public Autodesk rendered-family cohorts and optional BIM4LCA lighting controls."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

OPTION = "RVT_RESEARCH_RENDERED_ASSETS"
OFFICE_MODELS = (
    "ARK_NordicLCA_Office_Concrete_As-Built.rvt",
    "ARK_NordicLCA_Office_Concrete_BuildingPermit.rvt",
)


def arm(probe, model, ids, enabled):
    env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "LANG", "LC_ALL") if key in os.environ}
    env["RVT_MESH_WORKERS"] = "1"
    if enabled:
        env[OPTION] = "1"
    data = subprocess.check_output([probe, model, *map(str, ids)], env=env, timeout=180)
    rows = {row["id"]: row for row in map(json.loads, data.splitlines())}
    assert sorted(rows) == sorted(ids)
    return rows


def sha256(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def ifc_arm(binary, model, enabled, output):
    env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "LANG", "LC_ALL") if key in os.environ}
    env.update(RVT_MESH_WORKERS="1", SOURCE_DATE_EPOCH="0")
    if enabled:
        env[OPTION] = "1"
    ifc = output / ("on.ifc" if enabled else "off.ifc")
    diagnostics = ifc.with_suffix(".json")
    subprocess.run([binary, model, "--saved-meshes", "-o", ifc, "--diagnostics", diagnostics],
                   env=env, check=True, timeout=180, capture_output=True)
    return sha256(ifc), sha256(diagnostics), json.loads(diagnostics.read_text())


def replay_office_controls(binary, directory, basic, research):
    with TemporaryDirectory(prefix="rendered-asset-replay-") as scratch:
        output = Path(scratch)
        # Confirm this CLI actually executes the enabled path before comparing negative controls.
        before, after = [ifc_arm(binary, basic, enabled, output)[2] for enabled in (False, True)]
        before_count, after_count = [arm["exported"]["body_sources"]["saved_graphics_mesh"]
                                     for arm in (before, after)]
        assert after_count - before_count == 21
        print(json.dumps({"fixture": basic.stem, "savedIfcMeshes": [before_count, after_count]}))
        with (research / "bim4lca-measure.tsv").open() as stream:
            catalog = {Path(name).name: sha for line in stream if not line.startswith("#")
                       for kind, name, sha, _ in [line.rstrip().split("\t")] if kind == "entry"}
        for name in OFFICE_MODELS:
            model = directory / name
            assert sha256(model) == catalog[name], name
            before = ifc_arm(binary, model, False, output)
            after = ifc_arm(binary, model, True, output)
            assert before[:2] == after[:2], name
            print(json.dumps({"fixture": model.stem, "ifcIdentical": True,
                              "diagnosticsIdentical": True}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path)
    parser.add_argument("model_dir", type=Path)
    parser.add_argument("--ifc-cli", type=Path, help="rvt-ifc built with unstable-research")
    parser.add_argument("--office-dir", type=Path, help="directory containing the public BIM4LCA concrete Office RVTs")
    args = parser.parse_args()
    if (args.ifc_cli is None) != (args.office_dir is None):
        parser.error("--ifc-cli and --office-dir must be supplied together")
    research = Path(__file__).resolve().parents[2] / "research"
    cohorts = research / "rendered-saved-assets-cohorts.json"
    with (research / "autodesk-sample-projects.tsv").open() as stream:
        catalog = {f"{year}-{name}": sha for line in stream if not line.startswith("#")
                   for year, name, _, sha, _ in [line.rstrip().split("\t")]}
    for enabled in (False, True):
        env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "LANG", "LC_ALL") if key in os.environ}
        if enabled:
            env[OPTION] = "1"
        receipt = json.loads(subprocess.check_output([args.probe, "--check"], env=env, timeout=30))
        assert receipt == {"renderedAssets": enabled, "selectionContract": "passed"}
    for fixture in json.loads(cohorts.read_text()):
        ids = fixture["ids"]
        assert fixture["sha256"] == catalog[fixture["name"] + ".rvt"]
        for name in (fixture["name"], *fixture.get("other_saves", ())):
            model = args.model_dir / (name + ".rvt")
            assert sha256(model) == catalog[model.name], name
            before = arm(args.probe, model, ids, False)
            after = arm(args.probe, model, ids, True)
            assert all(row["triangles"] == 0 for row in before.values()), name
            assert all(row["triangles"] > 0 and not row["diagnostics"] and not row["unbounded"]
                       for row in after.values()), name
            assert after == arm(args.probe, model, ids, True), name
            triangles = sum(row["triangles"] for row in after.values())
            assert triangles == fixture["triangles"], name
            print(json.dumps({"fixture": name, "completeMeshes": len(ids),
                              "triangles": triangles, "repeats": True}))
    if args.ifc_cli is not None:
        basic = args.model_dir / "2024-racbasicsampleproject.rvt"
        replay_office_controls(args.ifc_cli, args.office_dir, basic, research)


if __name__ == "__main__":
    main()
