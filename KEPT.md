# Measure run 51516281226: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51516281226, whose head side measured `1e89fc37b0f5cf497578ffe0be2d807d2f5ca9ac`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2854 files for 102 models
- `base/`, from `measure-base`: 2852 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 1 section of `scorer-diff.txt` that diff a left-out folder; the 12 lines of `verdict.md` with a left-out folder in a path; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the name of 1 left-out model in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
