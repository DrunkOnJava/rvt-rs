# Measure run 50913343223: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/50913343223, whose head side measured `ff5095c6972a397730b0ee2c2d745afdd1789658`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 61 files for 12 models
- `verdict/`, from `measure-verdict`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output.
