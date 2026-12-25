# Measure run 51793849634: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51793849634, whose head side measured `08a183bc3b94c0eed28efda378372209ce9f822c`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 16 files for 2 models
- `base/`, from `measure-base`: 16 files for 2 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output.
