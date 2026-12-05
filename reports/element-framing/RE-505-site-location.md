# RE-505: A project's site location and position, read by structure, equal Revit's export

**Date:** 2026-11-30
**Issues:** #2218 (steps 1 and 2); requested in Discussion #2216
**Runs:** Measure [46534572099](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46534572099) at `ccabc73b` (`probes/examples/probe_2218_geo_site.rs` with `tools/re/geo_site_vs_ifc.py`, `-f nordic=true -f scorers=none`; earlier runs 46530401453, 46531032904, 46532668755 read the same); [46536285803](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46536285803) at `eafab97a` (RE1 Electrical, Mechanical and Plumbing); [46532484889](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46532484889) (Autodesk's 2026 and 2027 sample projects, probe only); the same probe built by [probe-binaries 46533566404](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46533566404) and run, with the scorer and IfcOpenShell 0.9.0.post1, on nine local models (three of them also read on the runner); for step 2 (§6), [46596550041](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46596550041) at `dda92b43` (`probes/examples/probe_2218_crs_source.rs`, the BIM4LCA files and Core Interior); for step 2's exports (§7), [46662034578](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46662034578) at `3a0dc7c5` (the same probe, printing each setup's name, on the office as-built file) and six Revit 2024 work items on that file on Autodesk's Design Automation, 2026-12-01; for §8, five more work items on 2026-12-05: one on Autodesk's `racbasicsampleproject` 2024 (exported), two on the office file (the first failed, the second exported), and one each on Autodesk's 2024 `racadvancedsampleproject` and Snowdon Towers Sample Plumbing (both failed). A sixth that night, on Autodesk's 2024 `rmebasicsampleproject`, exported and is not used here.
**Status:** positive. On all 23 models with Revit's own export that were read (ten projects, saved in Revit 2023 to 2026), the latitude, the longitude, the site's turn and its position (both offsets and the elevation) equal the export. Two have a position that is not zero: one fixed the convention, and the other, a held-out model whose prediction was registered before it was read, confirmed it exactly. On the 12 BIM4LCA files, the only ones read whose export has a map conversion, its CRS is held in export setups stored in the file, not in the site, and 10 of them store two setups naming different codes (§6). On one of them, Revit 2024 applying the 3857 setup writes the same map-conversion numbers as the published 3879 export, and two independent signs tie that export to the 3879 setup; the 3879 setup's own cloud export failed there, and failed again when run unchanged; with base quantities off it exports, and on one engine the 3879 and 3857 setups write the same numbers (§8). Off the origin, on Autodesk's basic sample, Revit 2024's `Internal` placement writes this report's site location and turn, as predicted before the run (§8). Not read: `GeoSite.m_dElevation` (§5).

## 1. The records

Every project file read declares, in `Formats/Latest`, the classes `GeoSite`, `GeoLocation` and `ActiveGeoLocationTrackingElement` (saves of Revit 2023 to 2026), and the crate's existing reader (`rvt::research::native_document::extract_graphs`, selected by class) reads their records (2023 to 2027):

- one `ActiveGeoLocationTrackingElement`, whose `m_activeGeoLocationId` names the active `GeoLocation` and `m_projectGeoLocationId` another, named "Project";
- each `GeoLocation` carries `m_name` and an `InstanceInfo` object: `m_symbolId` names its `GeoSite`, and `m_Trf` is a 3×3 matrix `M` (stored by rows) with an origin `m_or`;
- each `GeoSite` holds `m_dLatitude` and `m_dLongitude` in radians, `m_dTimeZone`, `m_dElevation`, the climate fields (`m_dWinterDryBulbTemperature`, `m_ClearnessNumber`, monthly temperatures, `m_weatherStationName`), `m_placeName`, `m_geoCoordinateSystem` and `m_sharedCoordGUID`.

`m_Trf` maps the project's shared coordinates to its internal ones, in feet: `M`'s first row is the site's x axis as the export writes it, and `m_or = −M·t`, where `t` is the site's location in shared coordinates. So the site's location is `−Mᵀ·m_or`.

The active `GeoLocation`'s name is the site name Revit's export gives in its header (`CoordinateReference [..., ProjectSite: <name>]`) on every model whose header gives one. 2024 Core Interior tests the pointer: two named locations share its `GeoSite`, "Internal" and "DogLake", and the active one is "DogLake", the export's.

## 2. Against Revit's export

`geo_site_vs_ifc.py` reads, from the probe's output, the active `GeoLocation`, its transform and its `GeoSite`; and from Revit's export `IfcSite` `RefLatitude` and `RefLongitude`, the `IfcSite` placement (only when it is placed relative to nothing; otherwise NOT MEASURED), the export's length unit, the model context's `TrueNorth` and any `IfcMapConversion`. Angles are turned into degrees, minutes, seconds and millionths of a second, each cut (the export cuts them). The turn is also checked against `tools/re/ifc_common.site_frame`'s.

| Models | Revit | Where read | Export basis (header) | Latitude, longitude | Turn | Location (`−Mᵀ·m_or` against the export) |
|---|---|---|---|---|---|---|
| 2024 Core Interior | 2024 | runner | shared coordinates | equal | 0°, equal | 0, equal |
| RE1 Architecture | 2025 | runner | shared coordinates | equal | 0°, equal | 0, equal |
| BIM4LCA housing, 6 files | 2024 | runner | project base point in true north | equal | −60.631749°, equal | 0, equal |
| BIM4LCA office, 6 files | 2024 | runner | project base point in true north | equal | +40.330079°, equal | 0, equal |
| RE1 Electrical, Mechanical, Plumbing | 2025 | runner | shared coordinates | equal | 0°, equal | 0, equal |
| 255ribeiro Exemplo_data, modelo_bim | 2023 | local | shared coordinates | equal | 0°, equal | 0, equal |
| 255ribeiro Projeto1, teste_export_2025 | 2025 | local | shared coordinates | equal | 0°, equal | 0, equal |
| Snowdon Towers Architectural (local only) | 2024 | local | shared coordinates | equal | equal | not zero; equal within 3e-11 ft in x, y and z |
| the flowbim.ee house (held out, local only) | 2026 | local | shared coordinates | equal | equal | not zero; equal, exactly |

The 23 models are ten projects: RE1's four disciplines are one, the BIM4LCA housing's six files one and the office's six one, and each 255ribeiro file is its own project, as `docs/one-project-rules.md` counts them. Revit 2023 writes an ElementId field as a 32-bit `m_id` where 2024 on write `m_id64`; the scorer reads both.

Every equality holds to 1e-6° and 1e-6 ft; the turns to 1.5e-14°, and on all 23 the same turn reads from `site_frame`. 17 of the 23 are read on Measure's runner, where anyone can repeat them. Every export writes the context's `TrueNorth` as (0, 1) and puts the turn and the position in the site placement; `RefElevation` is 0 on all of them, even where the placement's height is not (Snowdon, and the flowbim.ee house, whose stored setup has `IncludeSiteElevation` true). The BIM4LCA exports' map conversions (EPSG:3879) have zero eastings, northings and height.

The position was read in this order, with the expectation written down first each time:
- **Snowdon** fixed the convention. Two were registered before its output was read: (A) `m_or` is the site's location and the matrix the export's turn, or (B) the inverse, `m_or = −Rᵀ·t` with the inverse turn's x axis. (B)'s origin formula held exactly in x and y (with `Rᵀ` the matrix as stored, `M`); its axis clause fits `M`'s first column, while the scorer compares `M`'s first row, which is the export's x axis. The registered guess that the elevation would be kept outside `m_or` was wrong: `m_or`'s z is `−t`'s.
The registration and the probe and score outputs of the models read locally are kept privately (they hold the local-only models' positions); the registration file's sha256 is `75d24edfefcc1ba2461b9ea27c3c16c1091098bb3a06673930b490a1434cd9ba`.

- **The flowbim.ee house** then had its prediction registered (`−Mᵀ·m_or` equals its export's site location to 1e-6 ft, and `M`'s first row its export's x axis to 1e-12) before the probe ran on it. Both held exactly. It is labelled held out, and two shipped rules already rest on it (`docs/one-project-rules.md`). Before the prediction, its export's site placement and map conversion, its stored setup and a byte scan of its partitions had been read; its records' transform had not. These two are local only, so only their differences are given here.

## 3. In the bytes

Read by bytes (`research-tools/2218/` on `refs/archive/2026-11-30/2218-site-scout`), the export's latitude and longitude occur once in each of the 11 local models that have Revit's own export beside them (Revit 2023 to 2026), as two adjacent f64 in one partition, read as the crate reads partitions (each full stored page's 353-byte checksum cut first). The fields after them follow `GeoSite`'s declared order on all 11; the two 2023 saves declare `m_geodeticCoordinatesBasePointType`, `m_sharedCoordGUID` and `m_ownerSymbolId` in that order, the later releases with the owner id first. On RE1 Architecture the active `GeoSite` (ElementId 21747) is a record of the partition's leading chain (RE-35), 135 bytes at byte 412,395 of partition `80`, while its latitude and longitude are at byte 3,515,187, outside that record.

## 4. Export setups (step 2, first reading)

revit-ifc saves export setups in the document as `DataStorage` elements, in the current form as JSON under the extensible-storage schema `C2A3E6FE-CE51-4F35-8FF1-20C34567B687` (`Source/Revit.IFC.Export/Utility/IFCExportConfigurationsMap.cs`, `AddSavedConfigurations`; the keys are `IFCExportConfiguration`'s; the older storage forms were not looked for). Four of the 11 local models store JSON setups, six in all. One holds georeferencing keys (`GeoRefEPSGCode` and the CRS's name, description, datum and unit), equal to the `IfcProjectedCRS` its model's export writes; its `SitePlacement` is 1, `Site` in revit-ifc's `SiteTransformBasis` (`Source/Revit.IFC.Common/Enums/CommonEnum.cs`), while that export's header says shared coordinates, so whether the export used this setup is not settled. `GeoSite.m_geoCoordinateSystem` is empty on every file the probe read, the BIM4LCA files included, whose exports name EPSG:3879. §6 reads where their code comes from.

## 5. Not read, and limits

- **A site that holds a CRS definition.** None is found in any file read (§6), so what Revit's export writes from it is not measured.
- **Which stored setup an export used.** Not in the file: 10 of the 12 BIM4LCA files store two setups naming different codes (`3879` and `3857`, §6). On the office as-built file, two independent signs in the export tell its two stored setups apart, on the assumption that the export used one of them as saved (§7); it is still inferred, not read.
- **`GeoSite.m_dElevation`** is 118 to 1,132 on the exported models, where every export writes `RefElevation` 0, and it is not the site's height in shared coordinates (that is `m_or`'s z); what it is is not read.
- **The "Project" location** is a place near Boston with an identity transform on the 14 runner models (not checked on the local ones); on Autodesk's 2026 and 2027 samples its origin is not always zero, and on their structural samples it names the active location's `GeoSite`. What it is for is not read.
- **Releases.** The equalities are measured on saves of Revit 2023 to 2026; the records resolve on 2026 and 2027 samples without an export to check them.
- **The height in the export.** Both exports whose site is off the origin put its height in the placement and write `RefElevation` 0, and the flowbim.ee house's stored setup has `IncludeSiteElevation` true. What an export writes for a site with a height when that option is off is not read: the one model whose stored setup has it off, Core Interior, sits at zero.
- **Turn and basis.** Of the four projects with a non-zero turn, two are exported under "project base point in true north" and two under shared coordinates. A position that is not zero is read only under shared coordinates: under "project base point in true north" every origin read is zero, so what such an export writes for a site away from the origin is not read.

## 6. Where a map conversion's CRS comes from (step 2)

**revit-ifc's rule** (source 5, read at `7fe314fd`). `Exporter.ExportIFCMapConversion` (`Source/Revit.IFC.Export/Exporter/Exporter.cs`) writes `IfcMapConversion` and its `IfcProjectedCRS` only for IFC4 and later. It takes the EPSG code from the export setup's `GeoRefEPSGCode` when that is set (a bare number gets the prefix `EPSG:`), and otherwise from the `EPSG Code` alias in the document's `SiteLocation.GeoCoordinateSystemDefinition`, an XML definition of a projected coordinate system (`OptionsUtil.GetEPSGCodeFromGeoCoordDef`, `Source/Revit.IFC.Common/Utility/OptionsUtil.cs`); with neither, it writes no map conversion. The CRS's description and datum fall back to that definition only when the setup names no code, the one case in which the definition is read. The export dialog fills a setup's georeferencing keys from the same definition (`IFCExporterUIWindow.GetGeoReferenceInfo`, `Source/IFCExporterUIOverride/IFCExporterUIWindow.xaml.cs`), so a setup saved from the dialog can carry a code that began in the site. A setup's `SitePlacement` defaults to `SiteTransformBasis.Shared` (`IFCExportConfiguration` and `ExportOptionsCache`, `Source/Revit.IFC.Export/Utility/`).

**Measured** (`probes/examples/probe_2218_crs_source.rs`, Measure [46596550041](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46596550041) at `dda92b43`, on the 12 BIM4LCA files and Core Interior; the prediction was registered before the run). The probe lists every setup stored in the JSON form of §4 and counts, over every partition in UTF-16 and UTF-8, the key `GeoRefEPSGCode` and the two markers revit-ifc reads a site's definition by, `ProjectedCoordinateSystem` and `EPSG Code`.

- **Core Interior, the control** (its setup was found by bytes in §4): two setup entries in one partition, both with no code and `SitePlacement` 0 (`Shared`); its export has no map conversion and a shared-coordinates header.
- **All 12 BIM4LCA files** store a setup whose `GeoRefEPSGCode` is `3879` and whose CRS name is `ETRS89.GK25FIN`, the code their exports write as `EPSG:3879`; ten of them also store one naming `3857` (`WGS84.PseudoMercator`). Every setup on them has `SitePlacement` 4, `ProjectInTN`, the "project base point in true north" their exports' headers name (§2).
- On all 13, the key occurs exactly as often as the probe lists setups, so no partition holds it in another form, and neither marker occurs as UTF-16 or UTF-8 text in any partition; with `GeoSite.m_geoCoordinateSystem` empty (§4), no site CRS definition is found in any of them.

**So** the CRS the BIM4LCA exports name is the setup's and is held in the `.rvt` at once: #2218's rule treated those as alternatives, and these files are both. Which stored setup an export used is not in the file. That the BIM4LCA exports used the `3879` setup is inferred (its code and its placement both match), not read, and 10 of the 12 files also store a setup naming `3857`, so a code taken from the file would be a guess on those. rvt-rs writes no map conversion. A site that holds a definition, and what Revit's export takes from it, is in no file read.

## 7. Each stored setup applied by Revit itself (step 2, continued)

**Run.** The office as-built file (`nordic-office-as-built`, `.rvt` sha256 `747120005b4b35c7…`) stores exactly two setups: "IFC4 Bim4LCA", naming `3879`, and "IFC4 Reference View RAVA", naming `3857`, both IFC4 Reference View (`IFCVersion` 25) with `SitePlacement` 4 (Measure [46662034578](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46662034578), the probe at `3a0dc7c5`). Each was applied by Revit 2024 itself (24.3.60.12, Design Automation's `Autodesk.Revit+2024` engine) through ADN's exporter app bundle `ADN-DevTech/aps-revit-ifc-exporter-appbundle` (MIT). The setup went in as its own JSON exactly as the `.rvt` stores it: UTF-16 in `Partitions/425`, at the probe's offsets, read and passed unchanged as the bundle's `userExportSettings.json`. What each export would write was registered before any ran. Six work items ran: two asked for a setup by name and failed, and four passed it as a file, of which three exported and one failed. The exports are kept locally, not committed (sha256 below).

**Two bundle facts first.**
- Release v1.0.0 drops every georeferencing key. Its own copy of `IFCExportConfiguration.cs` has the GeoReference region commented out, and it passes Revit only the properties it declares, so its exports of both setups have no `IfcMapConversion`. Pre-release v1.1.0 (`RevitIfcExporter-debug-2024.zip`, sha256 `cb437fb3…`) passes them.
- Asked for "IFC4 Bim4LCA" by name, once with each version, the bundle reported "Invalid input ExportSettingName" both times. The cause is not read; passing the setup as a file works.

| Setup | Bundle | Result | `IfcProjectedCRS` | `IfcMapConversion` (eastings, northings, height; x axis) | `IfcElementQuantity` |
|---|---|---|---|---|---|
| "IFC4 Bim4LCA" (3879) | v1.0.0 | exported, georeferencing keys dropped | none | none | 12,925 |
| "IFC4 Bim4LCA" (3879) | v1.1.0 | failed 2 min 53 s into the export | | | |
| "IFC4 Reference View RAVA" (3857) | v1.0.0 | exported, georeferencing keys dropped | none | none | 0 |
| "IFC4 Reference View RAVA" (3857) | v1.1.0 | exported | `'EPSG:3857','WGS84 based Mercator (spherical formulation)','WGS84'`, the setup's | 0, 0, 0; (1, 6.1230317691118863E-17) | 0 |
| the published export (IFC 24.0.5.432) | | | `'EPSG:3879','ETRS89 / ETRS-GK25FIN','ETRS89/01'` | 0, 0, 0; (1, 6.1230317691118863E-17) | 12,910 |

- **The 3857 setup is applied, and its numbers equal the published 3879 export's.** Every `IfcMapConversion` number is equal digit for digit. The `IfcSite` placement (origin 0, x axis (0.7623286790906052, 0.64719006870931894, 0)), `RefLatitude`, `RefLongitude` and the model context's `TrueNorth` are equal too, on all three cloud exports. On this file, whose base points sit at the origin (§5), a setup's CRS changes the CRS named and nothing in the map conversion, the site placement or the context. This is read across exporter versions (24.3.60.12 against 24.0.5.432): the same-engine comparison, against the 3879 setup's own cloud export, is not made, because that export failed.
- **Which setup the published export used.** Two independent signs match "IFC4 Bim4LCA" and neither matches "IFC4 Reference View RAVA". The first is its georeferencing group: the code, and the CRS description and datum, which are that setup's strings exactly. The second is base quantities, which only that setup turns on. Both assume the export used one of the two stored setups as saved; that is still an inference. The published export has 12,910 `IfcElementQuantity` and that setup's cloud export 12,925. Their member, wall and space sets are equal in number (`Qto_MemberBaseQuantities` 10,003, `Qto_WallBaseQuantities` 607, `Qto_SpaceBaseQuantities` 308), while their opening sets are not (411 against 435). Both 3857 exports have none. This is one file. The setup an export used is still not in the `.rvt` (§5).
- **The failed export.** Through v1.1.0 the 3879 setup failed partway through: Revit's export returned false. Through v1.0.0 the same setup exported in 4 min 15 s. v1.1.0's `UpdateOptions` passes Revit every setup property it declares as a named option, and v1.0.0 declares neither of these two. So two values went to Revit in the failed run and in none of the three that succeeded: its georeferencing keys, and its exchange requirement, "not defined" (the 3857 run passed `Architecture`). revit-ifc's source at `IFC_v24.3.40`, the last 24.x tag, reads the georeferencing keys only to write them and to check that a code is present (`Exporter.cs`, the context set-up and `ExportIFCMapConversion`), the same steps for both setups. Its export and common projects never read the exchange requirement from the export options, whose value stays "not defined" (`ExportOptionsCache`). The engine runs 24.3.60, so that code is not the code that ran. Base quantities meeting something v1.1.0 now passes, and a one-off failure, are not ruled out either. The bundle's failure processor drops Revit's messages, and the work item does not return Revit's journal, so the cause is not read.
- **Not read.** The published export has 30,691 `IfcPropertySet` and every cloud export 28,598. Both setups name a user-defined property-set file outside the `.rvt`, which the cloud machine does not have. Whether that file, the version gap or something else accounts for the difference is not read. No cloud export writes `CoordinateReference` in `FILE_DESCRIPTION`, where the published one does.

| Export (kept locally) | Bytes | sha256, first 16 hex digits |
|---|---|---|
| "IFC4 Bim4LCA", v1.0.0 | 70,996,312 | `e7be9642ce49c847` |
| "IFC4 Reference View RAVA", v1.0.0 | 62,159,703 | `a8de72ed1b717752` |
| "IFC4 Reference View RAVA", v1.1.0 | 60,321,720 | `0cc8a751a5f010e3` |
| the published export, `ARK_NordicLCA_Office_Concrete_As-Built_Revit.ifc` | 83,761,311 | `b2f530eba8b4424c` |

## 8. Off the origin, and the failed export run again (step 2, continued)

§7's map-conversion numbers are all zero: the office file's base points sit at the origin (§5), so §7 shows only that a setup moves nothing there. Two more things were needed: a file placed away from the origin, and the failed 3879 export run again. Both were registered before they ran (2026-12-01 and 2026-12-02), and ran on 2026-12-05 on the same engine (24.3.60.12) and bundle (v1.1.0).

**Off the origin.**
- **File.** Autodesk's public `racbasicsampleproject.rvt`, 2024 save (19,722,240 bytes, sha256 `bb62c161…`, `research/autodesk-sample-projects.tsv`). Its active location, "Internal" (21748), is turned and offset (Measure [46781465043](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46781465043), `probe_2218_geo_site`): `M`'s first row (0.7986355100472903, 0.6018150231520515), a turn of +37.0°, and `m_or` (89.07790894790304, 10.140540887202249, 0) ft.
- **Setup.** "IFC4 Reference View RAVA" from §7, with only `SitePlacement` set to 3 (`Internal`), its user-defined property sets off and their file name emptied. revit-ifc at `IFC_v24.3.40` (`OptionsUtil.GeoReferenceInformation`) writes, for `Internal`, the internal origin's shared position with the location's turn. The work item fetched the file from Autodesk's download host itself.
- **Prediction.** `IfcMapConversion` eastings and northings equal RE-505's site location `−Mᵀ·m_or` in metres, (−19.823598, −18.808300, 0), within 1e-6 m. Its x axis equals `M`'s first row, within 1e-9.
- **Result.** `IFCMAPCONVERSION(#22,#28,-19.823598066033792,-18.808299659248675,0.,0.79863551004729039,0.6018150231520516,$)`. The shift is 6.6e-8 and 3.4e-7 m from the prediction (which was written to six decimals), and the axis is equal to 1e-16. So the prediction holds: for `Internal`, Revit 2024 writes the site location this report reads and the location's turn.
- **Limits.** This is one file and one placement setting. The other settings (`Project`, `ProjectInTN`, `InternalInTN`, `Site`) are not exported here. The CRS named (`EPSG:3857`) is the borrowed setup's, not the file's. The file the work item fetched was not hashed: it downloaded 19,724,221 bytes, the file's 19,722,240 plus the two small inputs.

**The failed 3879 export.** Three runs were registered in order, each only if the one before failed:
1. The same setup again: failed again, this time 68 s into the export (2 min 53 s the first time).
2. The same setup with base quantities off, nothing else changed: exported.
3. "RAVA" with the 3879 georeferencing strings: not needed, since the second run exported.

The cause is not read. One success with base quantities off does not establish that base quantities are part of it. The same bundle failed twice more tonight, both times inside Revit's export with base quantities off and the off-origin setup above: on Autodesk's `racadvancedsampleproject` 2024 (an access violation in Revit, 74 s in) and on Snowdon Towers Plumbing 2024 (14 s in). Of the eight exports this bundle has run, four have failed. The bundle's failure processor drops Revit's messages, and Revit's journal is not returned. Apart from the access violation, no failure names what went wrong, and that one does not say where.

**The 3879 setup's numbers, same engine.** That second run writes `IFCPROJECTEDCRS('EPSG:3879','ETRS89 / ETRS-GK25FIN','ETRS89/01',…)` and `IFCMAPCONVERSION(#22,#28,0.,0.,0.,1.,6.1230317691118863E-17,$)`. The CRS strings are the published export's, and the map numbers are equal digit for digit to the published export's and to the 3857 setup's cloud export (§7). So on the same engine, the 3879 and 3857 setups write the same map-conversion numbers on this file, under the CRS each names. §7's map-conversion comparison is now made on one engine; the site placement was not re-read on this export.

| Export (kept locally) | Bytes | sha256, first 16 hex digits |
|---|---|---|
| `racbasicsampleproject` 2024, "rvt-rs off-origin Internal", v1.1.0 | 28,666,406 | `cf7608a95fcf0f04` |
| office, "IFC4 Bim4LCA" with base quantities off, v1.1.0 | 63,164,193 | `5f24a16cb7dfd496` |

## Artefacts

The runner's 17 models are fetched by Measure and pinned in `tools/ci/measure-reference-models.sh` and `research/bim4lca-measure.tsv`. The six read only locally (sha256, first 16 hex digits):

| Model | `.rvt` | Revit's export |
|---|---|---|
| 255ribeiro Exemplo_data | `c647c521262860bf` | `42fdb8b0b540ebb9` |
| 255ribeiro modelo_bim | `e06107f54481f408` | `58a6aa2872a818a4` |
| 255ribeiro Projeto1 | `51cf7850843d21c2` | `95f8fc7365db296c` |
| 255ribeiro teste_export_2025 | `73ee5cba253535f9` | `f98dd81b02ccf8ee` |
| Snowdon Towers Architectural | `33271010919acb2a` | `ecfcb04e3e818090` |
| the flowbim.ee house | `eeff78f3d07dc233` | `c9e2986c0f349b3a` |

## Reproduce

```sh
gh workflow run measure.yml --ref main -f ref=ccabc73b3e0de21177744894f1cd5974c294b424 -f base=none -f nordic=true \
  -f models="core-interior re1-architecture nordic-housing-* nordic-office-*" -f scorers=none \
  -f probe=probe_2218_geo_site -f probe_scorer=geo_site_vs_ifc
```

Step 2 (§6):

```sh
gh workflow run measure.yml --ref main -f ref=dda92b431a606eea2f5b316f26233c4c420e112b -f base=none -f nordic=true \
  -f models="nordic-* core-interior" -f scorers=none -f probe=probe_2218_crs_source -f probe_scorer=-
```

Step 2's exports (§7): the setup names come from

```sh
gh workflow run measure.yml --ref main -f ref=3a0dc7c5bbc70417fc20eb9bea44659ea0ae590e -f base=none -f nordic=true \
  -f models=nordic-office-as-built -f scorers=none -f probe=probe_2218_crs_source -f probe_scorer=-
```

and each export needs an Autodesk Platform Services app with Design Automation. Make an app bundle of the bundle's v1.1.0 asset `RevitIfcExporter-debug-2024.zip`. Make an activity on `Autodesk.Revit+2024` that runs `revitcoreconsole.exe /i "$(args[inputFile].path)" /al "$(appbundles[<bundle>].path)"`. Give it the inputs `inputFile` (`input.rvt`), `inputJson` (`params.json`, `{"exportSettingName": "<setup name>", "useExportSettingFile": true}`) and `userExportSettingsFile` (`userExportSettings.json`, the setup's stored JSON), and the zipped output `ifc`.

For §8, the 2024 `rac_basic` save's location was read in Measure [46781465043](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46781465043), which held two more samples. This command repeats that read on the one file, and its probe output is byte-identical to that run's ([47461662171](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47461662171)):

```sh
gh workflow run measure.yml --ref main -f ref=b201137401d3db88f91b2788c472de5c31544fad -f base=none -f samples=true \
  -f models="sample-2024-racbasicsampleproject" -f scorers=none -f probe=probe_2218_geo_site -f probe_scorer=-
```

and each export used the same activity: `inputFile` is Autodesk's download URL from `research/autodesk-sample-projects.tsv` (no headers), and the setup is "IFC4 Reference View RAVA" with `SitePlacement` 3, `ExportUserDefinedPsets` false and `ExportUserDefinedPsetsFileName` empty. The office retry is the "IFC4 Bim4LCA" setup with `ExportBaseQuantities` false.

For a local-only model: build the probe with `gh workflow run probe-binaries.yml --ref <ref> -f probe=probe_2218_geo_site`, run it on the `.rvt`, and run `geo_site_vs_ifc.py` on its output and the model's export.
