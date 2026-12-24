# Original Revit 2020 linked files: native IFC4 oracle for issue 2290

Status: recorded fixture and native-export observations, 2026-12-24. This is not an `RE-NN` decoder finding and this contribution changes no Rust source. The fixture and full provenance are in [corpus/original-linked-2020](../corpus/original-linked-2020/README.md).

## What was made

WallanceLee made a new, template-free Revit 2020 host/linked pair for [issue 2290](https://github.com/DrunkOnJava/rvt-rs/issues/2290). Both projects start from `Application.NewProjectDocument(UnitSystem.Metric)`. No Autodesk sample project or family is used.

- `linked-host-2020.rvt`: a host document with host-level walls, saved, reopened, and given two instances of the same linked wing. The link instances are element ids 2488 and 2490.
- `linked-wing-2020.rvt`: the separate wing project (three walls on two added levels) referenced by both instances.
- `host-with-links.ifc`: Revit 2020 host-only IFC4 export containing the host's two walls.
- `host-with-links.linked-A.ifc` and `host-with-links.linked-B.ifc`: the two native linked IFC4 exports, renamed from the GUID-named files Revit wrote. They are separate files, not merged into the host export.

The builder source is [`corpus/original-linked-2020/builder/App.cs`](../corpus/original-linked-2020/builder/App.cs) with its project and manifest template. It was run in Revit 2020 build `20190327_2315(x64)` (`2020.0`). The IFC header identifies exporter `20.0.0.377`, build `20190327_2315(x64)`, Default UI.

## Native export path

The builder first saved the host with both links. In `Finish` it then called `Document.Export` on the host, with `IFCExportOptions { FileVersion = IFCVersion.IFC4 }`, `StoreIFCGUID=true`, and `ExportLinkedFiles=true`. The output `host-with-links.ifc` contains only the host walls.

Next, the builder set `ExportingLinks=true` on the options and called the installed Autodesk IFC exporter UI assembly's public command-override method:

```text
BIM.IFC.Export.UI.IFCCommandOverrideApplication.ExportLinkedDocuments(doc, hostFile, guids, options)
```

The call was invoked through reflection from the temporary add-in; no UI button was clicked. `guids` keys the two `RevitLinkInstance` element ids to their `IFC_GUID` parameters, which Revit assigned. The run produced:

| Instance | IFC_GUID | Raw linked output | Distributed name |
| ---: | --- | --- | --- |
| 2488 (A) | `2n$R59POT9mRY8KbtPq14Z` | `host-with-links-linked-wing-2020-2n$R59POT9mRY8KbtPq14Z.ifc` | `host-with-links.linked-A.ifc` |
| 2490 (B) | `2n$R59POT9mRY8KbtPq14X` | `host-with-links-linked-wing-2020-2n$R59POT9mRY8KbtPq14X.ifc` | `host-with-links.linked-B.ifc` |

This is the installed Revit 2020 exporter's product entry point, not a custom IFC writer. The raw run files were only privacy-scrubbed, line-ending-normalized and (for the linked pair) renamed for distribution; the raw files are not committed. The full substitutions, raw hashes and LF-normalized hashes are in the fixture README.

## Placement oracle

Authored instance transforms in host coordinates (feet):

- A, id 2488: rotate +30 degrees about Z, then translate `(30, 5, 0)`.
- B, id 2490: rotate -45 degrees about Z, then translate `(55, 15, 2)`.

In the decompiled Revit 2020 exporter, `Revit.IFC.Export.Exporter/Exporter.cs` lines 1459-1466, for linked-document index `i >= 1`:

```text
transform = GetLinkInstanceTransform(i).Multiply(GetLinkInstanceTransform(0).Inverse());
```

The code then writes the result with `CreateAxis2Placement3D(...)` and `UpdateBuildingRelativePlacement(...)` into the building placement. The observed link IFCs therefore use the **first linked instance's frame**, not the host/world frame.

With T_A = (R(+30°), (30,5,0) ft) and T_B = (R(-45°), (55,15,2) ft):

```text
T_B * inverse(T_A) = (R(-75°), (42.4057995, 42.6836796, 2) ft)
                   = rotation -75°, origin (12925.2876917047, 13009.9855297864, 609.6) mm.
```

The first link's relative placement is identity here. A 2020 `CreateBuildingPlacement` uses the default Shared placement; without `IncludeSiteElevation` it carries over only the first link's Z translation, which is 0 for A. This fixture does not test any other placement setting.

Exact distributed STEP observations (the distribution changed only STEP header lines 8 and 9 and normalized line endings; all entity records are unchanged):

- **Host:** `IFCLOCALPLACEMENT #33` points to identity `IFCAXIS2PLACEMENT3D #32`; `#492/#491` are also identity. `IFCBUILDING #123` has two `IFCBUILDINGSTOREY` records, `#136` at 0 mm and `#146` at 3048 mm. `IFCWALL #190` and `#429` are the host walls; there are no linked-wing walls in this file.
- **A:** 347 STEP entity records, 3 `IFCWALL` records (`#188`, `#426`, `#529`), two storeys, and 3 extruded area solids. `#33= IFCLOCALPLACEMENT(#592,#32)` and `#32= IFCAXIS2PLACEMENT3D(#6,$,$)`; site `#591/#592` is identity. The building placement is identity.
- **B:** 350 entity records, the same 3 walls and two storeys. The DATA section equals A's except that `#33` now points to `#804` and these records are present:

  ```text
  #800= IFCCARTESIANPOINT((12925.2876917047,13009.9855297864,609.6));
  #802= IFCDIRECTION((0.258819045186665,-0.965925826186665,0.));
  #804= IFCAXIS2PLACEMENT3D(#800,#20,#802);
  #33= IFCLOCALPLACEMENT(#592,#804);
  ```

  `#20` is the +Z axis direction `(0.,0.,1.)`. `#802` is the reference direction rotated -75° from +X. `#800` is the building origin in millimetres listed above.

The three IFCs are **not** one assembled host-world model. The host is world-identity; the two linked files are separate first-link-relative native outputs. The next step for #2290 is to compare rvt-rs's staged link/IFC placement parsing with these records; this report makes no claim that the parser already agrees.

## Delivered files and checksums

All files are Apache-2.0, Copyright 2026 WallanceLee. Each binary has a sibling `.license.json`; the builder source is text.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `corpus/original-linked-2020/linked-host-2020.rvt` | 360448 | `1903621176fc4d329c920964bb1c4741a8506e18ed89d00ecaecf57a3dadd1ae` |
| `corpus/original-linked-2020/linked-wing-2020.rvt` | 364544 | `9ac78007ddc1b28536dc4735b2c08a7725ce20eede0802d3742bdfcfe061de34` |
| `corpus/original-linked-2020/host-with-links.ifc` | 22369 | `8b4cd765c1e494981df888fe079bb2f0936764b0d0dc26b0c371ccc3ba9b9aa4` |
| `corpus/original-linked-2020/host-with-links.linked-A.ifc` | 25881 | `be8f17e2bb08ba7e2e8b03569bde8d06954c82d1d691d0ddfac6fdc09834168c` |
| `corpus/original-linked-2020/host-with-links.linked-B.ifc` | 26055 | `0eaab2e53eebef256b151487ecf84e94680f011f60335b21b3fe7077c806529d` |
| `corpus/original-linked-2020/builder/App.cs` | 19480 | `72787e98a99dc69d00c4bd54883578c66cad92845891821d8aca27565baa11ee` |
| `corpus/original-linked-2020/builder/RvtLinkedFixture.csproj` | 856 | `0b0334b5a5f829978175bdf637dc09bf7e4a28d1a29b2e4ec5311cd2e3423ae3` |
| `corpus/original-linked-2020/builder/RvtLinkedFixture.addin.template` | 439 | `523681010e67953b0ba1e57245b4d5b7f5c69490ba397e0f61f531c21fb6ef8d` |

Distribution-only changes can be checked without the raw files:

- The RVTs retain the raw file sizes and all CFB stream sizes. Only equal-length privacy placeholders were written in `BasicFileInfo`, the stored `ProjectInformation` member path, and (host only) `TransmissionData`. The embedded ZIP entries still pass their CRC, keep their original sizes, and contain unchanged XML. Raw and staged hashes are in the fixture README.
- Each IFC lost only CRLF bytes (325/377/380) and the two shorter header comment values (net 56 bytes each), yielding the delivered sizes above. After LF conversion, lines 8 and 9 are the only changed lines. Entity counts are 295 (host), 347 (A), 350 (B).

## Limits and reproducibility

The fixture is reproducible in source form, not byte-for-byte: a new Revit run gets new timestamps, `IFC_GUID`s and exported file names. The builder creates its own blank Revit projects, writes its result under `run/` beside its built add-in, and logs its steps to `probe.log`. It needs Windows, Revit 2020 and its installed IFC exporter UI. The compiled add-in and raw run are intentionally not committed.

Observed native behavior is limited to Revit 2020's IFC4 options above with the default `ExportingLinks` command path. No other `LinkLocation` mode, `World` output, `IncludeSiteElevation` setting, Revit version, or rvt-rs parser output was tested. The corpus is a basis for the next parsing/merging check, not a claim that a merged world-space IFC exists or that the remaining #2290 implementation is complete.
