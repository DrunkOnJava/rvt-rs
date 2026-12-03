#!/usr/bin/env python3
"""Replay the measured rendered family cohorts on public Autodesk 2024 fixtures."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess

OPTION = "RVT_RESEARCH_RENDERED_ASSETS"


def arm(probe, model, ids, enabled):
    env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "LANG", "LC_ALL") if key in os.environ}
    env["RVT_MESH_WORKERS"] = "1"
    if enabled:
        env[OPTION] = "1"
    data = subprocess.check_output([probe, model, *map(str, ids)], env=env, timeout=180)
    rows = {row["id"]: row for row in map(json.loads, data.splitlines())}
    assert sorted(rows) == sorted(ids)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path)
    parser.add_argument("model_dir", type=Path)
    args = parser.parse_args()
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
        model = args.model_dir / (fixture["name"] + ".rvt")
        with model.open("rb") as stream:
            assert file_digest(stream, "sha256").hexdigest() == catalog[model.name]
        ids = fixture["ids"]
        before = arm(args.probe, model, ids, False)
        after = arm(args.probe, model, ids, True)
        assert all(row["triangles"] == 0 for row in before.values())
        assert all(row["triangles"] > 0 and not row["diagnostics"] and not row["unbounded"]
                   for row in after.values())
        assert after == arm(args.probe, model, ids, True)
        triangles = sum(row["triangles"] for row in after.values())
        assert triangles == fixture["triangles"]
        print(json.dumps({"fixture": fixture["name"], "completeMeshes": len(ids),
                          "triangles": triangles, "repeats": True}))


if __name__ == "__main__":
    main()
