# RE-640: the kind Revit writes where a project leaves it open

**Date:** 2026-12-25
**Issues:** #2547 (the project whose report started the comparison), #1840 (type objects)
**Follows:** RE-419 (furniture and roofs left open), RE-427 (Revit 2027), RE-622 (a gutter's type)
**Files and exports:** the BIM4LCA models with Revit's own exports (CC BY-SA 4.0); Autodesk's samples and Snowdon Towers with exports by Revit 2024 to 2027 (local only); a truss project with Revit 2024's export (local only)
**Status:** positive. On fourteen models 68,249 of 69,282 elements have the class, kind, type class and type's kind of Revit's export, where 55,771 had

## 1. The question

An IFC element has a `PredefinedType`, its kind, and so has its type object. Where neither the element nor its Revit type sets one, Revit's exporter writes something of its own, and that depends on the class. rvt-rs had worked it out for eight classes, one at a time. This compares every element of every model at hand by its Tag: the element's class and kind, and its type's.

## 2. What was off

- **Lamps, ducts, pipes and the like.** Revit writes `NOTDEFINED` on light fixtures, system furniture, electric appliances, transport elements, fire suppression terminals, air terminals, duct and pipe segments and fittings, and cable carrier fittings. rvt-rs wrote nothing. So does every IFC4 export at hand by Revit 24.0 to 26.5. The exporters of 2017 and 2019 wrote nothing, and the later ones of Revit 2027 don't either (RE-427), so files of Revit 2024, 2025 and 2026 have it. The classes that RE-641 adds follow the same rule.
- **Wall types.** The type of a basic wall left open is `STANDARD`, while the wall itself is `NOTDEFINED`. On Snowdon Towers that's all 1,061 of them, and on the truss project all 42. The type of a wall by face or of a family's wall is `NOTDEFINED`: 17 of 17 on Snowdon Towers. An `IfcWallType`'s GlobalId is hashed from its kind, among other things, and so those types have Revit's GlobalId now. That holds for the exporters of Revit 2022 to 2026 only, by their IFC4 exports:

  | Exported by Revit | Basic walls' types | |
  |---|---|---|
  | 2017 | 8 of 8 `NOTDEFINED` | `rac_basic` 2018, a public export |
  | 2019 | 12 of 12 `NOTDEFINED` | `corpus/original-walls-2019` |
  | 2020 | 19 of 19 `NOTDEFINED` | Frigento, held out |
  | 2021 | 3 of 3 `NOTDEFINED` | Warmond, held out, and through another tool after Revit |
  | 2022, 2024, 2025, 2026 | 4 of 4 `STANDARD` each | a house and an office, held out |
  | 2027 | 4 of 4 `NOTDEFINED` | the same house and office |

  The first version of this rule wrote `STANDARD` on every release. The held-out counts showed that it was wrong, first on 2027 and then on 2020 and 2021. A 2023 file gets `STANDARD`, as its neighbours do: no export by Revit 2023 itself is at hand. rvt-rs goes by the release that saved the file, so the six basic wall types of `rst_advanced` 2019 are `NOTDEFINED`, though the export at hand, which Revit 24.3 made, has `STANDARD`.

  IFC2X3 exports are counted apart. The two at hand by Revit 2018 and 2021 have `STANDARD` on all 14 of their wall types.
- **System furniture** had no type object. It has an `IfcSystemFurnitureElementType` now.
- **Slab edges** had none either. Their record, a `SweepHost`, names an `EdgeSlabAttr` in `m_typeId`, as a gutter's names a `GutterAttr` (RE-622).

## 3. Measured

Elements in both exports by Tag, and those whose class, kind, type class and type's kind are all Revit's, before and now:

| model | exported by Revit | in both | before | now |
|---|---|---:|---:|---:|
| a truss project (2024) | 24.3 | 7,428 | 7,428 | 7,428 |
| `rac_basic` 2024 | 24.3 | 453 | 393 | 453 |
| `rst_basic` 2024 | 24.3 | 4,150 | 4,141 | 4,150 |
| `rme_basic` 2024 | 24.3 | 6,832 | 3,263 | 6,820 |
| `rac_advanced` 2026 | 26.5 | 5,634 | 5,364 | 5,554 |
| Snowdon Towers Electrical 2024 | 26.5 | 2,428 | 1,465 | 2,428 |
| Snowdon Towers HVAC 2024 | 26.5 | 2,627 | 68 | 2,627 |
| `rme_advanced` 2024 | 26.5 | 6,804 | 3,265 | 6,792 |
| `rst_advanced` 2019 | 24.3 | 922 | 914 | 914 |
| Snowdon Towers Structural 2024 | 26.5 | 1,311 | 626 | 684 |
| Snowdon Towers Architectural 2024 | 24.0 | 6,031 | 4,335 | 5,871 |
| BIM4LCA housing, concrete, as built | 24.0 | 1,433 | 1,385 | 1,385 |
| BIM4LCA office, concrete, as built | 24.0 | 12,667 | 12,623 | 12,625 |
| BIM4LCA office, timber, as built | 24.0 | 10,562 | 10,501 | 10,518 |
| **all** | | **69,282** | **55,771** | **68,249** |

The BIM4LCA models are public. The other exports are local only. A stair and its parts that repeat have one Tag on every storey, and so do a roof and its slab: they are paired as sets.

## 4. What's left

- **Joists and purlins.** Snowdon Towers Structural was exported by Revit 2026, which tells joists and purlins from beams (RE-507). Revit 2024, which saved the file, doesn't.
- **Railings, ramps and some roofs.** Revit 24.3 and later give them a type object, and 24.0, which exported the BIM4LCA models and Snowdon Towers Architectural, doesn't. rvt-rs does as the later one.
- **The upper copies of a multistorey stair.** On `rac_advanced` five stairs repeat on the next storey, with their flights, landings, stringers and railings, and rvt-rs writes each once (#1977).
- **Three glazed roofs** of `rac_advanced` are `IfcRoof` typed by `IfcCurtainWallType` in Revit's export. IFC4 doesn't allow that pair, and rvt-rs types them by `IfcRoofType`.
- **Eight wall sweeps** that belong to a wall's type, on `rac_advanced`, have a type of their own in Revit's export and none in rvt-rs's.
