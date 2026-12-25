# RE-640: the kind Revit writes where a project leaves it open

**Date:** 2026-12-25
**Issues:** #2547 (the project whose report started the comparison), #1840 (type objects)
**Follows:** RE-419 (furniture and roofs left open), RE-427 (Revit 2027), RE-622 (a gutter's type)
**Files and exports:** the BIM4LCA models with Revit's own exports (CC BY-SA 4.0); Autodesk's samples and Snowdon Towers with exports by Revit 2024 to 2027 (local only); a truss project with Revit 2024's export (local only)
**Status:** positive. On KINDMODELS

## 1. The question

An IFC element has a `PredefinedType`, its kind, and so has its type object. Where neither the element nor its Revit type sets one, Revit's exporter writes something of its own, and that depends on the class. rvt-rs had worked it out for eight classes, one at a time. This compares every element of every model at hand by its Tag: the element's class and kind, and its type's.

## 2. What was off

- **Lamps, ducts, pipes and the like.** Revit writes `NOTDEFINED` on light fixtures, system furniture, electric appliances, transport elements, fire suppression terminals, air terminals, duct and pipe segments and fittings, and cable carrier fittings. rvt-rs wrote nothing. So does every IFC4 export at hand by Revit 24.0 to 26.5. The exporters of 2017 and 2019 wrote nothing, and the later ones of Revit 2027 don't either (RE-427), so files of Revit 2024, 2025 and 2026 have it. The classes that RE-641 adds follow the same rule.
- **Wall types.** The type of a basic wall left open is `STANDARD`, while the wall itself is `NOTDEFINED`. On Snowdon Towers that's all 1,061 of them, and on the truss project all 42. The type of a wall by face or of a family's wall is `NOTDEFINED`: 17 of 17 on Snowdon Towers. An `IfcWallType`'s GlobalId is hashed from its kind, among other things, and so those types have Revit's GlobalId now.
- **System furniture** had no type object. It has an `IfcSystemFurnitureElementType` now.
- **Slab edges** had none either. Their record, a `SweepHost`, names an `EdgeSlabAttr` in `m_typeId`, as a gutter's names a `GutterAttr` (RE-622).

## 3. Measured

Elements in both exports by Tag, and those whose class, kind, type class and type's kind are all Revit's, before and now:

KINDTABLE

## 4. What's left

- **Joists and purlins.** Snowdon Towers Structural was exported by Revit 2026, which tells joists and purlins from beams (RE-507). Revit 2024, which saved the file, doesn't.
- **Railings and ramps.** Revit 24.3 and later give a railing a type object and 24.0, which exported the BIM4LCA models, doesn't. rvt-rs does as the later one.
- **The upper copies of a multistorey stair.** On `rac_advanced` five stairs repeat on the next storey, with their flights, landings, stringers and railings, and rvt-rs writes each once (ISSUEMULTI).
- **Three glazed roofs** of `rac_advanced` are `IfcRoof` typed by `IfcCurtainWallType` in Revit's export. IFC4 doesn't allow that pair, and rvt-rs types them by `IfcRoofType`.
- **Eight wall sweeps** that belong to a wall's type, on `rac_advanced`, have a type of their own in Revit's export and none in rvt-rs's.
