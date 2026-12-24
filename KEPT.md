# Measure run 51638578098: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51638578098, whose head side measured `5ffbb852464dd5b5228f56a818a84fcc4c501f1f`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 355 files for 78 models
- `verdict/`, from `measure-verdict`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output.
