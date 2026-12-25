# Measure run 51740316593: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51740316593, whose head side measured `f8c47216df8e3feb3accb22063da589e155308a3`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2980 files for 102 models
- `base/`, from `measure-base`: 2978 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 14 lines of `verdict.md` with a left-out folder in a path; the 24 sections of `scorer-diff.txt` that diff a left-out folder; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 24 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
