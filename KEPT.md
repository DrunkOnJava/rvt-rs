# Measure run 50913343223: kept probe outputs

From the artifacts of https://github.com/DrunkOnJava/rvt-rs/actions/runs/50913343223, whose head side measured `ff5095c6972a397730b0ee2c2d745afdd1789658`, by `tools/ci/keep-run-outputs.py` (#2124), which says what is kept and why:

- `head/`, from `measure-head`: 13 files for 12 models

Left out: everything but the probes' own output and `commit.txt`, which `refs/evidence/50913343223` keeps.
