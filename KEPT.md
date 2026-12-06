# Measure run 47696727916: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/47696727916, whose head side measured `4128f2cdc16e7c528085f1d34d3542f7abba5124`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 2551 files for 101 models
- `base/`, from `measure-base`: 2549 files for 101 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output.
