# RE-591: before Revit 2023 an element's class and type are set by the user's own parameters

**Date:** 2026-12-24
**Issues:** #1695 (furniture of Revit 2022 and earlier has no `PredefinedType`); corrects RE-472 (which looked for parameters those releases don't have) and follows RE-45 and RE-419
**Files:** `corpus/original-furniture-2020`, two projects that @WallanceLee made in Revit 2020 for this, with Revit's own IFC4 export of each (Apache-2.0, #2496)
**Reader:** `src/research/partition_schema_mvp/parameters.rs` (`attach_named_export_parameters`)
**Status:** exported by default. `tests/export_parameters_before_2023.rs` holds every element and type of the two files to Revit's export

## 1. Which parameters

Revit 2023 added "Export to IFC As" and "IFC Predefined Type" as built-in parameters (Autodesk's What's New page for that release). Until then a user adds shared parameters of their own for it, and Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5) finds them by name: `IfcExportAs` for the class and `IfcExportType` for the predefined type, or `IfcType`, its older name (`ExporterUtil.GetExportType`). Case and spaces don't count. It asks the element first and then its type.

RE-472 searched 45 files of Revit 2015 to 2023 for the ids of the four built-in ones. Those releases don't have them, so its zero says nothing of a user's own.

## 2. What they do

The two files hold the same six pieces of furniture. In one the parameters are on the elements, and in the other on their types, where only the fourth is set. Revit 2020's exporter 20.0.0.377 writes:

| set | class | `PredefinedType` | its type's |
|---|---|---|---|
| nothing | `IfcFurniture` | `NOTDEFINED` | `NOTDEFINED` |
| `IfcExportType` = `CHAIR` | `IfcFurniture` | `CHAIR` | `CHAIR` |
| `IfcExportAs` = `IfcFurniture`, `IfcExportType` = `CHAIR` | `IfcFurniture` | `CHAIR` | `CHAIR` |
| `IfcFurniture` and `BED`, on the type | `IfcFurniture` | `BED` | `BED` |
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

A roof of sloped glazing can have no element record of its own (RE-571). rvt-rs added such a roof after the parameters were read, so it got no type, and no `IsExternal`. Now it's added before, as on Revit 2024 and later. A held-out office from Revit 2022 has one, and both values are Revit's there. No other export moved (Measure run [51516281226](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51516281226)).

## 4. Measured

Elements and type objects with Revit's class and `PredefinedType`, on the two files:

| the parameters are on | elements, before | now | types, before | now |
|---|---:|---:|---:|---:|
| the elements | 0 of 6 | 6 of 6 | 2 of 6 | 6 of 6 |
| their types | 0 of 6 | 6 of 6 | 5 of 6 | 6 of 6 |

In the full Measure the held-out files of Revit 2020 to 2022 get theirs (counts only): 12 of 12 pieces of furniture, 2 of 2 railings and 3 of 4 roofs have Revit's `NOTDEFINED`, where none had. The fourth roof is one of sloped glazing that no element record draws (RE-571), and rvt-rs adds it after the parameters are read. Nothing else moves by this ([run 51494321288](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51494321288)).

None of 16 files of Revit 2015 to 2023 that were searched here defines one of the three names (Autodesk's old samples, Einhoven and BIM-Speed's Vitoria), so no other file shows a value.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/predefined_types_vs_ifc.py rvt-rs.ifc revit.ifc
```
