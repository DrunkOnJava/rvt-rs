# Measure run 51580029668: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51580029668, whose head side measured `00564f931ce435b6e162e45a48bbd77f702aa3c1`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2938 files for 102 models
- `base/`, from `measure-base`: 2936 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the racadv models' folders, whose outputs Measure keeps to summary counts.
