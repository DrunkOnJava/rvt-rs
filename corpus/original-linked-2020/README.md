# Original Revit 2020 linked-model fixture (two link instances)

Original fixture for [rvt-rs issue #2290](https://github.com/DrunkOnJava/rvt-rs/issues/2290), built from scratch for this contribution. It contains a host project (two exported storeys, two walls) with two instances of one separate linked wing project (two exported storeys, three walls), and Revit 2020's own IFC4 exports made with linked files enabled.

No Autodesk sample project, sample family, earlier stock-sample fixture, or third-party model was opened, copied, or reused. The builder imported no third-party geometry into either document. This is a corpus and oracle contribution only; it changes no rvt-rs implementation.

What the files show is in [RE-605](../../reports/element-framing/RE-605-linked-files.md).

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each binary.
- **Revit:** Autodesk Revit 2020, `VersionBuild` `20190327_2315(x64)`, `VersionNumber` `2020`, `SubVersionNumber` `2020.0`. The IFC header records exporter `20190327_2315(x64) - Exporter 20.0.0.377 - Default UI`. The Revit application user name was `WallanceLee`.
- **Project creation:** both documents were created in-process by the Revit API with `Application.NewProjectDocument(UnitSystem.Metric)`, with no template argument. The builder opened no existing RVT to obtain a template. In each new empty document it added the Levels and Walls listed below, using the new document's default stock basic wall type (`墙 1`, id 1710) without modifying that type. These are the starting blank document and built-in base type, not an Autodesk sample model. `App.cs` does not delete the initial level that comes with a new project; the count of RVT Level elements was not read back. The IFC4 exports each contain two `IFCBUILDINGSTOREY` entities.
- **Host:** the builder adds levels at 0 and 10 ft (0 and 3048 mm) and creates two walls on the first and second added levels respectively. The walls are 8 ft (2438.4 mm) high. The host is saved, closed and reopened; the builder then loads the saved wing as a Revit link and places two instances.
- **Linked wing:** the builder adds levels at 0 and 6 ft (0 and 1828.8 mm) and creates three walls: two on the first added level and one on the second, each 8 ft (2438.4 mm) high. The linked wing is a separate, saved RVT file and is loaded twice by the host.
- **Saves:** each document is written with `Document.SaveAs` and `SaveAsOptions { Compact = true }`. The host is reopened with `OpenAndActivateDocument`, and the linked RVT is loaded with `RevitLinkType.Create` and placed with `RevitLinkInstance.Create`.
- **Builder source:** [`builder/App.cs`](builder/App.cs) is the `IExternalApplication` source run to make these files. The temporary add-in assembly was built from [`builder/RvtLinkedFixture.csproj`](builder/RvtLinkedFixture.csproj) (net48, x64, installed Revit 2020 API) and registered by a temporary manifest matching [`builder/RvtLinkedFixture.addin.template`](builder/RvtLinkedFixture.addin.template). The manifest, build output, raw run directory and logs are not part of the corpus.

### Builder workflow

`App.OnStartup` reads `run/` beside the built assembly and arms two `Idling` handlers; it does nothing if `run/done.txt` already exists. The first handler creates and saves both blank-document projects, closes them, then opens the saved host. The next handler loads the saved wing into that host, creates the two link instances, saves the host, and performs the IFC exports. `run/probe.log` is written throughout and `run/done.txt` is the completion marker. The source references only the standard installed Revit API paths and no personal directory.

## Files

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `linked-host-2020.rvt` | 360448 | `1903621176fc4d329c920964bb1c4741a8506e18ed89d00ecaecf57a3dadd1ae` |
| `linked-wing-2020.rvt` | 364544 | `9ac78007ddc1b28536dc4735b2c08a7725ce20eede0802d3742bdfcfe061de34` |
| `host-with-links.ifc` | 22369 | `8b4cd765c1e494981df888fe079bb2f0936764b0d0dc26b0c371ccc3ba9b9aa4` |
| `host-with-links.linked-A.ifc` | 25881 | `be8f17e2bb08ba7e2e8b03569bde8d06954c82d1d691d0ddfac6fdc09834168c` |
| `host-with-links.linked-B.ifc` | 26055 | `0eaab2e53eebef256b151487ecf84e94680f011f60335b21b3fe7077c806529d` |
| `host-and-links-in-one-file.revit-2024.ifc` | 34813 | `bf318abf3f57d4381dadb3e1b8ba221daa6e6567d54d4bf36c3b2440a5888111` |
| `core-interior-as-a-link.revit-2024.global-ids.tsv` | 1033 | `885c6346ef923e94db44411e5d6174db78308871c3b426511ac3de466ec8e0e4` |
| `host-with-links-of-each-kind.revit-2024.rvt` | 450560 | `94d3c2e4955b653c72507fed72f37f03a464cf0ef4733591d0cf96c47c43d2e8` |
| `wing-holding.revit-2024.rvt` | 446464 | `7ea3f997599bd3d57ee44d52816aae508033a63e09fb82110c53a47688d35f7c` |
| `wing-overlaying.revit-2024.rvt` | 446464 | `30911eb910f3842b33afb4bc456d54a3a94263a73d4283f78973917e0c6ba2e6` |
| `links-of-each-kind-in-one-file.revit-2024.ifc` | 58876 | `47130b603e2f3f11451a2a46ee3d229b0ad3bce9184d028f27d9f406efe9cd49` |
| `builder/App.cs` | 19480 | `72787e98a99dc69d00c4bd54883578c66cad92845891821d8aca27565baa11ee` |
| `builder/RvtLinkedFixture.csproj` | 856 | `0b0334b5a5f829978175bdf637dc09bf7e4a28d1a29b2e4ec5311cd2e3423ae3` |
| `builder/RvtLinkedFixture.addin.template` | 439 | `523681010e67953b0ba1e57245b4d5b7f5c69490ba397e0f61f531c21fb6ef8d` |

Every `.rvt` and `.ifc` has a sibling `.license.json`. The builder files are source text, and with the table of GlobalIds they are covered by [corpus/LICENSE](../LICENSE).

### Raw export names

Revit named each linked export after the host file and the link instance's automatically assigned `IFC_GUID`. The distribution uses stable names; the raw linked files were renamed only. Their byte content before the privacy-only distribution changes described below was not otherwise altered by the rename.

| Raw output name in the Revit run directory | Distributed name | Role |
| --- | --- | --- |
| `host-with-links.ifc` | `host-with-links.ifc` | host export |
| `host-with-links-linked-wing-2020-2n$R59POT9mRY8KbtPq14Z.ifc` | `host-with-links.linked-A.ifc` | link instance id 2488, first link, `IFC_GUID` `2n$R59POT9mRY8KbtPq14Z` |
| `host-with-links-linked-wing-2020-2n$R59POT9mRY8KbtPq14X.ifc` | `host-with-links.linked-B.ifc` | link instance id 2490, second link, `IFC_GUID` `2n$R59POT9mRY8KbtPq14X` |

The builder read the `IFC_GUID` parameter from each `RevitLinkInstance` just before export. The run log recorded the two values above and the native linked files with the corresponding suffixes. These GUIDs were assigned by Revit; they were not hand-entered.

## Link placement

The two link instances were transformed using the Revit API before the host was saved and exported. In the host document, with Z the vertical axis:

| Instance | Element id | Authored change from the loaded link's origin | `IFC_GUID` |
| --- | ---: | --- | --- |
| First link (A) | 2488 | rotate +30 degrees about world Z, then translate (30, 5, 0) ft = (9144, 1524, 0) mm | `2n$R59POT9mRY8KbtPq14Z` |
| Second link (B) | 2490 | rotate -45 degrees about world Z, then translate (55, 15, 2) ft = (16764, 4572, 609.6) mm | `2n$R59POT9mRY8KbtPq14X` |

The builder log recorded the serialized world transforms in the document's display units (feet; factor 304.8). After the origin, it prints the X, Y and Z basis vectors in that order:

- id 2488: origin `(9144, 1524, 0)`; X `(0.866025404, 0.5, 0)`, Y `(-0.5, 0.866025404, 0)`, Z `(0, 0, 1)`, so the effective placement is the +30 degree rotation and (30, 5, 0) ft translation above.
- id 2490: origin `(16764, 4572, 609.6)`; X `(0.707106781, -0.707106781, 0)`, Y `(0.707106781, 0.707106781, 0)`, Z `(0, 0, 1)`, so the effective placement is the -45 degree rotation and (55, 15, 2) ft translation above.

## Native IFC4 exports and oracle observations

All three exports report `FILE_SCHEMA(('IFC4'))`, view `CoordinationView_V2.0`, and Revit 2020 exporter `20.0.0.377` with Revit build `20190327_2315(x64)`. They use millimetres in the model. The three files are three separate native outputs, not one assembled model.

### What each file contains

| Distributed IFC | IFCWALL records | IFCBUILDINGSTOREY records | All STEP entity records |
| --- | ---: | ---: | ---: |
| `host-with-links.ifc` | 2 (marks/tags 2474, 2475) | 2 | 295 |
| `host-with-links.linked-A.ifc` | 3 (tags 2474, 2475, 2476) | 2 | 347 |
| `host-with-links.linked-B.ifc` | 3 (tags 2474, 2475, 2476) | 2 | 350 |

- **Host (`host-with-links.ifc`).** Only the host's two walls (`IFCWALL #190` and `#429`) are present. There are no wing walls and no linked-instance products. The host building is `IFCBUILDING #123` under project `#108`, with `IFCBUILDINGSTOREY` records `#136` at elevation 0 and `#146` at elevation 3048 mm. Building placement is identity: `#33=IFCLOCALPLACEMENT(#492,#32)` and `#32=IFCAXIS2PLACEMENT3D(#6,$,$)`; the site chain `#491/#492` and `#6` are identity as well. Despite `ExportLinkedFiles=true` in the first `doc.Export`, this file contains only the host.
- **Linked A (`host-with-links.linked-A.ifc`, raw suffix `...Z`).** Three `IFCWALL` records (`#188` tag 2474, `#426` tag 2475, `#529` tag 2476) and two storeys (`#136` at elevation 0, `#146` at 1828.8 mm). This is the linked wing's own IFC4 export. Its building placement is explicitly identity: `#33=IFCLOCALPLACEMENT(#592,#32)` and `#32=IFCAXIS2PLACEMENT3D(#6,$,$)`; the site placement `#591/#592` is also identity. So this file has the wing in its own coordinates, not where A is in the host.
- **Linked B (`host-with-links.linked-B.ifc`, raw suffix `...X`).** Three `IFCWALL` and two storeys as in A. Its DATA section is A's records except that `#33` points to `#804` instead of `#32`, and three placement records are appended:

  ```text
  #800= IFCCARTESIANPOINT((12925.2876917047,13009.9855297864,609.6));
  #802= IFCDIRECTION((0.258819045186665,-0.965925826186665,0.));
  #804= IFCAXIS2PLACEMENT3D(#800,#20,#802);
  #33= IFCLOCALPLACEMENT(#592,#804);
  ```

  `#20` is the Z axis direction `(0.,0.,1.)`. `#804` is the building's local placement relative to the identity site `#592`: location `#800` = `(12925.2876917047, 13009.9855297864, 609.6)` mm, axis `#20` = +Z, reference direction `#802` = `(0.258819045186665, -0.965925826186665, 0.)`. That reference direction is rotated -75 degrees from +X.

All other STEP entity records in B are identical to A. The difference between the two linked IFCs is therefore the building placement, not a difference in the wing geometry.

### Why B is at -75 degrees and (42.4058, 42.6837, 2) ft

**No linked IFC of this export is where its link is in the host.** The two files show it by themselves: A's building is at the origin, and B's is at `T_B * inverse(T_A)`. That's the turn and move that take A to B in the host, made from the origin instead. It isn't where B is as seen from A, which is `inverse(T_A) * T_B`, or (26.6506, -3.8397, 2) ft. The two are the same where neither link is turned.

Writing R(theta) for a rotation by theta about Z, T_A = (R(+30 degrees), (30, 5, 0) ft) and T_B = (R(-45 degrees), (55, 15, 2) ft). The turn and move that take A to B in the host are

```text
T_B * inverse(T_A) = (R(-45) * R(-30), (55,15,2) - R(-75) * (30,5,0))
                   = (R(-75 degrees), (42.4057995, 42.6836796, 2) ft)
                   = rotation -75 degrees, origin (12925.2876917047, 13009.9855297864, 609.6) mm.
```

This agrees with the exact `#800`, `#802`, `#804` records in `host-with-links.linked-B.ifc` above. Their trigonometric values are the exporter's printed values; the small rounding in the foot expression is why the exporter's millimetre coordinates are quoted verbatim. The host IFC is world-identity by comparison. Do not read the three files as a single, already-merged IFC in host world coordinates: they are a host-only export plus two linked exports, neither of them where its link is.

### Export mechanism and limits

The host was saved before export (`HOST_SAVED_WITH_LINKS ... modified=False`), and the builder did not edit RVT bytes after export. In the export code:

1. It first called `doc.Export(..., "host-with-links", opt)` with `IFCExportOptions { FileVersion = IFCVersion.IFC4 }`, `StoreIFCGUID=true`, and `ExportLinkedFiles=true`. That call returned true and wrote the host-only `host-with-links.ifc` (22750 raw bytes).
2. It then set `opt.AddOption("ExportingLinks", "true")` and invoked the installed Autodesk UI exporter's public `BIM.IFC.Export.UI.IFCCommandOverrideApplication.ExportLinkedDocuments(doc, hostFile, guids, options)` entry point by reflection, passing the two link instance GUIDs. That product entry point wrote the two linked IFC files.

This is a Revit API/installed product command-entry invocation, not a synthetic IFC writer and not a hand-clicked UI export. No linked geometry was manually merged or hand-edited. The only text changes made for distribution are the privacy scrubs and line-ending normalization documented below. Other exporter settings, other `LinkLocation` modes, `World` coordinate output, `IncludeSiteElevation`, Revit versions other than 2020, and rvt-rs parser output were not tested here. No claim is made that the exporter behaves this way under other settings. The intended next step is to check rvt-rs's staged link/IFC placement parsing against these oracle records; this corpus does not claim the parser currently matches them.

## Both links in the host's file, by Revit 2024

`host-and-links-in-one-file.revit-2024.ifc` is what the three files above aren't: one IFC with the host and both links, each in its place. Revit 2020 can't write that, later versions can. Revit 2024 (build and exporter 24.3.60.12) made it from `linked-host-2020.rvt` in Autodesk's cloud, through the Automation API, with a small add-in that loads `linked-wing-2020.rvt` for both links and passes the two options that Revit's export dialog passes for linked files "In same project": `ExportingLinks` (`ExportSameProject`) and `FederatedLinkInfo`, the id and `IFC_GUID` of each link. It's in the Reference View, with base quantities and internal coordinates.

It has one `IfcProject` with three `IfcSite`s, three buildings, nine storeys and eight walls. The sites of A and B are at the placements of the table above. What it shows about GlobalIds is in [RE-607](../../reports/element-framing/RE-607-linked-files-in-one-ifc.md). The text is the raw export (35316 bytes, SHA-256 `f0b341aeceb2fde84b0e769a77fe180434362de9a62ba5c3aec7387b52631f9d`) with CRLF stored as LF. It holds no path or name of a person.

### A real building as the link

`core-interior-as-a-link.revit-2024.global-ids.tsv` is about a second merged export, made the same way. There the host links `2024_Core_Interior.rvt` of `magnetar-io/revit-test-datasets` (MIT) once, turned by 30 degrees about the origin and then moved by (100, 50, 10) ft. The link's `IFC_GUID` is `18byYY6wz76uYEvoHbMehX`. The export itself is 3.7 MB and isn't here. The table has what a check needs of it: a line for each class of Core Interior's objects and types, with how many of them the export has and the SHA-256 of their GlobalIds, sorted, each with a line feed. A class with an id among them that's made from a text isn't in it (RE-607).

### A link of each kind

`host-with-links-of-each-kind.revit-2024.rvt` is `linked-host-2020.rvt` with six other links, all to copies of the wing. Revit 2024 (24.3.60.12) made it in Autodesk's cloud for [issue #2530](https://github.com/DrunkOnJava/rvt-rs/issues/2530). Its add-in deleted the two links that the host had, added these, saved the host and exported it:

| The host's name for the link | Instance | What it is | In Revit's export |
| --- | ---: | --- | --- |
| `wing-loaded.rvt` | 2766 | loaded, at the origin | a site |
| `wing-unloaded.rvt` | 2769 | unloaded, at (100, 0, 0) ft | nothing |
| `wing-mirrored.rvt` | 2772 | mirrored at the plane x = 200 ft | nothing |
| `wing-holding.rvt` | 2776 | at (300, 0, 0) ft, and holds `wing-held.rvt` attached | a site |
| `wing-held.rvt` in it | 2778 | the link inside that link, at (300, 50, 0) ft | a site |
| `wing-overlaying.rvt` | 2781 | at (400, 0, 0) ft, and has `wing-overlaid.rvt` overlaid | a site for itself alone |
| `wing-holding-unloaded.rvt` | 2785 | unloaded, at (500, 0, 0) ft, and holds `wing-held.rvt` attached | nothing |
| `wing-held.rvt` in it | 2787 | the link inside that link | nothing |

`wing-holding.revit-2024.rvt` and `wing-overlaying.revit-2024.rvt` are the two files with a link of their own. The others are `linked-wing-2020.rvt` under another name. `links-of-each-kind-in-one-file.revit-2024.ifc` is Revit's export, with the links that its export dialog would pass on: those that are loaded and not mirrored.

## Public-distribution changes

The raw run files contain local save/export paths and a workstation name. No raw run files are part of this PR. The staged files were produced by deterministic byte substitutions/normalization only; the raw copies remain outside the repository. (The four files of issue #2530 are as Revit saved them in the cloud, but for the line endings of the `.ifc`.)

### RVT privacy-only substitutions

Raw hashes before distribution:

| RVT | Raw bytes | Raw SHA-256 |
| --- | ---: | --- |
| `linked-host-2020.rvt` | 360448 | `a4cde68859a71c184b55795b25b70a5140f66d99557b300250d1b2477e5fc3cd` |
| `linked-wing-2020.rvt` | 364544 | `9a9ffb6fb624971ed7aaa0f03e7612ba95486b5beb9c7da037837f511c98a31a` |

Both distributed RVTs are Compound File Binary files with unchanged outer sizes, stream counts, stream sizes and all unchanged stream bytes. The replaced path strings were rewritten with equal-length ASCII placeholders inside the existing streams:

- **`BasicFileInfo`:** two UTF-16LE directory-prefix occurrences (the leading save path and Last Save Path) were replaced with `[scrubbed-for-public-distribution]` padded with trailing `-` to the original 69-character prefix length. The filename `linked-host-2020.rvt` or `linked-wing-2020.rvt` at the end of each path is retained.
- **`TransmissionData` (host only):** the one absolute path to the linked wing had the same 69-character directory prefix replaced with the same padded placeholder. The basename `linked-wing-2020.rvt` is retained in both the host's external-reference record and its path value. The wing's `TransmissionData` had no occurrence to replace.
- **`ProjectInformation` (both):** this stream is a ZIP with one member. The member-name directory prefix (the local user's temporary export directory plus its random environment directory) occurs twice, in the local and central directory headers. Both were replaced with `[scrubbed-public-export-workspace]` padded with trailing `-` to the original 70-character prefix length. The suffix `\Revit<guid>.project.xml` is retained.

The host had 5 rewritten spans, 554 bytes rewritten, and 327 byte positions whose value differs (the other bytes in each UTF-16LE span are unchanged high zero bytes). Its 3 changed streams are `BasicFileInfo` (2 spans, 276 bytes), `ProjectInformation` (2 spans, 140 bytes), and `TransmissionData` (1 span, 138 bytes); the other 11 streams are byte-identical. The wing had 4 rewritten spans, 416 bytes rewritten, and 262 differing byte positions: `BasicFileInfo` (2 spans, 276 bytes) and `ProjectInformation` (2 spans, 140 bytes); the other 10 streams are byte-identical. No other CFB stream, directory entry, stream length or outer file size changed. Both embedded ZIPs still pass `testzip()`, their member CRC, uncompressed size and compressed size are unchanged, and the inner project XML is byte-identical (host SHA-256 `bec37b789049a9b49ae8f768e0794653e3e664c2bc7151d4009d64454f7cb53f`; wing SHA-256 `a8877c69ca1c123f6cffd8875d565e87511ad16eb3bf1870366ba9b08ac8e0b7`). No model, level, wall, link-instance, transform or relationship data was edited.

### IFC line endings and header-only privacy edits

Each raw IFC was CRLF text with a header comment naming the workstation (`Host`) and a temporary export directory (`Database`). For distribution, CRLF line endings were stored as LF following the repository's text-file convention, and the two comment **values** in STEP header lines 8 and 9 were replaced with the literal `[scrubbed for public distribution]` (34 ASCII bytes). The field labels and their leading spacing were kept; no other header field, DATA entity, relationship, GlobalId, property set, profile or placement was changed. After LF conversion, lines 8 and 9 are the only text lines that differ from the LF-normalized raw export; everything from `DATA;` to the end is byte-identical.

| Distributed IFC | Raw bytes | Raw SHA-256 | LF-normalized bytes | LF-normalized SHA-256 | Distributed bytes | Lines | CRLF breaks | Entities |
| --- | ---: | --- | ---: | --- | ---: | ---: | ---: | ---: |
| `host-with-links.ifc` | 22750 | `8058bb6ac718940a3656570c2aa8fe959b43b1a724b9992d1a677dbb886e2cfc` | 22425 | `400f1f6b545e2ef01774d1172036f9407b58feb5f8aec62f70c62a3aa70e9594` | 22369 | 325 | 325 | 295 |
| `host-with-links.linked-A.ifc` | 26314 | `ea5cd2c38b718512e2069cc5ffe53ec934b8010491c0132447cebd6bc8451e16` | 25937 | `65c929eab044d303eb60d5af9d46aa84f22e5f5a603d159c94445751ba22f222` | 25881 | 377 | 377 | 347 |
| `host-with-links.linked-B.ifc` | 26491 | `369ba7508706a12638f1ac055b66648413429d86971f1169677ba747526b613f` | 26111 | `79e8aa647d519938e6fcbc62812d8b1f76b789af81c57a057c9b1b12bd697df1` | 26055 | 380 | 380 | 350 |

The large raw linked filename suffix is exactly the `IFC_GUID` recorded for that instance; renaming to `linked-A` and `linked-B` changed only the host-side filename. The staged IFCs preserve the native Revit exporter's entity records byte-for-byte after LF conversion.

### Builder source text

`builder/App.cs` had CRLF in the run copy (19877 bytes, 397 CRLF lines); the distributed copy is stored with LF (19480 bytes) with no other text change. The `.csproj` and `.addin.template` run copies already used LF and are byte-identical (856 and 439 bytes). No compiled DLL, obj/bin directory, package, log, job file, raw RVT backup or raw run artifact is included.

## Reproducing the run

This requires Windows with Autodesk Revit 2020 installed, including the installed IFC exporter UI assembly at `C:\Program Files\Autodesk\Revit 2020\AddIns\IFCExporterUI\IFCExportUI.dll`, and the Revit 2020 API. The builder is intentionally not part of the rvt-rs build.

1. Build `builder/RvtLinkedFixture.csproj` for net48/x64 against the installed Revit 2020 API (the project supports `-p:RevitYear=2020`). Put the assembly in a scratch folder containing an `AddIns`-style manifest derived from `builder/RvtLinkedFixture.addin.template`, replacing `__ASSEMBLY__` with the built DLL's absolute path and adding that manifest to the Revit 2020 add-in locations for the test user.
2. Launch Revit 2020 with the add-in enabled. Its Idling handler creates `run/` beside the assembly, saves the wing and host, reopens the host, loads the wing twice, transforms the two link instances as listed above, saves the host, and runs the native exports. `run/probe.log` and `run/done.txt` are written. The run also produces `host-only.ifc`, `*.ifc.log`, timestamped/GUID-named exports and a host backup (`*.0001.rvt`); those are working files and are not part of this corpus.
3. To compare IFC placement/records, use the staged `host-with-links*.ifc` files above. To reproduce them exactly is not expected: Revit assigns fresh `IFC_GUID`s and export timestamps on a new run, so a rerun has different file names, header timestamps and possibly different GlobalIds. The deterministic checks intended for this fixture are the location/record invariants documented here and the hashes of the committed staged files.

The builder intentionally uses no Autodesk template project or family file. `SaveAsOptions.Compact=true` and the default exporter settings are the only save/export options beyond those shown in `App.cs`.
