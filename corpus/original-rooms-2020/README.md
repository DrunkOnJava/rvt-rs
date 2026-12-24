# Original Revit 2020 L-shaped room outline fixture

Original fixture for [rvt-rs issue #1983](https://github.com/DrunkOnJava/rvt-rs/issues/1983), built from scratch for this contribution. It is a new Revit 2020 project with one concave, six-vertex room and one rectangular control room. Revit's own IFC4 export is included so rvt-rs's stored-solid room outlines can be compared with Revit's exported `IfcSpace` geometry.

No Autodesk sample project, sample family, linked model, earlier stock-sample fixture, or third-party project was opened, copied, or reused.

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each binary. The repository owner approved this contribution in [#1983 (comment 8025781048)](https://github.com/DrunkOnJava/rvt-rs/issues/1983#issuecomment-8025781048).
- **Revit:** Autodesk Revit 2020, `VersionBuild` `20190327_2315(x64)`, `VersionName` Autodesk Revit 2020, `SubVersionNumber` 2020.0. The IFC header records exporter `20190327_2315(x64) - Exporter 20.0.0.377 - Default UI`. The Revit application user name was `WallanceLee`.
- **Project:** the builder calls `Application.NewProjectDocument(UnitSystem.Metric)` with no template argument and opens no existing RVT. Revit creates an otherwise blank document (title `项目1`) with one default level (`标高 1`, id 1679, elevation 0) and its stock basic wall type (`墙 1`, id 1710, 200 mm thick). Those are the starting document and base type, not an Autodesk sample model. All six walls are independently placed by `Wall.Create` using that same unmodified basic wall type. The builder also sets the project-information fields and the two rooms' numbers and names; no family instance, group, linked file, or imported geometry is placed.
- **Saves and exports:** `Document.SaveAs` writes the RVT with `Compact = true`. The builder closes it, extracts `BasicFileInfo`, reopens the saved on-disk RVT with `Application.OpenDocumentFile`, reads the rooms and boundary segments back through the Revit API, and exports IFC4 from that reopened document with `Document.Export`.
- **Builder source:** [`builder/RvtRs1983RoomFixtureBuilder.csproj`](builder/RvtRs1983RoomFixtureBuilder.csproj) targets `net48`/x64 and references the installed Revit 2020 `RevitAPI.dll` and `RevitAPIUI.dll`. [`builder/App.cs`](builder/App.cs) is the `IExternalApplication` source actually run. A temporary Revit add-in manifest loaded that assembly; `App.OnStartup` reads an `outdir=` entry from a sibling `job.txt`, and its first `Idling` callback performs the build. It writes `build.log` and a `done.txt` completion marker. The manifest, job file, deployment scripts, raw run logs, and compiled DLL are not part of the corpus; the source and project are included for reproduction. The distributed `App.cs` has LF line endings; its original run copy used CRLF, with no source-text change.

## Files

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `rooms-lshape-2020.rvt` | 368640 | `5273fe08428e3ff6836768bae71ead06679181658c4521cfed03ee2b706635fd` |
| `rooms-lshape-2020.ifc` | 54059 | `47cc9ac69f265ef7a4f169950c0f103197fc8df79eadadddb8510f5f939148d9` |
| `builder/App.cs` | 18533 | `3124ff5e86eb03981792905599925f7590d34ed806f2e0a1c5dc5eb65f89f08e` |
| `builder/RvtRs1983RoomFixtureBuilder.csproj` | 975 | `439b459b7074469075680d152a2a1b00d4f590bdda0005a49fc32a825e3963be` |

The `.license.json` sidecars describe the two distributed binary files with the hashes above.

### Public-distribution changes

The raw files before distribution had these sizes and SHA-256 values:

| Raw file | Bytes | SHA-256 |
| --- | ---: | --- |
| `rooms-lshape-2020.rvt` as saved | 368640 | `1f89db3d57e978e6b94213d15d113c3fcde18995f7d704beb5e598ff13a8d73b` |
| `rooms-lshape-2020.ifc` as exported | 54868 | `686b8debf5cca5423dd88df2d07d0f8ad25181e67b8d2c07f91fa8a6ae3154b2` |

The distributed `.rvt` is the Revit-saved file with two equal-length, privacy-only string substitutions. `BasicFileInfo` contained the fixture's scratch save path twice (the leading path and Last Save Path); both directory prefixes were replaced with `[scrubbed-for-public-distribution]` padded to the same length, retaining the fixture filename. `ProjectInformation` is an embedded ZIP with one entry whose stored member path contained a Windows user profile name, a temporary export directory, and a random environment directory; both the local and central-directory copies of its directory prefix were replaced with `[scrubbed-public-export-workspace]` padded to the same length. The suffix and the member's XML bytes are unchanged. These substitutions change 214 bytes in total. All other ten CFB streams, all lengths and the outer file size are unchanged; the ZIP still passes its CRC check and the inner Revit project XML has the same SHA-256 (`d32b99963be9b757f64e53294643c8f9f81c87230f5901843eb13d14b82cfdec`) as before. No model, room, or wall data was edited. The raw RVT remains outside the repository.

The distributed `.ifc` is the raw Revit IFC4 export with CRLF line endings stored as LF following the repository's text-file convention, and the values of `Host` and `Database` in the STEP header comment replaced with `[scrubbed for public distribution]` to remove a workstation name and a temporary export path. The raw export has 753 CRLF lines; LF normalization gives SHA-256 `055550b53af14f2ae6dafbfb6b16b0613a15b26391aa1ffdb00ad3eb034db88d`. No entity, type, relationship, property set, quantity, geometry, product GlobalId, or other header field was changed: all 723 entity records are byte-identical to the LF-normalized raw export. The raw export remains outside the repository.

## Plan and room readback

All six walls use the stock basic wall type, are 200 mm thick and 3000 mm high, and have room bounding enabled on the instance. Their centerlines in mm are:

| Wall | Mark | Start | End |
| --- | --- | --- | --- |
| Outer-South | `R1983-Outer-South` | (0, 0) | (14000, 0) |
| Outer-East | `R1983-Outer-East` | (14000, 0) | (14000, 10000) |
| Outer-North | `R1983-Outer-North` | (14000, 10000) | (0, 10000) |
| Outer-West | `R1983-Outer-West` | (0, 10000) | (0, 0) |
| Interior-A | `R1983-Interior-A` | (5000, 0) | (5000, 6000) |
| Interior-B | `R1983-Interior-B` | (5000, 6000) | (14000, 6000) |

Thus Interior-A joins the south wall and Interior-B joins the east wall, partitioning the rectangle into a large L-shaped room and a smaller rectangular control. `doc.Regenerate()` is followed by `doc.Create.NewRoom(level, UV)` at (2500, 5000) mm for the L-shaped room and (9500, 3000) mm for the control. Their room numbers and names are set through the built-in room parameters.

The saved `.rvt` was reopened in Revit 2020 and both rooms were read back with `GetBoundarySegments` at `SpatialElementBoundaryLocation.Finish`:

| Room | Id | Number / name | IFC GlobalId | RVT area (ft²) | Loops / segments | Finished-face outline in mm, in order |
| --- | ---: | --- | --- | ---: | --- | --- |
| L-shaped | 2478 | 101 / `L-Shaped Gallery` | `2o9LpZUzPBu8FAW0iEAfFf` | 874.46008225349817 | 1 / 6 | (100,100) → (4900,100) → (4900,6100) → (13900,6100) → (13900,9900) → (100,9900) → close |
| Control | 2480 | 102 / `East Studio` | `2o9LpZUzPBu8FAW0iEAfFt` | 549.38998766886448 | 1 / 4 | (5100,100) → (13900,100) → (13900,5900) → (5100,5900) → close |

The first room's reflex corner is (4900, 6100) mm. Its six line segments come from walls 2472, 2476, 2477, 2473, 2474, and 2475 in that order. The control's four segments come from walls 2472, 2473, 2477, and 2476.

Revit's IFC4 export writes millimetres. Its `IFCSPACE #174` for `L-Shaped Gallery` has the same GlobalId, arbitrary closed profile `IFCARBITRARYCLOSEDPROFILEDEF #155` over the six-point closed `IFCPOLYLINE #153`, and an extrusion position at (6300, 5366.66666666667) mm. Adding that position to profile points (in mm) (-6200,-5266.66666666667), (-1400,-5266.66666666667), (-1400,733.333333333334), (7600,733.333333333332), (7600,4533.33333333333), (-6200,4533.33333333334) gives the six vertices in the table. `IFCSPACE #382` for `East Studio` has that GlobalId and an `IFCRECTANGLEPROFILEDEF` 8800 mm by 5800 mm. Both spaces have one loop and no holes.

## Export settings

The reopened document is exported with:

- `IFCVersion.IFC4`
- `ExportBaseQuantities = true`
- `AddOption("ExportIFCCommonPropertySets", "true")`
- no `FilterViewId`: a whole-model export
- the own untemplated new-document 3D view, with no additional view filters or configuration files

The result is IFC4 (`FILE_SCHEMA(('IFC4'))`), 723 STEP entity records: six `IFCWALL`, one `IFCWALLTYPE`, two `IFCSPACE`, one `IFCBUILDINGSTOREY`, one `IFCBUILDING`, one `IFCSITE`, one `IFCPROJECT`, and eight `IFCEXTRUDEDAREASOLID`. The two spaces are the L-shaped room and the rectangular control above.

## Measured comparison with rvt-rs

The checked `rvt-ifc` binary was built in release mode from upstream commit `45bc6634091f3aaa2491b45d63011299b0ed752a` (main when measured), with SHA-256 `20a6b5bc5acefb02b797d2aa1360365ce3806eb027421f0ba9f404da0c7d7772`. It identifies its writer as rvt-rs 0.31.0. The command was run on the staged public-distribution RVT, then the upstream scorer compared the writer's output with the staged Revit IFC4 export:

```text
rvt-ifc rooms-lshape-2020.rvt -o rooms-lshape-2020.rvt-ifc.ifc
exit 0
rvt-ifc: wrote 53149 bytes to rooms-lshape-2020.rvt-ifc.ifc
rvt-ifc: 8 building element(s), 8 with geometry, on 1 storey(s)
  6 IfcWall, 2 IfcSpace
rvt-ifc: readiness geometry (score 0.90). Add --diagnostics <path> for the full report

python tools/re/space_profiles_vs_ifc.py rooms-lshape-2020.rvt-ifc.ifc rooms-lshape-2020.ifc --match globalid --list 20
exit 0
space profiles: matched by globalid
space profiles: IfcSpace in rvt-rs 2, in Revit 2, with a body 2 and 2
space profiles: in both 2, only in rvt-rs 0, only in Revit 0
space profiles: only in Revit and in rvt-rs without a body 0, paired where the Revit top surface has no area 0
space profiles: area within 0.1% 2, within 1% 2, off 0
space profiles: outline within 0.01 ft 2, off 0
space profiles: vertices within 0.01 ft 2, off 0
space profiles: boundary within 0.01 ft 2, off 0
space profiles: area within 0.1% and outline within 0.01 ft 2
space profiles: lowest and highest vertex within 0.01 ft 2, off 0
space profiles: body within 0.1% 2, within 1% 2, off 0
space profiles: rvt-rs room stored solid: 2, area within 0.1% 2, outline within 0.01 ft 2, both 2, boundary within 0.01 ft 2
space profiles: rvt-rs room stored solid height: 2, lowest and highest vertex within 0.01 ft 2
space profiles: rvt-rs room stored solid body: 2, within 0.1% 2
  2o9LpZUzPBu8FAW0iEAfFf: area 874.46 vs 874.46 ft2 (0.00%), vertices 0.000 ft, outline 0.000 ft, boundary 0.000 ft, room, rvt-rs outline from stored_solid, pieces and holes 1 and 0 in rvt-rs, 1 and 0 in Revit, centroids 0.000 ft apart
  2o9LpZUzPBu8FAW0iEAfFt: area 549.39 vs 549.39 ft2 (0.00%), vertices 0.000 ft, outline 0.000 ft, boundary 0.000 ft, room, rvt-rs outline from stored_solid, pieces and holes 1 and 0 in rvt-rs, 1 and 0 in Revit, centroids 0.000 ft apart
```

So both of two GlobalId-matched spaces agree on area, vertices, outline, boundary, and height/body at the scorer's tolerances. Both rvt-rs outlines come from the room's stored solid. The writer emits metres; its `IFCSPACE #311` and `#328` are the L-shaped and control spaces respectively. The scorer did the unit normalization.

Additional checks on the staged files:

- **Revit reopen:** the API readback above returned two rooms on the reopened RVT. The run log recorded `DONE_OK` after a successful reopen, readback, export (`ok=True`), and close. The raw log is experimental evidence outside the repository.
- **IFC parse and schema:** IfcOpenShell 0.9.0.post1 opens the staged Revit IFC4 export as IFC4. The repository's `tools/ci/ifc_schema_arity.py` passes on all 723 instances in 62 entity types, including eight swept solids with composed placements. `tools/ci/ifc_validate_summary.py` reports two findings, both Revit's empty `IfcPostalAddress.AddressLines` list (the same known pattern as the original-walls and original-furniture exports); it reports no other findings. The same validator reports zero findings on the rvt-rs output.
- **Reproducibility:** the builder source references only the installed Revit 2020 API through the configurable `RevitYear` MSBuild property. The raw RVT and IFC and their raw-save hashes above were retained before making the documented distribution-only substitutions. Re-running the release binary on the staged RVT reproduced the same 2/2 scorer result; its generated IFC is not included because rvt-rs output is not the oracle.

## Limits

- This is a **Revit 2020** file. It exercises a new, non-rectangular, concave room whose rvt-rs outline comes from its stored solid, so it widens the second-project evidence across the 2015–2023 rule's range. It is not a Revit 2023 project and does not exercise RE-102's 2023-specific stored-solid header layout (`ff ff ff ff`, 170-byte face stride). That half still needs a natively authored Revit 2023 witness.
- There is one L-shaped room and one rectangle on one level, with one loop and no holes. It does not test other non-rectangular shapes, islands, multiple loops, or several levels.
- The project and both rooms were authored for this experiment; it is not an independent third-party building sample. The oracle is Revit's own IFC4 export from the same installed Revit 2020. No discrepancy was observed at the scorer's tolerances.
