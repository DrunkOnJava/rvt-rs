# Measure run 51796021798: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51796021798, whose head side measured `93c65d3d78d34b6f4326874e51516df257938522`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 3041 files for 103 models
- `base/`, from `measure-base`: 3039 files for 103 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the racadv models' folders, whose outputs Measure keeps to summary counts.
