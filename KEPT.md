# Measure run 51798960622: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51798960622, whose head side measured `f80bff8067688b3aebebed8f3efd8249f1e4df26`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 3041 files for 103 models
- `base/`, from `measure-base`: 3039 files for 103 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 2 sections of `scorer-diff.txt` that diff a left-out folder; the 6 lines of `verdict.md` with a left-out folder in a path; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 2 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
