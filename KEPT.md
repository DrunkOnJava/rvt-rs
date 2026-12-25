# Measure run 51759233729: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51759233729, whose head side measured `ecc3ac315acc7d6f11f0aab161edbdd4a6ebbe21`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 8 files for 1 model
- `base/`, from `measure-base`: 7 files for 1 model
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 25 lines of `verdict.md` with a left-out folder in a path; the 4 sections of `scorer-diff.txt` that diff a left-out folder; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 41 left-out models in `verdict.md`, written as `a left-out model`.
