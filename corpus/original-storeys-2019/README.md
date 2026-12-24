# Original Revit 2019 storey IFC_GUID baseline and override fixtures

Original fixtures for [rvt-rs issue #1984](https://github.com/DrunkOnJava/rvt-rs/issues/1984), **“Stored storey GlobalIds on Revit 2015 to 2023 rest on one file (RE-220)”**. They were built from scratch for this contribution. No Autodesk sample project, sample family, title block, linked model, or earlier stock-sample fixture was copied or reused.

The initial feasibility observation was posted in [#1984 (comment 8018006775)](https://github.com/DrunkOnJava/rvt-rs/issues/1984#issuecomment-8018006775). The repository owner approved this revised **two-file** design in [#1984 (comment 8019436136)](https://github.com/DrunkOnJava/rvt-rs/issues/1984#issuecomment-8019436136) on 2026-12-24: one saved baseline with no stored Level ids, and one saved after `StoreIFCGUID` with the `IFC_GUID` of one Level changed by hand to another valid id, each with an IFC4 export made after its last save.

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each file.
- **Revit:** Autodesk Revit 2019, build `20180216_1515(x64)` (`VersionName` Autodesk Revit 2019, `SubVersionNumber` 2019.0), English (GB) UI session. IFC exporter: `20180216_1515(x64) - Exporter 19.0.0.405 - Default UI`. The Revit user name was `WallanceLee`.
- **Project:** created with `Application.NewProjectDocument(UnitSystem.Metric)`, with no project template argument and no existing RVT opened. The new document supplied the stock `Level 1` at 0 ft and Revit's stock system wall types `Wall 1`, `Curtain Wall 1`, and `Stacked Wall 1`. Five further levels and six walls were then created through the public API; only `Wall 1` was placed. No Autodesk content was loaded.
- **No sample data:** the project has no imported CAD, images, materials, families, family instances, rooms, floors, ceilings, doors, windows, openings, or linked models. It is a minimal storey-and-wall scaffold, not an architectural model.
- **Saves and exports:** both RVTs and the three IFCs were written by Revit 2019 in isolated processes on 2026-12-24. The `.ifc` files are Revit's own IFC4 exports. The RVTs are as saved by Revit apart from the disclosed distribution-only path scrub and slack zeroing below.

## What these files are for

Issue #1984 connects the IFC GlobalIds Revit emits for Levels with the `IFC_GUID` built-in parameter that an IFC export with `StoreIFCGUID = true` leaves on each Level in the RVT. This pair of states comes from one small original project, so a reader can see both that the baseline RVT stores no Level GlobalIds at all and that a stored Level value can be changed to something other than the exporter-derived value and then survives into a later IFC4 export.

1. **`storeys-2019-baseline.rvt`** — saved before any IFC export. It has six levels and six walls, and its six Levels have no bound `IFC_GUID` parameter (`LookupParameter` returns no parameter). rvt-rs recovers the six Level records but finds **zero** stored Level GUIDs (and no stored project, site, or building GUIDs).
2. **`storeys-2019-baseline-ifc4.ifc`** — a plain IFC4 export made immediately after reopening that saved baseline (`IFCVersion.IFC4`, defaults otherwise, no `StoreIFCGUID` option, no `FilterViewId`). It already contains six `IFCBUILDINGSTOREY` entities and six `IFCWALL` entities with valid GlobalIds. Exporting it left the document unmodified (`IsModified = false`). These six storey ids are made by the exporter, from the project's GUID and each Level's ElementId; the baseline RVT itself still has no stored Level `IFC_GUID` values.
3. **`storeys-2019-override.rvt`** — the same original project after reopening the baseline and exporting IFC4 with `AddOption("StoreIFCGUID", "true")`. That export populated all six Levels' `IFC_GUID` built-in parameters (the intermediate IFC is not distributed). While the document was still open, the `IFC_GUID` of **`EXP1984_B_Mezz` (Level ElementId 2447)** was overwritten through the Revit API with the different valid GlobalId **`2wfXM31ULHoxk1wyJDb8nL`**, and the document was saved. A fresh Revit 2019 process reopened the save and read back all six stored values, with ElementId 2447 equal to the override. rvt-rs finds six stored Level GUIDs plus the stored project, site, and building GUIDs; ElementId 2447 is reported as `2wfXM31ULHoxk1wyJDb8nL`, while the other five match the baseline IFC4 storeys.
4. **`storeys-2019-override-ifc4.ifc`** — a fresh IFC4 export made after reopening that final save in the fresh Revit process. That process had environment variable `Assign2009GUIDToBuildingStoriesOnIFCExport=1` set, which makes the 2019 exporter honor stored `IFC_GUID` values instead of making each storey's id anew from the project's GUID and the Level's ElementId. The IFC export used remaining API defaults (`IFCVersion.IFC4`, no `StoreIFCGUID` option, no `FilterViewId`) and left the document unmodified (`IsModified = false`). Its `IFCBUILDINGSTOREY` for `EXP1984_B_Mezz` carries **`2wfXM31ULHoxk1wyJDb8nL`**; the other five storey ids and the project, site, and building GlobalIds match the baseline IFC4.
5. **`storeys-2019-override-default-ifc4.ifc`** — a further IFC4 export of the same override RVT, made in a separate fresh Revit 2019 process in which `Assign2009GUIDToBuildingStoriesOnIFCExport` was **unset**. It used `new IFCExportOptions { FileVersion = IFCVersion.IFC4 }` with API defaults only: no `StoreIFCGUID`, no `AllowGUIDParameterOverride`, no other option override, and no `FilterViewId`. The export returned success and left the reopened document unmodified (`IsModified = false`). Its six-storey map is identical to the post-save override IFC4: `EXP1984_B_Mezz` still carries **`2wfXM31ULHoxk1wyJDb8nL`**, and the other five storey ids, the project/site/building GlobalIds, and all 466 STEP entities by type match that file. This is the ordinary Revit 2019 default-export half the owner welcomed in [#2505 (comment 8020942811)](https://github.com/DrunkOnJava/rvt-rs/pull/2505#issuecomment-8020942811).

The override value was chosen by generating a UUIDv5 in the URL namespace for `https://github.com/DrunkOnJava/rvt-rs/issues/1984#stored-level-guid-override` (`baa61583-05e5-51cb-bb81-ebc4cd948c55`) and encoding it with Revit's own `GUIDUtil.ConvertToIFCGuid` algorithm. It is distinct from the other five storey ids and from every GlobalId in the baseline export. The 2019 API parameter is read-only: `Parameter.Set` and `Parameter.SetValueString` both returned `false` and left the old value, so the probe wrote the new value with `ExporterIFCUtils.AddValueString(level, new ElementId(BuiltInParameter.IFC_GUID), value)` inside a committed `Transaction`; the readback then returned the new value. This is an API hand-edit of a stored parameter, not a UI edit by a person.

The equality that matters is therefore direct: **the baseline RVT stores 0 Level GUIDs while its IFC4 has 6 exporter-derived storey GlobalIds; the override RVT stores 6 Level GUIDs, one of which is a different valid id that its post-save IFC4 also carries.** A reader that recomputes storey ids from the project GUID and Level ElementId would get the baseline's value for ElementId 2447, not the stored override, so reading the stored value is necessary for the override case.

### Environment note: Chinese IFC mapping on this machine

Owner requested that the mapping caveat be recorded here. These exports were made in an English (GB) UI session only after this local locale workaround; the original installed state is described in this note:

> Environment note: on this Revit 2019 the UI runs English while the installed `exportlayers-ifc-IAI.txt` mapping is Chinese, so initially *no* walls or storeys were exported (only project/site/building containers) even after `StoreIFCGUID` had written the six GUIDs into the RVT. Temporarily pointing the per-user `Revit.ini` `[Directories] ExportToClassIFC` at an English mapping file made walls and storeys export; this was a local locale/config workaround, restored afterwards, not a claim about normal installs.

The four original shipped files come from the English-mapped session, and the later fifth file (the default export) used the same restored-afterwards mapping workaround. Earlier probe exports made before this mapping fix, and the sample-file diagnostic used to investigate it, are not part of this folder. Exports made with an empty category mapping contain no walls or storeys (the exporter removes storeys with no related products), so they are not used as fixtures. The temporary mapping setting was restored byte-for-byte after this experiment.

## Files

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `storeys-2019-baseline.rvt` | 364544 | `6c82c468e7ab572bce1b95087cfc1f996f46868566231df208366254e698a781` |
| `storeys-2019-baseline-ifc4.ifc` | 32572 | `a8337285c7cb2434d3f1b049af8e39a051143532b0b1b26e8ccbfe734edbec2f` |
| `storeys-2019-override.rvt` | 364544 | `be088649d3dd29ec23d6f1811747b2279212824ec0d35a62f076424801bb4afb` |
| `storeys-2019-override-ifc4.ifc` | 32572 | `6cf26b4eaa6857e85df936f7af5445e707982a90342d9e9fddddccdd8211bd25` |
| `storeys-2019-override-default-ifc4.ifc` | 32572 | `7e115060eee21690cc8f246b361d84b940d09a42fec4ee31fc9babf3ee35b3be` |

The `.license.json` sidecars describe the distributed files with these SHA-256 values.

## Distribution-only changes

The raw saves contain a temporary local workspace directory in bookkeeping streams, and the raw IFCs contain a workstation name, the export path, and the local account name in the `IFCPERSON` entity. Those were removed before staging. The raw, undistributed files had these SHA-256 values:

| Raw save | Bytes | SHA-256 |
| --- | ---: | --- |
| `issue1984-baseline.rvt` | 364544 | `d9e2b6d653f5dfaebb6aef6b5066dca8517aca93ab52aec09b7e851cfb141e0d` |
| `issue1984-baseline-ifc4.ifc` | 33159 | `f99220e54a2772d8274b0520efc7039041f6885e0808fb44a3260bb1b9498bb9` |
| `issue1984-override.rvt` | 364544 | `f5ea7e2fcfefd225b94ab64e174be29fb72dd07947118edd95b16038ff95409f` |
| `issue1984-override-ifc4.ifc` | 33159 | `0afa28c99c68deb6fd0b0fa961672bbeee1ed5238c43ee2cf2bde81d20e2c498` |
| `followup-default-ifc4.ifc` | 33159 | `f5ca5852279d764e9d95a27f7ce80357ebf6b1cae65d78d4a9a9f9d39efc026b` |

### RVTs

The two distributed RVTs are **not byte-for-byte as saved**. Each is the same-size compound file with these changes only:

- In the `BasicFileInfo` stream, the full temporary source path of the saved document occurred twice as UTF-16LE. Each occurrence was replaced by an equal-length placeholder directory (`[scrubbed-for-public-distribution]`, padded with hyphens) and the original raw file name. The placeholder is not a real save location. The baseline save had been written in the first experimental workspace directory; the override save was written in the second one; both prefixes were scrubbed.
- The embedded `ProjectInformation` stream is a small ZIP with one member. The member's stored name (local header and central directory) held the same workspace prefix plus `Revit{GUID}.project.xml`. Both occurrences were replaced with an equal-length `[scrubbed-public-export-workspace]` prefix. The member's XML payload bytes and SHA-256 are unchanged.
- Unused slack between the declared end of `ProjectInformation` and the start of `BasicFileInfo` was zeroed: 37 bytes in baseline (0 were nonzero) and 45 in override (0 nonzero). The other stream bytes, all declared stream lengths, and the file size are unchanged. Both embedded ZIPs still pass `testzip()` and both streams read back through `olefile`.

The local raw saves are preserved outside the repository, but they are not distributable as-is. After this scrub the staged RVTs were checked with the rvt-rs harness below and with OLE/ZIP integrity tests; **they were not reopened in Revit after the scrub**.

### IFCs

The three `.ifc` text files are the raw exports with these changes only:

- CRLF line endings stored as LF (raw CRLF line count: 496 in each; raw lone-CR count: 0).
- The STEP header comment values `Host` and `Database` replaced with `[scrubbed for public distribution]`.
- In `#36= IFCPERSON($,'','<local account>',$,$,$,$,$);` the third argument was replaced with the public author name `'WallanceLee'`. No other entity attribute was edited. STEP entity-type counts are identical before and after (466 entities in each IFC).

Each distributed IFC is the raw export with only the listed scrub: no schema, geometry, property-set, GlobalId, level, wall, or relationship value is changed by the distribution edit. In the raw override export the storey GUID was already `2wfXM31ULHoxk1wyJDb8nL`. When comparing the baseline export to the override export, the two are separate Revit exports: apart from the changed 2447 storey id, most session-generated property-set, relationship, and timestamp values differ as expected; the six storey names/elevations and the project/site/building GlobalIds are the same. No full EXPRESS schema validator was run on these files (see limitations).

`storeys-2019-override-default-ifc4.ifc` is the raw `followup-default-ifc4.ifc` (33159 bytes, SHA-256 `f5ca5852279d764e9d95a27f7ce80357ebf6b1cae65d78d4a9a9f9d39efc026b`) with the same three edits: its 496 CRLF endings stored as LF (raw lone-CR count 0), the same two STEP header fields replaced by `[scrubbed for public distribution]`, and `IFCPERSON`'s third argument replaced with `'WallanceLee'`. It is 32572 bytes (SHA-256 `7e115060eee21690cc8f246b361d84b940d09a42fec4ee31fc9babf3ee35b3be`). Un-applying those edits reproduces the LF-normalized raw byte-for-byte; the STEP entity-type counts (466 entities) and the six-storey GUID map are identical before and after, and no other byte was changed.

## Export settings and session

- **Process 1 (baseline → store → override):** Revit 2019 build `20180216_1515(x64)`, English (GB) UI. It reopened a saved baseline with `UIApplication.OpenAndActivateDocument`; active view was Revit's own `Level 1` engineering plan (id 1611). The baseline IFC4 was exported from that reopened document in a committed `Transaction`: `new IFCExportOptions { FileVersion = IFCVersion.IFC4 }`, defaults otherwise, no `StoreIFCGUID`, no `FilterViewId`. After that export the document was still unmodified (`isModified=False`), and its Levels had no `IFC_GUID` parameter. Next, the probe exported again with `IFCVersion.IFC4` and `AddOption("StoreIFCGUID", "true")` (intermediate IFC, **not distributed**); that export marked the document modified and populated the six Level `IFC_GUID` values. The probe then changed `EXP1984_B_Mezz` (id 2447) as described above in a committed Transaction, verified the in-memory values, and saved with `SaveAs` (`OverwriteExistingFile = true`, `Compact = true`) to `issue1984-override.rvt` (`isModified=False` afterwards). It did not save the baseline again after its IFC4 export.
- **Process 2 (post-save override IFC4):** a fresh Revit 2019 process started with environment variable `Assign2009GUIDToBuildingStoriesOnIFCExport=1`. It opened `issue1984-override.rvt` with `UIApplication.OpenAndActivateDocument`; active view was again `Level 1` engineering plan id 1611. It read back all six Level `IFC_GUID` values (id 2447 = `2wfXM31ULHoxk1wyJDb8nL`) and exported `new IFCExportOptions { FileVersion = IFCVersion.IFC4 }` with defaults otherwise, no `StoreIFCGUID` option, and no `FilterViewId`. The export returned success and left `isModified=False`. The baseline IFC4 was exported without that variable, and with it set this post-save export reads each stored `IFC_GUID`. The follow-up default export below, made with the variable unset, also used the stored values on this build.
- The intermediate post-store IFC4 used to populate the RVT and a second intermediate default IFC4 from the exploratory run are validation-only and not in this folder. The four original shipped files were produced in the two processes above; the fifth file (the follow-up default export) was produced in Process 3 below. No IFC2x3 file is part of this two-RVT fixture.
- **Process 3 (follow-up default override IFC4):** a separate fresh Revit 2019 process, same build `20180216_1515(x64)` (19.0.0.405), started with `Assign2009GUIDToBuildingStoriesOnIFCExport` explicitly read as unset inside the managed Revit process that performed the export. It opened a byte-identical copy of the shipped `storeys-2019-override.rvt` (364544 bytes, SHA-256 `be088649d3dd29ec23d6f1811747b2279212824ec0d35a62f076424801bb4afb`) and did not save it. The export call was `Document.Export(dir, stem, new IFCExportOptions { FileVersion = IFCVersion.IFC4 })`, with `StoreIFCGUID`, `AllowGUIDParameterOverride`, view/filter options, and environment overrides all absent. It returned success; the reopened document was `isModified=False` before and after, and the input RVT copy retained its SHA-256. For IFC category mapping only, the per-user `Revit.ini` `[Directories] ExportToClassIFC` was temporarily pointed at the English mapping file (the same locale workaround as above) and restored afterwards. The raw output is `followup-default-ifc4.ifc` (33159 bytes, SHA-256 `f5ca5852279d764e9d95a27f7ce80357ebf6b1cae65d78d4a9a9f9d39efc026b`), distributed as `storeys-2019-override-default-ifc4.ifc`.
- No `ExportBaseQuantities` or common-property-set options were set. Both `SaveAs` operations used `Compact = true` and `OverwriteExistingFile = true`. The probe logs recorded `PHASE1_DONE_OK` and `PHASE2_DONE_OK`.

### Load-bearing Revit 2019 API details

- The Level parameter is `BuiltInParameter.IFC_GUID`, a read-only string parameter once present. Its value was read with `Parameter.AsString()`/`AsValueString()`, and written with `ExporterIFCUtils.AddValueString(Element, ElementId, string)` from `RevitAPIIFC.dll`. `Parameter.Set` and `Parameter.SetValueString` both returned `false` and did not change the value.
- The post-save override export (Process 2) ran with `Assign2009GUIDToBuildingStoriesOnIFCExport=1`; the probe logged `ENV Assign2009GUIDToBuildingStoriesOnIFCExport=1` and the exported override value confirms the stored parameter was read. In the Process 3 follow-up default export the probe logged `ENV Assign2009GUIDToBuildingStoriesOnIFCExport=<unset>` and the output still carried the same stored value. Thus, on this Revit 2019 build, the variable was not required for a default export of this override RVT to emit the stored `IFC_GUID`.
- The uncompressed RVT bytes are not a simple text field for these ids; the shipped assertion is made by the rvt-rs `stored_global_ids` reader and by parsing Revit's IFC output, not by a byte-offset claim.

## Project contents

### Levels

Revit's stock level is id 1610; the other five were created with `Level.Create(doc, elevation)`. Elevations in the table are the Revit values in feet (also stored in the project in internal units) and Revit's own mm values printed into the IFC `IFCBUILDINGSTOREY.Elevation` attribute.

| Revit ElementId | Name | Elevation (ft) | IFC elevation (mm) | `IFC_GUID` in baseline RVT | baseline IFC4 storey | `IFC_GUID` in override RVT | override IFC4 storey |
| ---: | --- | ---: | ---: | --- | --- | --- | --- |
| 1610 | `Level 1` | 0 | 0 | absent | `3YDa1m00vD8eMKKdGdyeBQ` | `3YDa1m00vD8eMKKdGdyeBQ` | `3YDa1m00vD8eMKKdGdyeBQ` |
| 2446 | `EXP1984_A_Ground` | 1.25 | 381 | absent | `3YDa1m00vD8eMKKdGdyeqU` | `3YDa1m00vD8eMKKdGdyeqU` | `3YDa1m00vD8eMKKdGdyeqU` |
| 2447 | `EXP1984_B_Mezz` | 11.25 | 3429 | absent | `3YDa1m00vD8eMKKdGdyeqV` | **`2wfXM31ULHoxk1wyJDb8nL`** | **`2wfXM31ULHoxk1wyJDb8nL`** |
| 2448 | `EXP1984_C_Terrace` | 21.25 | 6477 | absent | `3YDa1m00vD8eMKKdGdyeq0` | `3YDa1m00vD8eMKKdGdyeq0` | `3YDa1m00vD8eMKKdGdyeq0` |
| 2449 | `EXP1984_D_Loft` | 31.25 | 9525 | absent | `3YDa1m00vD8eMKKdGdyeq1` | `3YDa1m00vD8eMKKdGdyeq1` | `3YDa1m00vD8eMKKdGdyeq1` |
| 2450 | `EXP1984_E_Roof` | 41.25 | 12573 | absent | `3YDa1m00vD8eMKKdGdyeq2` | `3YDa1m00vD8eMKKdGdyeq2` | `3YDa1m00vD8eMKKdGdyeq2` |

An absent value means `Level.LookupParameter("IFC_GUID")` returned null (not a parameter with an empty value). The baseline values were read after saving and reopening the baseline; its IFC4 export did not create parameters. The override values were read from the reopened override RVT in the fresh process and are byte-for-byte the strings parsed from that IFC4's `IFCBUILDINGSTOREY` entities. Project, site, and building identities:

| Entity | GlobalId |
| --- | --- |
| `IFCPROJECT` | `3YDa1m00vD8eMKKdJO3NjW` |
| `IFCSITE` | `3YDa1m00vD8eMKKdJO3NjY` |
| `IFCBUILDING` | `3YDa1m00vD8eMKKdJO3NjX` |

These three values appear in all three IFC4s, are reported by rvt-rs as stored project, site, and building values only in the override RVT, and are absent from the baseline RVT.

### Walls and view

Six walls were created by `Wall.Create(doc, Line.CreateBound(a, b), level.Id, false)`, one on each level. Each uses the stock `Wall 1` type (type id 1641), has base offset 0, unconnected height 13.123359580052492 ft (4000 mm), y = 0, and endpoints in feet:

| Wall ElementId | Level id | Start (x, y) ft | End (x, y) ft |
| ---: | ---: | --- | --- |
| 2462 | 1610 | (0, 0) | (10, 0) |
| 2463 | 2446 | (2, 0) | (12, 0) |
| 2464 | 2447 | (4, 0) | (14, 0) |
| 2465 | 2448 | (6, 0) | (16, 0) |
| 2466 | 2449 | (8, 0) | (18, 0) |
| 2467 | 2450 | (10, 0) | (20, 0) |

Read-only checks after reopening the baseline and the override save report `WALLCOUNT=6`, with wall ids 2462–2467 on levels 1610/2446–2450 and bounding boxes from y = -0.32808398950131235 to +0.32808398950131235 ft and z from level elevation to elevation + height. The probe also created an untemplated 3D view `EXP1984_3D` (id 2453); active view during both original shipped exports was the stock `Level 1` engineering plan (id 1611), not that 3D view. The follow-up default export passed no view option.

## IFC readback

All three distributed IFCs are self-contained Revit IFC4 exports (`FILE_SCHEMA(('IFC4'));`, description `ViewDefinition [CoordinationView_V2.0]`). Entity counts come from counting STEP instance lines by type; GlobalIds, names, and elevations come from parsing the relevant entities. Each has 466 STEP entities: one `IFCPROJECT`, one `IFCSITE`, one `IFCBUILDING`, three `IFCRELAGGREGATES`, six `IFCRELCONTAINEDINSPATIALSTRUCTURE`, six `IFCBUILDINGSTOREY`, six `IFCWALL`, one `IFCWALLTYPE`, and the shared units/geometric-context support entities. No `IFCSPACE` or `IFCOPENINGELEMENT` was produced.

| IFC | Schema | STEP entities | `IFCBUILDINGSTOREY` | `IFCWALL` | `IFCWALLTYPE` | `EXP1984_B_Mezz` GlobalId |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| `storeys-2019-baseline-ifc4.ifc` | `IFC4` | 466 | 6 | 6 | 1 | `3YDa1m00vD8eMKKdGdyeqV` |
| `storeys-2019-override-ifc4.ifc` | `IFC4` | 466 | 6 | 6 | 1 | **`2wfXM31ULHoxk1wyJDb8nL`** |
| `storeys-2019-override-default-ifc4.ifc` | `IFC4` | 466 | 6 | 6 | 1 | **`2wfXM31ULHoxk1wyJDb8nL`** |

All three IFCs contain the same six storey names and elevations listed above, and the same `IFCPROJECT`, `IFCSITE`, and `IFCBUILDING` GlobalIds. Comparing parsed storey rows, the six storey GlobalIds are identical except for ElementId 2447's storey (`3YDa1m00vD8eMKKdGdyeqV` → `2wfXM31ULHoxk1wyJDb8nL`); the other five rows are identical. Other session-generated property-set and relationship GlobalIds and export timestamps differ between the two original exports. The follow-up default export's six-storey map is identical to the post-save override IFC4's, and its entity-type counts match both earlier IFC4s.

## rvt-rs validation

A throwaway Rust harness (not included in this folder) was built against the current-main rvt-rs source snapshot containing `src/research/revit_global_ids.rs` and the v0.31-equivalent research API, with the `unstable-research` Cargo feature. It opened each RVT with `rvt::RevitFile::open`, recovered the partition level records, and called `stored_global_ids`. Its results on the distributed (scrubbed) files:

| RVT | `layout_release` | `levels_from_rvt` | stored project / site / building | `stored.levels_count` |
| --- | ---: | ---: | --- | ---: |
| `storeys-2019-baseline.rvt` | 2019 | 6 | none | 0 |
| `storeys-2019-override.rvt` | 2019 | 6 | all three present | 6 |

The six recovered level ElementIds are 1610, 2446, 2447, 2448, 2449, 2450 in both files. For the override RVT the stored level values are exactly the six `IFCBUILDINGSTOREY` GlobalIds in its paired IFC4, keyed 1610 → `3YDa1m00vD8eMKKdGdyeBQ`, 2446 → `3YDa1m00vD8eMKKdGdyeqU`, **2447 → `2wfXM31ULHoxk1wyJDb8nL`**, 2448 → `3YDa1m00vD8eMKKdGdyeq0`, 2449 → `3YDa1m00vD8eMKKdGdyeq1`, 2450 → `3YDa1m00vD8eMKKdGdyeq2`. The stored project/site/building values are `3YDa1m00vD8eMKKdJO3NjW`, `3YDa1m00vD8eMKKdJO3NjY`, and `3YDa1m00vD8eMKKdJO3NjX`, matching all three IFC4s. The baseline RVT has no stored project/site/building or level GUIDs at all, while its IFC4 has six storey ids and the three container ids. Thus the fixture's intended assertions are direct: **0 stored Level GUIDs in the baseline RVT; 6 stored Level GUIDs in the override RVT and 6 of 6 equal to its post-save IFC4, including the manually overridden 2447 value; the baseline IFC4 still carries six exporter-derived storey ids though its RVT stores none.**

The earlier feasibility harness on raw runs and the re-run on these distributed copies gave the same counts; small human-readable dumps are kept with the experiment notes, not committed here. The rvt-rs function is research code and no new public CLI or test harness is added by this folder.

## Verification performed

- **Revit API readback:** the probe opened the baseline copy, checked all six Levels (parameter absent), exported the baseline IFC4, then exported with `StoreIFCGUID=true`; afterwards it read all six Level `IFC_GUID` values. It confirmed `Parameter.Set` and `Parameter.SetValueString` returned false and did not change the target value, and that `ExporterIFCUtils.AddValueString` succeeded in a committed Transaction; `POST_OVERRIDE_IN_MEMORY` showed id 2447 = `2wfXM31ULHoxk1wyJDb8nL`. It saved `issue1984-override.rvt` and reported the saved value. A fresh Revit process reopened that file (`REOPEN_FINAL LEVELS count=6`), confirmed id 2447 still carried `2wfXM31ULHoxk1wyJDb8nL` and the other five were unchanged, exported the final IFC4 (`EXPORT_FINAL_IFC4 ok=True ... isModified=False`), read the values back after export, and reported `PHASE2_DONE_OK`. Export calls returned success and transaction commit status was recorded.
- **IFC parse:** targeted STEP parsing extracted the six storey names, GUIDs, and elevations and the project/site/building GUIDs from all three IFCs. The baseline IFC4 has the five unchanged ids plus `...eqV` for 2447; both the post-save override IFC4 and the follow-up default IFC4 have the five unchanged ids plus `2wfXM31ULHoxk1wyJDb8nL` for 2447. All three have 466 STEP entities, six `IFCBUILDINGSTOREY`, and six `IFCWALL`. Entity-type counts were computed before and after the IFC scrub and are unchanged for each file.
- **RVT hygiene and integrity:** after the path scrub and slack zeroing, `olefile` read both the 731/851-byte `ProjectInformation` ZIP and the 2227-byte `BasicFileInfo` stream from each staged RVT; every embedded ZIP passed `testzip()`. Streams other than `BasicFileInfo` and `ProjectInformation` are unchanged in the staging script's byte comparison. A byte scan (ASCII and UTF-16LE) found no local account name, workstation name, temporary workspace token, or probe-run path remaining in the five distributed data files. The raw hashes are published above for audit.
- **What was not tested:** no Revit reopen after the RVT scrub, no full IFC EXPRESS schema validator run, and no test in the rvt-rs repository was added or executed beyond the throwaway harness.

## Known limitations

- These files cover only Revit 2019 build `20180216_1515(x64)` in an English (GB) UI session on Windows. They make no direct claim about Revit 2015–2018 or 2020–2023; those releases need their own original saves. (The issue's title concerns that range; this is one release's evidence.)
- It is one project and one provenance session per state. A storey's GlobalId is made from the project's own GUID and the Level's ElementId, so every export of this project has the same ones, but re-creating the project from scratch will not reproduce the baseline strings. The override string is deterministic, but the other five storey ids and the container ids in these files are the values observed in this run. There are no replicate runs or second operator in this fixture.
- The six walls are only scaffolding to make Revit emit walls and storeys; they are parallel, offset 2 ft in plan, share the stock `Wall 1` type, and are not joined or cut. Revit raised six `Highlighted walls overlap. One of them may be ignored when Revit finds room boundaries. Use Cut Geometry to embed one wall within the other.` warnings when the wall transaction committed; the probe's failure handler suppressed/dismissed them and the transaction committed with six walls and no errors. This is a minimal test model, not a claim about typical architecture. No rooms, floors, roofs, doors, windows, families, or materials were created.
- The override RVT is a later state of the same project, not a byte-for-byte copy of the baseline with only one string changed: it carries six stored Level `IFC_GUID` values plus stored project/site/building GUIDs and its own save history. The baseline pair (baseline RVT + baseline IFC4) and override pair (override RVT + override IFC4) are each internally consistent; the intended fixture test should treat them as two separate files, not expect a two-file textual diff. The intermediate IFC that populated the six parameters is not shipped.
- The post-save override IFC4 was produced in a fresh Revit 2019 process with `Assign2009GUIDToBuildingStoriesOnIFCExport=1`. The follow-up default IFC4 was produced from the same override RVT in another fresh process of the same build with the variable unset, and it still carries the stored override. The earlier expectation that an unset variable would force ids made from the project's GUID and lose the override was not observed on this build. Do not generalize either setting to other Revit builds without measuring them. The baseline IFC4 was exported without the variable.
- The baseline and post-save override exports ran with the `Level 1` engineering plan active and no `FilterViewId`; the follow-up default export passed no view option. A probe-created `EXP1984_3D` (id 2453) exists but was not active for the original exports. All six walls and six storeys were nonetheless exported in all three shipped IFCs. Do not use this fixture to claim behavior for other active views, filter views, or linked models. On the local Revit 2019, an IFC category mapping had to be pointed at an English mapping file for walls/storeys to export at all; this is the Chinese mapping caveat recorded above and not a claim about normal English installs.
- The two RVT files are sanitized copies, not byte-for-byte as saved; their raw hashes and exact scrub are disclosed above. They were validated with rvt-rs after scrub but not reopened in Revit afterwards. If strict byte-for-byte provenance is required, the raw copies remain with the contributor and would need a new public-workspace save/export run instead of this scrub.
- The fixture is for `stored_global_ids` values and IFC GlobalId equality, including an overridden Level id. It does not assert any physical byte offset (such as the “roughly 58 bytes” in the initial hypothesis) or prove where inside the RVT the values are encoded; that is the research code's job. No test code, parser change, or CI manifest is included in this folder.
- No full IFC4 EXPRESS schema validation was run; only entity counts, targeted attribute extraction, and the rvt-rs harness. No check against a third-party IFC reader was done.
- The fifth file is one observation from a separate fresh Revit 2019 process on the same build and machine, using a not-saved copy of the distributed override RVT and the same local English-mapping workaround (restored afterwards). It does not establish the behavior of other Revit 2019 updates, other builds, or other releases; no Revit 2024 export was made for this follow-up.
