# Measure run 51540740234: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51540740234, whose head side measured `53ae45c088e385d7b0b4df8994bc6bad5e313e8a`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2896 files for 102 models
- `base/`, from `measure-base`: 2894 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 17 sections of `scorer-diff.txt` that diff a left-out folder; the 25 lines of `verdict.md` with a left-out folder in a path; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 11 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
