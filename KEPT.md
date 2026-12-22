# Measure run 50951616364: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/50951616364, whose head side measured `cdebe90cfecaffda4e1fa2f9d9c239ebb7d3ba2c`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 153 files for 30 models
- `base/`, from `measure-base`: 151 files for 30 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 13 sections of `scorer-diff.txt` that diff a left-out folder; the 25 lines of `verdict.md` with a left-out folder in a path; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 61 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
