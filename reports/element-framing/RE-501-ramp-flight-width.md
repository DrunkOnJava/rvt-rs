# RE-501: A ramp's width is its own parameter -1007204, which Revit's export writes as its flight's `Qto_RampFlightBaseQuantities.Width`

**Date:** 2026-11-29
**Issues:** #2186 (RE-499, #2007).
**Artefacts:**
- The BIM4LCA office, its terrain model and the housing files (VTT, CC BY-SA 4.0; Revit 2024), each with Revit's own IFC4 export, on Measure. Revit's export of the concrete housing on terrain, `ARK_NordicLCA_Housing_Terrain-Concrete_BuildingPermit_Revit.ifc`, sha256 `c3946ee408ae0d598c44581f2b3e3c9d963d9611fb10dd141a411c1138073be6` (the row of `research/bim4lca-models.tsv`), was also read as text.
- Autodesk's Snowdon Towers Architectural 2024 sample, whose local Revit IFC4 export (`_corpus_candidates/snowdon/`) holds no `IfcElementQuantity` at all.

**Status:** positive on the one flight whose Revit value was read directly, and on every flight W7's quantity census scores (figures in §3). `NetVolume` (§6): equal on 18 of the 20 flights, none different; the 2 others get none. Snowdon's two flights are written but cannot be measured.

## 1. What Revit's export writes

On the concrete housing on terrain, Revit's export gives its one `IfcRampFlight` (#1860 in the file) a `Qto_RampFlightBaseQuantities` holding `Width` 1,000 mm and `NetVolume` 4.9536 m³. RE-499 lists the BIM4LCA container ramps: 7 in 3 projects, one flight each. Across the 12 BIM4LCA models that is 20 flights, the count W7's quantity census scores, and Revit's export gives each one this set.

`revit-ifc` (CLEANROOM.md source 5; read and cited, no code copied), `RampExporter.CreateQuantitySetRampFlight`, takes `Width` from the parameter its base-quantity parameter mapping names (`ExporterCacheManager.ParameterMappingTemplate`), else from an `IfcRampFlight.IfcQtyWidth` parameter. Which parameter the default mapping names is not in revit-ifc's source. It takes `NetVolume` from a mapped parameter, else from the flight body's solid volume.

## 2. Where a ramp holds its width

Every `Ramp` record holds a `ParamValueSetDouble` of built-in parameter values (`m_paramSet`: `m_paramId`, `m_value`). The ramp of the concrete housing on terrain, 1354425, holds 3.280839895 ft there under -1007204: 1,000 mm, the `Width` of §1. No other value the probe printed for its record equals it; the probe cuts each field at 400 characters.

`probe_1988_ramp_records` at `ee14d94a` read every ramp of the 12 BIM4LCA models and Snowdon (Measure runs [46295795623](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46295795623) and [46297230548](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46297230548)). -1007204 holds:
- 1,000 mm on 34 ramps;
- 1,500 mm on the housing's ramp 1347699, in its four as-built and permit models;
- 914.4 mm (3 ft) on Snowdon's 832422 and 1501264.

The values differ across ramps, so a match with Revit tells this parameter from any other 1,000 mm value.

## 3. Measured

The export writes each container ramp's -1007204 as its flight's `Qto_RampFlightBaseQuantities.Width`. The value travels on the model, `IfcModel::ramp_flight_widths`, and `ramp_flights::attach` writes it, so an export that does not run that pass writes no flight quantity at all.

Measure [46297507317](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46297507317), at `f41cda97` against `main` (`ee14d94a`), with `nordic`, `r2025`, `samples` and `holdout`:

- **Exports that moved: 13 of 120.** These are the 12 BIM4LCA models and Snowdon Towers Architectural, the models holding a container ramp, as in RE-499. Every other export is byte-identical.
- **W7's quantity census (`qtos_vs_ifc`): `Qto_RampFlightBaseQuantities.Width` equal on 20 of 20 flights, 0 different, where all 20 were missing before.**
  - That is 1 flight on each housing and office model, and 5 on each office terrain model.
  - The four housing flights at 1,500 mm (concrete and timber, as built and at permit) are among them, so the match is not only a 1,000 mm value. That evidence is one ramp, 1347699, in four saves of one project.
  - The flights carry their ramp's Tag, so the census scores them on a key that ramp and flight share, against the object Revit's export holds there.
  - The census cannot tell which entity holds the set, so it was read in rvt-rs's own IFC of the concrete housing on terrain (Measure [46303379188](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46303379188), `keep_ifc`, at `d2d47991`). Its `IfcRampFlight` #5937 holds `Qto_RampFlightBaseQuantities` with `Width` 1.0 m, and its `IfcRamp` #5917 holds no quantity set, as in Revit's export.
  - The scorer diff holds only these 24 lines: no other value of any census moved.
