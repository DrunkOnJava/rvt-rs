# Measure run 51808442755: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51808442755, whose head side measured `b1df7d582c6a099cfb402f6f321977d231ed7d79`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 3101 files for 104 models
- `base/`, from `measure-base`: 3099 files for 104 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 23 lines of `verdict.md` with a left-out folder in a path; the 5 sections of `scorer-diff.txt` that diff a left-out folder; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 5 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
