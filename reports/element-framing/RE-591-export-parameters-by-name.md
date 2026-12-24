# RE-591: before Revit 2023 an element's class and type are set by the user's own parameters

**Date:** 2026-12-24
**Issues:** #1695 (furniture of Revit 2022 and earlier has no `PredefinedType`); corrects RE-472 (which looked for parameters those releases don't have) and follows RE-45 and RE-419
**Reader:** `src/research/partition_schema_mvp/parameters.rs` (`attach_named_export_parameters`)
**Status:** NAMEDSTATUS

## 1. Which parameters

Revit 2023 added "Export to IFC As" and "IFC Predefined Type" as built-in parameters (Autodesk's What's New page for that release). Until then a user adds shared parameters of their own for it, and Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5) finds them by name: `IfcExportAs` for the class and `IfcExportType` for the predefined type, or `IfcType`, its older name (`ExporterUtil.GetExportType`). Case and spaces don't count. It asks the element first and then its type.

RE-472 searched 45 files of Revit 2015 to 2023 for the ids of the four built-in ones. Those releases don't have them, so its zero says nothing of a user's own.

## 2. What they do

@WallanceLee set them on a chair in Revit 2020, one case after another, and exported each with exporter 20.0.0.377 ([#1695](https://github.com/DrunkOnJava/rvt-rs/issues/1695#issuecomment-8015087038)):

| set | class | `PredefinedType` | its type's |
|---|---|---|---|
| nothing | `IfcFurniture` | `NOTDEFINED` | `NOTDEFINED` |
| `IfcExportType` = `CHAIR` on the element | `IfcFurniture` | `CHAIR` | `CHAIR` |
| and `IfcExportAs` = `IfcFurniture` | `IfcFurniture` | `CHAIR` | `CHAIR` |
| `IfcFurniture` and `BED` on the type | `IfcFurniture` | `BED` | `BED` |
| `IfcExportAs` = `IfcFurniture.SHELF` | `IfcFurniture` | `SHELF` | `SHELF` |
| `IfcExportAs` = `IfcBuildingElementProxy` | that | none | `NOTDEFINED` |

The values are saved as text, in the element's `ParamValueSetAString`, by the parameter's id.

The exporter's source says the same at `IFC_v20.0.0`. From `IFC_v20.3.3.0` to `IFC_v22.7.0` an `IfcExportType` without an `IfcExportAs` is lost: the category's own default is written over it. The exporters for Revit 2023 and later take a predefined type by itself again. rvt-rs does, too.

## 3. What's read

`native_element_parameters` reads an element's and its type's saved parameters on Revit 2015 to 2023 by their names already (RE-281, RE-283). On 2015 to 2022 the same pass takes these three. The class goes through the table of the ones measured (`category_map::EXPORT_OVERRIDE_TARGETS`), to which this adds a proxy for a piece of furniture.

Now that a type can be read, an element without one is known to have none, and gets Revit's default. `NOTDEFINED` is what Revit writes there:

| | furniture | railings | roofs |
|---|---:|---:|---:|
| Revit 2022's own exports of the held-out house and office | 12 of 12 | 2 of 2 | 1 of 1 |
| Revit 2024's exports of a later save of `rac_basic` and `rme_basic` (local only), for the elements of the older ones | 32 of 32 | 24 of 24 | 2 of 2 |

Proxies stay without one: Revit 2024 writes `NOTDEFINED` on them, but Revit 2020 wrote none in the last case above.

Revit 2023 isn't included. Its built-in parameters aren't read yet, since no file here sets one.

## 4. Measured

NAMEDTABLE

None of 16 files of Revit 2015 to 2023 that were searched here defines one of the three names (Autodesk's old samples, Einhoven and BIM-Speed's Vitoria), so none can show a value.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/predefined_types_vs_ifc.py rvt-rs.ifc revit.ifc
```