- **Held-out models:** 18 of 18 exports are byte-identical to `main`'s, so none of them holds a container ramp this change reaches. They show it changes nothing else there, not that it is right on a held-out ramp.
- **`same-project gates`:** pass on `f41cda97`.
- **Snowdon:** its two flights now carry 914.4 mm. Its Revit export writes no quantities, so this is written, not measured.

## 4. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=ee14d94a -f base=none -f nordic=true -f samples=true \
  -f probe=probe_1988_ramp_records -f probe_scorer=- -f scorers=none \
  -f models="nordic-housing-concrete-as-built nordic-housing-concrete-permit nordic-housing-terrain-concrete nordic-housing-terrain-timber nordic-housing-timber-as-built nordic-housing-timber-permit nordic-office-as-built nordic-office-permit nordic-office-terrain-concrete nordic-office-terrain-timber nordic-office-timber-as-built nordic-office-timber-permit sample-2024-snowdon_towers_sample_architectural"
gh workflow run measure.yml --ref main -f ref=f41cda97 -f base=main -f nordic=true -f r2025=true -f samples=true -f holdout=true
gh workflow run measure.yml --ref main -f ref=60ceb377 -f base=main -f nordic=true -f r2025=true -f samples=true -f holdout=true
gh workflow run measure.yml --ref main -f ref=ee0e2b88 -f base=none -f nordic=true -f keep_ifc=true -f scorers=none -f models="nordic-*"
```

## 5. Not covered

- The flight's `NetVolume` where its body is not a closed mesh (§6).
- Snowdon's flight widths cannot be scored, since its Revit export writes no quantities.
- A ramp of another release is not read (Revit 2024 only, as RE-499).
- No held-out model holds a container ramp (RE-499).

## 6. `NetVolume` (#2186, #2194)

revit-ifc takes the flight's `NetVolume` from a mapped parameter, else from the volume of the flight's solid (§1). rvt-rs writes the volume of the body it writes for the flight, where that body is a closed mesh (`ramp_flights::body_volume`, through `mesh_volume::closed_mesh_volume`, which welds vertices by position).

**The bodies.** In rvt-rs's own exports of the 12 BIM4LCA models (Measure [46306708353](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46306708353), `keep_ifc`, at `ee0e2b88`), every one of the 20 flights is an `IfcTriangulatedFaceSet`. No flight is an extrusion or a compound, so no rule for those bodies is measured, and they get no `NetVolume`.

**The flight that does not close.** Of the 20 flights, 18 close: they are solids of 8 to 12 triangles. The flight tagged 1386050, on both office terrain models, is a mesh of 11,684 triangles with 1,392 edges used once and 138 used more than twice. Its surfaces are Revit's own saved graphics, meshed by rvt-rs; Revit's vertices lie within 0.0008773 ft of that body, and its own vertices within 0.004776 ft of Revit's ([Measure 46373331318](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46373331318), `mesh_bodies_vs_ifc` on RE-492's commit `69ac3a26`, every vertex tested; RE-492's 0.00088 ft both ways came from a sample of at most 400 vertices). Revit's export is a different tessellation. RE-492 read it as 1,028 triangles written twice; `tools/re/ramp_flight_volumes_vs_ifc.py` (Measure [46368298721](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46368298721), on `ff93e7a9`) meshes it through IfcOpenShell as 1,028 triangles with no edge used once, whose signed volume, 82.5743, is Revit's `NetVolume` of 82.5745. The two readings of how often the file writes each triangle are not reconciled. (Corrected 2026-11-30: this paragraph called rvt-rs's mesh Revit's own body.) Revit's export writes a `NetVolume` for it, from the solid revit-ifc builds (§1). IfcOpenShell meshes rvt-rs's export of this flight (unchanged from `main`) as 11,400 triangles. On that mesh, a replay of the check tried in #2208 (`03cb1c0c`, since removed) finds no directed edge used twice and 1,360 open edges, none covered end to end by an opposite open edge within 1e-6 ft (`tools/re/ramp_flight_volumes_vs_ifc.py`, concrete terrain model, [Measure 46374963065](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46374963065)). On rvt-rs's own mesh, the one the exporter tests, with the check's own 1e-6 ft weld (`probe_2186_flight_crack_checks`, [Measure 46382149377](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46382149377)), the flight holds 11,684 triangles. 22 of them are degenerate, no directed edge is used twice, and 1,388 edges are open. At the check's 1e-6 ft, 9 open edges are uncovered. At 1e-5 ft, the only uncovered ones are the 28 open edges no longer than that, which the check refuses outright. The 138 edges used more than twice above were counted at `ee0e2b88` with a weld that was not recorded; this mesh does not reproduce them. In that reading, open edges stay uncovered at wider tolerances too: 1,321 at 1e-5 ft, 33 at 1e-4 ft, 5 at 1e-3 ft and none at 1e-2 ft ([Measure 46376267033](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46376267033)). That is a reading of the written file: IfcOpenShell meshes it as 11,400 triangles where rvt-rs's own mesh holds 11,684 (which step drops the difference is not read), and the writer rounds every coordinate to 0.000001 m. Read before anything is written, with `probe_2098_face_cracks` at a 0.00001 ft threshold (`da6abc6c`, kept as `refs/archive/2026-11-30/research-2186-flight-face-pairs`; [Measure 46380352728](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46380352728)), the body's 1,456 boundary vertices all lie within 0.000001 ft of another face and none past 0.00001 ft, the bound under which the mesher joins two ends of a trim loop (`LOOP_JOIN_BOUNDS`, #2085). The probe measures how far each boundary vertex lies from another face, and the replay whether open edges cover each other, on different meshes, so the two figures are different checks. (Corrected 2026-11-30: an earlier version of this paragraph took the file's 0.001 to 0.01 ft for gaps in the body.) With its tolerance at the mesher's 0.00001 ft join bound, that check still refuses it on those 28 edges ([Measure 46381466145](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46381466145)). So #2212 replaces the check with a bound on what the openings can cost. The open edges are traced into loops in a fixed order, each loop is closed by a patch of its smallest ears, and the volume is written only when the patches' area times the farthest vertex's distance from the centroid, over three, is within 1e-5 of the volume, the quantity census's own equality. On this flight the 36 loops give a bound of 1.75e-13 of the volume, against a floor no patch can beat of 9.0e-14, so it carries `NetVolume` ([Measure 46387493344](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46387493344), `probe_2186_flight_crack_checks`). In [Measure 46387497297](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46387497297) it is equal to Revit's on both office terrain files, so `NetVolume` is equal on all 20 flights. The two terrain exports are the only ones that move, and the held-out exports are unchanged. (Updated 2026-11-30: this paragraph said no volume was written.)

**Measured.** Measure [46306336295](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46306336295), at `ee0e2b88` against `main` (`247e1fc0`), with `nordic`, `r2025`, `samples` and `holdout`:

- **W7's quantity census: `Qto_RampFlightBaseQuantities.NetVolume` equal on 18 of 20 flights, 0 different, 2 missing**, where all 20 were missing. The two missing are flight 1386050 on the two office terrain models, above.
- **Exports that moved: 13 of 120**, the 12 BIM4LCA models and Snowdon Towers Architectural; `diagnostics.json` is identical on all 102. The scorer diff holds only the 24 `NetVolume` lines.
- **Held-out models:** no held-out export moved.
- **`same-project gates`:** pass on `ee0e2b88`.
- **Snowdon:** its flights' volumes are written, not measured: its Revit export writes no quantities.

`ee0e2b88` still held the extrusion and compound arms. `60ceb377` takes them out, and Measure [46308324983](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46308324983) measures it: all 120 exports are byte-identical to `ee0e2b88`'s (`ifc.sha256`), so no body on any measured model reached the arms taken out, and the `same-project gates` pass on `60ceb377`.

