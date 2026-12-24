# Measure run 51495341425: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51495341425, whose head side measured `a830bd3b89f2bf3e11ee5688a9b068e1b32a85a4`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 214 files for 43 models
- `verdict/`, from `measure-verdict`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 19 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
