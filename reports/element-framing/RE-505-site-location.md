# RE-505: A project's site location and its turn, read by structure, equal Revit's export on 14 models

**Date:** 2026-11-30
**Issues:** #2218 (step 1, and step 2's first reading); requested in Discussion #2216
**Runs:** Measure [46530401453](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46530401453) and [46531032904](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46531032904) at `91b147ae`: `probes/examples/probe_2218_geo_site.rs` with `tools/re/geo_site_vs_ifc.py`, `-f nordic=true -f scorers=none`
**Status:** positive for the latitude, the longitude and the turn on 14 of 14 models; the offsets, the elevation and where a map conversion's CRS comes from are not read (§5).

## 1. The records

Every file read declares, in `Formats/Latest`, the classes `GeoSite`, `GeoLocation` and `ActiveGeoLocationTrackingElement`, and the crate's existing reader (`rvt::research::native_document::extract_graphs`, selected by class) reads their records:

- one `ActiveGeoLocationTrackingElement`, whose `m_activeGeoLocationId` names the active `GeoLocation` and `m_projectGeoLocationId` another, named "Project";
- each `GeoLocation` carries `m_name` and an `InstanceInfo` object: `m_symbolId` names its `GeoSite`, and `m_Trf` is a 3×3 matrix with an origin `m_or`;
- each `GeoSite` holds `m_dLatitude` and `m_dLongitude` in radians, `m_dTimeZone`, `m_dElevation`, the climate fields (`m_dWinterDryBulbTemperature`, `m_ClearnessNumber`, monthly temperatures, `m_weatherStationName`), `m_placeName`, `m_geoCoordinateSystem` and `m_sharedCoordGUID`.

The active `GeoLocation`'s name is the site name Revit's export gives in its header (`CoordinateReference [..., ProjectSite: <name>]`) where it gives one. 2024 Core Interior tests the pointer: it has two named locations on the same `GeoSite`, "Internal" and "DogLake", and the active one is "DogLake", the export's. The "Project" location's `GeoSite` is a place near Boston (42°23′ or 42°24′ N, 71°14′ or 71°15′ W) with an identity transform on every file read.

## 2. Against Revit's export

`geo_site_vs_ifc.py` reads, from the probe's output, the active `GeoLocation`, its transform and its `GeoSite`, and from Revit's export `IfcSite` `RefLatitude`, `RefLongitude` and `RefElevation`, the `IfcSite` placement's location and x axis, the model context's `TrueNorth`, and any `IfcMapConversion`. The angles are turned into degrees, minutes, seconds and millionths of a second, each cut (the export cuts them; it does not round).

| Models | Latitude, longitude | Turn: rvt-rs | Turn: export's `IfcSite` x axis | Origin, map conversion offsets |
|---|---|---:|---:|---|
| 2024 Core Interior | equal | 0° | 0° | 0; no map conversion |
| RE1 Architecture | equal | 0° | 0° | 0; no map conversion |
| BIM4LCA housing, 6 files | equal | −60.631749° | −60.631749° | 0; EPSG:3879, eastings, northings and height 0 |
| BIM4LCA office, 6 files | equal | +40.330079° | +40.330079° | 0; EPSG:3879, eastings, northings and height 0 |

The turns agree within 1.5e-14°, in size and sign, on two buildings with different turns. The office's two terrain files carry the housing's location, and each equals its own export. Every export writes the context's `TrueNorth` as (0, 1) and puts the turn in the site placement, which `tools/re/ifc_common.site_frame` already undoes.

## 3. In the bytes

Read by bytes (`research-tools/2218/` on `refs/archive/2026-11-30/2218-site-scout`), the export's latitude and longitude occur once in each of the 11 local models that have Revit's own export beside them (Revit 2023 to 2026), as two adjacent f64 in one partition, read as the crate reads partitions (each full stored page's 353-byte checksum cut first). The fields after them follow `GeoSite`'s declared order on all 11; the two 2023 saves declare `m_geodeticCoordinatesBasePointType`, `m_sharedCoordGUID` and `m_ownerSymbolId` in that order, the later releases with the owner id first. On RE1 Architecture the active `GeoSite` (ElementId 21747) is a record of the partition's leading chain (RE-35), 135 bytes at byte 412,395 of partition `80`, while its latitude and longitude are at byte 3,515,187, where the reader finds the record's object graph.

## 4. Export setups (step 2, first reading)

revit-ifc saves export setups in the document as `DataStorage` elements, in the current form as JSON under the extensible-storage schema `C2A3E6FE-CE51-4F35-8FF1-20C34567B687` (`Source/Revit.IFC.Export/Utility/IFCExportConfigurationsMap.cs`, `AddSavedConfigurations`; the keys are `IFCExportConfiguration`'s). Four of the 11 local models store setups, six in all. One holds georeferencing keys (`GeoRefEPSGCode` and the CRS's name, description, datum and unit), equal to the `IfcProjectedCRS` its model's export writes; its `SitePlacement` is 1, `Site` in revit-ifc's `SiteTransformBasis` (`Source/Revit.IFC.Common/Enums/CommonEnum.cs`), while that export's header says shared coordinates, so whether the export used this setup is not settled. `GeoSite.m_geoCoordinateSystem` is empty on every file the probe read, the BIM4LCA files included, whose exports name EPSG:3879.

## 5. Not read

- **Offsets and elevation.** The active transform's origin is zero on all 14 models, and so are the BIM4LCA map conversions' eastings, northings and height, so where Revit keeps a non-zero east-west or north-south offset or an elevation is not read. The one local export with a non-zero offset is a held-out model.
- **`GeoSite.m_dElevation`** is 118 to 1,132 on these files, where every export writes `RefElevation` 0; what it is is not read.
- **The CRS of the BIM4LCA exports** (EPSG:3879) is in no `GeoSite` field; whether those models store an export setup is not read.
- **Models without a Revit export,** such as Einhoven: the records are read the same way, but nothing checks them.

## Reproduce

```sh
gh workflow run measure.yml --ref main -f ref=91b147aea15be535ced489467cdd4c180a99d96b -f base=none -f nordic=true \
  -f models="core-interior re1-architecture nordic-housing-* nordic-office-*" -f scorers=none \
  -f probe=probe_2218_geo_site -f probe_scorer=geo_site_vs_ifc
```
