# SESSION — ES-remap-00 on Revit 2020

Run directory: `research/es-remap/golden/2020-20261224-b3c46ee/`.

## Driver

- **Revit:** Autodesk Revit 2020, build `20190327_2315(x64)` (`bundle.json` → `revit_build`; every observation repeats it).
- **Revit driver:** `RvtEsRemapOracle` — a local C# Revit add-in (`IExternalApplication`) that ports the `ES-remap-00` runner logic from `tools/oracle/runner/pyrevit/RvtOracle.extension/lib/rvt_oracle.py`.
  **pyRevit is not installed on this machine and was not used for this run.** The pyRevit push-button and `rvt_oracle.py` changes in this PR were syntax-checked but not executed; the executed driver was the C# add-in. The port reproduces the same fixture (`ES-remap-00`), seed roles, transition list, truth capture (`truth-*.json`), observation shape and report files (`bundle.json`, `observations.json`, `runner.log`).
  - executed driver DLL SHA-256: `216a5125656bbf7fa1bd94f3d8c0fe65389d0bb8b7af1d3a76fac45a39cff93f`
  - port source SHA-256: `4b37acf2b8830bc24ec686e52f7f5aa50d3e4daf0818890d3d802425e92a26e0` (`RvtEsRemapOracle.cs`, kept with the contributor and not part of this PR)
- **rvt-rs commit:** `b3c46ee2cbb2ad15ccff9242456a8473e3959e09` — "oracle: run the ES-remap seed from a template-less project", branched from upstream `main` `f432727c4cda07efa844f3987cab64b2936fe426`. The directory name uses its first seven characters. The runner fixes and this run come from that tree; Revit wrote the run into a neutral output folder and its files were copied here unchanged.
- **Machine:** ASUS desktop (System Product Name), 12th Gen Intel Core i9-12900K, 24 logical CPUs, 63.7 GiB RAM; Windows 11 Pro (zh-CN) 10.0.26300, build 26300.10253, x64.
- **Ratified by:** repository owner DrunkOnJava — https://github.com/DrunkOnJava/rvt-rs/issues/1197#issuecomment-8015859871 (2026-12-24T01:20:00Z), approving owned synthetic ES-remap fixtures from Revit 2019 or 2020 under `research/es-remap/golden/` with template-less projects.
- **Transcript pointer:** DeepSeek Harness agent session `es-remap-1197-fixtures` (sub-agent of the issue #1197 lead), 2026-12-24. The transcript is not published; this directory and its `runner.log` are its committed output. Working notes, the C# port source and the host log remain in the contributor's workspace, outside this PR.

## How Revit produced the files

- Both the seed and the `C3a`/`C4a` destination document are created with `Application.NewProjectDocument(UnitSystem.Metric)` — **no project template** is passed or loaded. Revit's template-less document nevertheless contains its built-in system content: on this build 1854 elements, one Level (`Level 1`, elevation 0), three wall types (`Wall 1` #1710, `Curtain Wall 1` #1711, `Stacked Wall 1` #1712) and default wall type #1710. No level or wall type had to be synthesised; the runner helper would create/select one if the document had none.
- The seed is built by the runner with one Wall `W` (`Wall.Create` taking this wall type and level, height 10.0 ft, offset 0.0, structural), two DirectShape boxes `T` and `X`, one DataStorage `DS`, and the `ES-remap-00` extensible-storage schema on `W` and `DS`. API truth is captured by the runner into `truth-*.json`.
- Each transition works on a fresh copy of `seed-ES-remap-00.rvt` in a temporary work directory, makes one committed change, saves through Revit `SaveAs`, and records API truth after the change.
- `truth-C3a.json` and `truth-C4a.json` are captured in the template-less destination project after the cross-document copy; `C3a-source.rvt` / `C4a-source.rvt` are the source-side outputs of those transitions.
- `observations.json`, `truth-*.json` and the `.rvt` files were written by the runner and were not edited by hand.

## Reruns, discarded attempts and caveats

- **In this directory:** every transition `N1`, `N2`, `N3`, `N4`, `R1`, `R2`, `C1`, `C2`, `C3a`, `C4a` ran once. No transition was re-run, replaced or hand-corrected.
- **Earlier attempts, not committed:** (1) a first 2019 probe stopped with an `IOException` while hashing the freshly saved seed because Revit still held the file open; the runner now hashes through a shared-read `FileStream` and closes the seed document before the transitions; (2) an exploratory 2020 run and a first 2019+2020 pair (both 09:47 local) were discarded and regenerated with Revit's temp/output directories moved to neutral, user-name-free paths, because the saved files' embedded "Last Save Path" would otherwise have carried the contributor's workspace path. None of those attempts contributed a file to this directory.
- **pyRevit:** not installed, not run. The Python runner fixes in this PR mirror the behaviour exercised through the C# add-in port but have not themselves been executed in Revit.
- **Saved-file metadata:** the files were saved under `D:\es-remap-golden\2020-20261224-b3c46ee\` (embedded "Last Save Path") with an empty Revit `Username`; the Revit temp directory used for the run also had no user name in its path.
- **Scope:** 180 observations = 10 transitions × 18 reference leaves (`W` and `DS`, 9 leaves each). `span` is `null` and `oracle_agrees` is `null` throughout: this is API-side truth (E1 evidence tier), not a decoder claim.

## Provenance and licence

The runner, the schema and the fixture definition are part of rvt-rs (Apache-2.0). These files are owned synthetic fixtures generated for issue #1197: the seed is built from scratch in a template-less project and contains no Autodesk sample content. The only Autodesk-authored content is what Revit itself puts into any new project (the built-in Level and system-family wall types listed above).

## File checks

- Run size: 4.9 MiB (28 files: 13 `.rvt`, 11 truth JSON, `bundle.json`, `observations.json`, `runner.log`, `SESSION.md`), under the 64 MiB limit.
- Ledger: `bundle.json` lists 13 files whose SHA-256 values match the `.rvt` files on disk; `bundle.json.observation_count` is 180 and `observations.json` has 180 records.
- Fixture law (`bundle.json`): `{"discovery_source": "owned_synthetics", "mutations_per_transition": 1, "production_corpora": "regression_only"}`.
