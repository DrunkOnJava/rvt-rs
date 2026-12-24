# Measure run 51592301660: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51592301660, whose head side measured `4ead0e05934df68c23574a1a165bb419df06fc60`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 427 files for 102 models
- `base/`, from `measure-base`: 425 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 38 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
