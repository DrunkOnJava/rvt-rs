# Measure run 51545548906: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51545548906, whose head side measured `c986ba074bb9228b105f2a6fbbdc564bf925c41c`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2938 files for 102 models
- `base/`, from `measure-base`: 2936 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 1 section of `scorer-diff.txt` that diff a left-out folder; the 25 lines of `verdict.md` with a left-out folder in a path; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the name of 1 left-out model in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
