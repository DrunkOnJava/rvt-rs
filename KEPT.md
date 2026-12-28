# Measure run 51823956677: kept held-out counts

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51823956677, whose head side measured `b4c6b280b1d1abda468af6c26de5862dde00d1b1`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 19 files for 18 models
- `base/`, from `measure-base`: 19 files for 18 models

Left out: everything but each held-out model's `counts.txt`, the summary counts Measure keeps of it (Griffin, 2026-11-22), and `commit.txt`; the held-out folders' other files; and every other folder, whose outputs `refs/evidence/51823956677` keeps; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the racadv models' folders, whose outputs Measure keeps to summary counts.
