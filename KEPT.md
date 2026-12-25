# Measure run 51790298112: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51790298112, whose head side measured `8116d4051837f7c25fda3c3df22db8d66c4519e3`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 36 files for 5 models
- `verdict/`, from `measure-verdict`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the holdout models' folders, whose outputs Measure keeps to summary counts; the name of 1 left-out model in `verdict.md`, written as `a left-out model`.
