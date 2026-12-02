# RE-499: A ramp whose every run has both its side boundaries is written as Revit's export writes it, a container whose one IfcRampFlight carries the body

**Date:** 2026-11-28
**Issues:** #2007 (RE-467, #1988).
**Artefacts:** the BIM4LCA office, its terrain model and housing files (VTT, CC BY-SA 4.0; Revit 2024), each with Revit's own IFC4 export, on Measure; Autodesk's Snowdon Towers Architectural 2024 sample with Revit's own IFC4 export (local only, `_corpus_candidates/snowdon/`; on Measure the sample has no Revit export).
**Status:** positive on all 14 ramps of the public corpus (4 models, 3 projects): the 9 Revit writes as containers and the 5 it writes plain are told apart by each ramp's run list, and every flight's GlobalId is Revit's. The plain side rests on one project, the BIM4LCA office (`docs/one-project-rules.md`). The flight's own property sets are not written. Measured against `main` on every public model, the samples and the held-out files: only the 13 exports holding a container ramp move.

## 1. What Revit's export writes

`revit-ifc` (CLEANROOM.md source 5; read and cited, no code copied) writes a native ramp through `StairsExporter.ExportLegacyStairOrRampAsContainer` first (`RampExporter.Export`): one `IfcRampFlight` per run the native `ExporterIFCUtils.GetLegacyStairOrRampComponents` gives geometry for, its GlobalId the hash of `<ramp's GlobalId>Sub-element:Flight:0Run:<run>` (`StairsExporter`, `GUIDUtil.CreateGUIDString`, `GUIDUtil.GenerateIFCGuidFrom`). A ramp that call gives nothing for is written plain, an `IfcRamp` with its own body. Which ramps the native call answers for is not in the source.

Revit's Snowdon Towers export, read as text: each of its two container ramps (832422, 1501264) is an `IfcRamp` with `Representation` `$`, three property sets (`Pset_EnvironmentalImpactIndicators`, `Pset_RampCommon`, `Pset_RampFlightCommon`) and the storey's containment, aggregating one `IfcRampFlight` and the ramp's two railings. The flight carries the ramp's Tag, its name with `:1`, `NOTDEFINED`, a placement under the ramp's, the body (extruded solids: three on 832422, one on 1501264), the ramp's material and two property sets (`Pset_EnvironmentalImpactIndicators`, `Pset_RampFlightCommon`). No type object and no landing slab is written. Revit's BIM4LCA exports (`tools/re/ramp_export_shape.py` at `87f50ee0`, run [46188337348](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46188337348)) are the same in what it prints (Tag, GlobalId, type, name, body, sets): all 7 containers (the office's 1, the terrain model's 5, the housing's 1) have no body and one `IfcRampFlight` with the ramp's Tag, its name with `:1`, `NOTDEFINED` and the body (an `IfcExtrudedAreaSolid`, a `IfcPolygonalFaceSet` on terrain ramp 1386050), and the flight carries `Qto_RampFlightBaseQuantities` beside the two sets; the 5 plain ramps have their own body and no part. The hash key gives all 9 flights' GlobalIds exactly (2 Snowdon, 7 BIM4LCA).

## 2. What tells them apart

Every `Ramp` record holds its run list, `m_runBdryMap`: per run its id, its left and right boundary sketch lines (`m_leftBdryId`, `m_rightBdryId`), its risers, length and landing centre lines. Read whole (`probe_2007_ramp_symbols` at `5ffa3264`, runs [46187597886](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46187597886) and [46187607353](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46187607353)):

| Model | Container in Revit's export | Plain in Revit's export |
| --- | --- | --- |
| BIM4LCA office | 1440596: 1 run, both boundaries | 1439414, 1465824: 1 run, right boundary unset (-1); 1440087, 1465840: 1 run, left boundary unset |
| BIM4LCA office, terrain | 1385462, 1385641, 1385926, 1386050, 1387294: 1 run each, both boundaries | 1386524: no run |
| BIM4LCA housing | 1347699: 1 run, both boundaries | none |
| Snowdon Towers Architectural | 832422: 2 runs, both boundaries on each, and 3 landing lines; 1501264: 1 run, both boundaries | none |

