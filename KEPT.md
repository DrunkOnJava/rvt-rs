# Measure run 51588916089: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51588916089, whose head side measured `fb5c56a6f53f052875a3e71814a6697300457570`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 97 files for 13 models
- `base/`, from `measure-base`: 96 files for 13 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output.
