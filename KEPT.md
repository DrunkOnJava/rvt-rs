# Measure run 51793849634: kept held-out and rac_advanced counts and digests

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51793849634, whose head side measured `08a183bc3b94c0eed28efda378372209ce9f822c`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 1 file for 0 models
- `base/`, from `measure-base`: 1 file for 0 models

Left out: everything but each held-out and `rac_advanced` model's `counts.txt` and `ifc.sha256`, the summary counts and export digests Measure keeps of them (Griffin, 2026-11-27, #2148), and `commit.txt`; the BIMcollab folders; and every other folder, whose outputs `refs/evidence/51793849634` keeps.