The rule: a ramp with at least one run, every run with both boundaries set, is a container. 14 of 14. The runs say which ramps are containers, not how many flights each gets: 832422 has two runs and is one flight in Revit's export, holding three solids. That case rests on this one ramp, whose Revit export is local only. The ramps' symbols, types, levels, slopes, rises and sketch lines were read first and none separates the two (#2007, [issuecomment-7232192485](https://github.com/DrunkOnJava/rvt-rs/issues/2007#issuecomment-7232192485)); a run with a side missing fits a native call that cannot build the run's geometry, which is a reading, not a source.

The railings follow the same rule. Revit aggregates a railing under its ramp only when the ramp is a container (`RailingExporter.GetStairOrRampHostId`, the container cache). RE-467 decided it by the railing's own level, which fits every ramp railing measured; the office's eight railings that carry a level are the ones on its four one-sided ramps. The two criteria give the same railings on every railing measured and nothing measured tells them apart; the container rule replaces the level test because it is the one `revit-ifc` names.

**How far it reaches.** All five plain ramps are in one project; no other public model holds a ramp, and no held-out pair holds one in both of its exports (RE-353). A ramp of another release is not read (Revit 2024 only, `RAMP_RAILING_REVIT_VERSIONS`).

## 3. What rvt-rs writes

`native_stairs::railing_records` reads the ramps' run lists in the railing pass (no pass of its own), and `RailingRecords::container_ramps` names the containers; such a ramp is marked (`RAMP_CONTAINER_FIELD`), and its railings are its parts. After every step that sets or replaces a body, `ifc::ramp_flights::attach` gives each container ramp with a body and a Revit GlobalId one `IfcRampFlight`: the ramp's body and materials move to it, it takes the ramp's Tag, placement, its name with `:1` and `NOTDEFINED`, its GlobalId is the hash above, and it is the first part of the ramp's aggregate. One flight carries the whole body, as Revit's export does on 832422, of two runs (three solids).

The flight's own sets are not written: its two property sets (on Snowdon both hold one property, `Reference`, the type's name) and `Qto_RampFlightBaseQuantities`. W7 (`psets_vs_ifc`) counts each of Revit's flights' `Pset_RampFlightCommon.Reference` as missing, as it did before this change: its lines are unchanged in the gate run against `main` ([46192270541](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46192270541)).

