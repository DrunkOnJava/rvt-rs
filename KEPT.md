# Measure run 51787314217: kept outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/51787314217, whose head side measured `b81b9473f8f171ed9ba1c54f967faf2559c57b3b`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 611 files for 102 models
- `base/`, from `measure-base`: 609 files for 102 models
- `verdict/`, from `measure-verdict`: 1 file
- `compare/`, from `compare-scorer-diff`: 1 file

Left out: every log but `timings.log`, the runner's own files, the exports, `info.json`, MCP dumps and the probes' own output; the 4 sections of `scorer-diff.txt` that diff a left-out folder; the 8 lines of `verdict.md` with a left-out folder in a path; the bimcollab models' folders, whose outputs Measure keeps to summary counts; the holdout models' folders, whose outputs Measure keeps to summary counts; the names of 52 left-out models in `verdict.md`, written as `a left-out model`; the racadv models' folders, whose outputs Measure keeps to summary counts.
