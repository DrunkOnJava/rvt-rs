# Committed oracle runs (`research/es-remap/golden/`)

Every Revit-hosted run of the ES-remap oracle
([`tools/oracle/runner/pyrevit`](../../../tools/oracle/runner/pyrevit/README.md))
that is worth keeping goes here as one directory, committed as-is:

```text
research/es-remap/golden/
  2020-20261224-b3c46ee/          # <revit-version>-<yyyymmdd>-<short git sha of rvt-rs at run time>
    bundle.json                    # file hashes, seed roles, Revit version/build, transitions, fixture law
    observations.json              # one record per (owner, reference path, transition)
    truth-seed.json … truth-C4a.json
    seed-ES-remap-00.rvt, N1.rvt … C4a.rvt, C3a-source.rvt, C4a-source.rvt
    runner.log
    SESSION.md                     # who/what drove Revit and how (see below)
```

Two runs are here, on Revit 2019 and Revit 2020, both by @WallanceLee
([#2498](https://github.com/DrunkOnJava/rvt-rs/pull/2498)).

`tests/addin_references.rs` runs in normal CI. For every run directory it reads
each file that has a `truth-*.json` and holds every reference to it: rvt-rs has
to read the value that Revit's API read, at the same place
([RE-594](../../../reports/element-framing/RE-594-add-in-references.md)). The
maintainer checks by hand that the files match `bundle.json`'s hashes and that
the Revit build is recorded. Committing a run is not a capability claim (unified
report §15.15: promotion needs API ↔ decoded agreement, save/reopen
confirmation, several id magnitudes, fresh Revit processes, negative controls,
and normalized-record localization).

## What a run must include

- **The files.** All of them — the seed and every transition output. They
  are owned synthetics built in an empty project without a template (Lane A,
  Apache-2.0), so no Autodesk sample content is in them. Keep a run under
  64 MiB.
- **`SESSION.md` (provenance).** Written by whoever drove Revit — a person or
  a computer-use agent. Minimum: Revit release + build (from `bundle.json`),
  the pyRevit version, the rvt-rs commit the runner came from, the machine
  (VM/hardware, OS build), who ratified the run, and a pointer to the
  session recording or agent transcript if one exists. If any transition was
  re-run or hand-corrected, say so per transition.
- **Untouched runner output.** Do not edit `observations.json` or the truth
  files by hand; fix the runner and re-run.

## Naming and tagging

Directory name: `<revit-version>-<yyyymmdd>-<rvt-rs short sha>`. The
`revit_build` string inside `bundle.json` (e.g. `20190327_2315(x64)`) is the
authoritative build tag; every observation carries `revit_version` and
`revit_build` too, so records stay attributable after they are merged into
larger evidence tables.

## Replay

Re-running the runner on the same Revit build from the same seed manifest
must reproduce the same observation *classifications* (the `kind`,
transitions, and reference transitions) — ElementId numbers and file hashes
will differ per session. A replay that changes a classification is a
finding, not noise: record it in `docs/disc-112-coordination.md` and open an
issue before touching the manifest.

## Next step

A run on Revit 2021 or later: those releases describe a stored field in another
form ([RE-527](../../../reports/element-framing/RE-527-add-in-data-before-2021.md)).
