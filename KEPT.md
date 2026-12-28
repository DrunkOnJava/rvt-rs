# Measure run 51863777426: kept held-out counts

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51863777426, whose head side measured `df0757312736489f15c36de04643da33bb746e3f`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 19 files for 18 models
- `base/`, from `measure-base`: 19 files for 18 models

Left out: everything but each held-out model's `counts.txt`, the summary counts Measure keeps of it (Griffin, 2026-11-22), and `commit.txt`; the held-out folders' other files; and every other folder, whose outputs `refs/evidence/51863777426` keeps; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the racadv models' folders, whose outputs Measure keeps to summary counts.