**Update 2026-11-29 (#2186):** the flight's two property sets now hold its type's name (#2191), and its `Qto_RampFlightBaseQuantities.Width` the ramp's width (#2192, RE-501). Its `NetVolume` is its body's volume where that body is a closed mesh, as on 18 of the 20 BIM4LCA flights (RE-501 §6).

## 4. Measured

Rows set before the run: the number of flights under each ramp equals Revit's (one under each container, none under the five plain ramps); every flight's GlobalId equals Revit's; the container has no body where Revit's has none, and the flight carries it; the railings' aggregation is unchanged; every other scorer line, and every export with no container ramp, is unchanged.

**Rows 1 to 4, read from rvt-rs's own exports** (Measure [46189289839](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46189289839), `keep_ifc`, at `bd882573`; each `IfcRamp`, its aggregate and its `IfcRampFlight` read as STEP text): the export writes 7 flights and leaves no container ramp out (its note: "7 ramp flights written ... 0 container ramps given none").

| Model | Container ramps: flight written, GlobalId and name Revit's | Plain ramps: no part, own body | The container's parts |
| --- | --- | --- | --- |
| BIM4LCA office | 1440596: yes | 1439414, 1440087, 1465824, 1465840 | the flight |
| BIM4LCA office, terrain | 1385462, 1385641, 1385926, 1386050, 1387294: yes | 1386524 | the flight |
| BIM4LCA housing | 1347699: yes | none | the flight and both railings |

Every container is written with no body and in its storey; every flight is `NOTDEFINED`, carries the body, and reaches the storey through its ramp, as in Revit's export. The housing ramp's two railings are its parts as before (RE-467), and no railing is added under the office's or terrain model's containers, which Revit's export gives none.

**Snowdon Towers Architectural** (Measure [46190242229](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46190242229), `keep_ifc`, at `28119e1f`), the one ramp of two runs and the four railings under the changed criterion: both flights are written with Revit's GlobalIds and names, both containers have no body, and each ramp's aggregate is its flight and the two railings Revit's export aggregates under it (832424 and 832428; 1501284 and 1501288). Revit's export associates a material with each Snowdon flight; rvt-rs writes none, as the ramp has none to move.

**Row 5** (Measure [46192270541](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46192270541) against `main` at `8381bbc6`, 120 exports: the BIM4LCA files, puzzbobb's Revit 2025 models, Autodesk's sample projects, the held-out files and Measure's other public models): 107 exports are identical, and the 13 that differ are those holding a container ramp, the twelve BIM4LCA files and Snowdon Towers Architectural; no held-out file moves and `same-project gates` pass. The moved lines are one entity more per flight in `class_sets`, `element_materials`, `mcp_answers` and `predefined_types` (each flight `NOTDEFINED`, as Revit's), each flight's Name and `ObjectType` equal to Revit's in `names`, and the flights listed in `saved_meshes` where the containers were; `psets_vs_ifc` does not move. "A different storey from Revit's" rises by one per flight (3 to 4 on each housing file, 6 to 11 on both office terrain files): each container ramp there already sits on a different storey from Revit's, and its flight reaches its storey through it.

**The bodies.** Once the container had no body, `mesh_bodies_vs_ifc` read rvt-rs's housing ramp as its flight alone, where it reads Revit's container through its parts; it now reads a container `IfcRamp` through its parts on both exports. Then (Measure [46196518415](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46196518415)) the housing ramp's volume ratio is 1.0016 and the terrain model's five 1.0000, where they were 0.5109 and 0.5000: in the scorer's table the housing ramp goes from within 1 per cent of Revit's volume on none to on one, the terrain ramps from none to all five within 0.01 per cent, and the vertex columns do not move (the housing ramp within 0.01 ft and not 0.001 ft, four of the terrain ramps within 0.001 ft, terrain ramp 1386050 0.0008773 ft and 0.004776 ft each way, as before). The railing 1663091 enters the list of volume outliers in the ramp's place (ratio 1.0886, 13 shells each side). The ratio is near 1 because the scorer counts the flight the same way on both sides, through the container and on its own; the 0.5 before was the one side read that way, not a body Revit's export holds twice.

## 5. Reproduce

The probe and its scorer ship with this change, so once it is on `main` the scorers' `--ref` is `main` and the code is the commit measured:

```sh
# The ramps' runs beside Revit's export (section 2; Snowdon with -f samples=true -f sample_years="2024 2024" -f models=- in place of the nordic flags)
gh workflow run measure.yml --ref main -f ref=8381bbc6e3425041ee143f64a4cbe3aefe37041f -f base=none -f nordic=true -f models="nordic-housing-concrete-as-built nordic-office-as-built nordic-office-terrain-concrete" -f scorers=none -f probe=probe_2007_ramp_symbols -f probe_scorer=ramp_export_shape
# rvt-rs's own ramps and flights (section 4): keep the exports and read each IfcRamp, its aggregate and its IfcRampFlight
gh workflow run measure.yml --ref main -f ref=8381bbc6e3425041ee143f64a4cbe3aefe37041f -f base=none -f nordic=true -f models="nordic-housing-concrete-as-built nordic-office-as-built nordic-office-terrain-concrete" -f keep_ifc=true
# every model against main (row 5)
gh workflow run measure.yml --ref main -f ref=8381bbc6e3425041ee143f64a4cbe3aefe37041f -f base=main -f nordic=true -f r2025=true -f samples=true -f holdout=true
```
