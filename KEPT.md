# Measure run 51413828999: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999, whose head side measured `74548378d69829b5ad2b5d7cbb55fbcc965a2d7c`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2812 files for 102 models
- `base/`, from `measure-base`: 2810 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 11 lines of `verdict.md` with a left-out folder in a path; the 15 sections of `scorer-diff.txt` that diff a left-out folder; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 15 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
