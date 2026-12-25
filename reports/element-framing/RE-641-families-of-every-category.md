# RE-641: a family of any category is written with the class Revit gives it

**Date:** 2026-12-25
**Issues:** #2547 (a project whose security devices are missing), #864 (masses)
**Follows:** RE-33 (elements by the category in their record), RE-239 (the sets with a `Reference`), RE-507 (what decides a framing instance's class), RE-640 (kinds left open)
**Files:** a project of our own with one family of each category, made by Revit 2024, 2025, 2026 and 2027 (local only); Autodesk's `rac_advanced` 2026 with Revit 2026's export of it (local only)
**Probe:** `probes/examples/probe_re641_structural_type.rs`
**Status:** positive. Of the 61 categories that a loadable family can have, 59 have Revit's class, type class and predefined type in files of Revit 2024, 2025 and 2026. A 2027 file differs in one thing on purpose (RE-427). Masses stay out, as before, and a site family is an element of its own where Revit may make it the project's `IfcSite`

## 1. The question

rvt-rs finds elements by the category in their record, and it read only those that some project at hand had shown it. A family of another one was left out. #2547 has an electrical model with 78 security devices, none of them in the export.

Waiting for a project to turn up with each of the rest would take years. Revit can be asked.

## 2. Asking Revit

An add-in of ours, run in Autodesk's cloud, takes the one family of WallanceLee's furniture fixture (Apache-2.0), gives a copy of it each category in turn, places it once, and has Revit's own exporter write the project, as IFC4 Reference View and as plain IFC4. Revit refuses the change for a category that no loadable family can have, such as walls. 61 take it.

Revit 24.3.60.12, 25.5.20.11, 26.5.0.14 and 27.2.0.39 each made such a project and exported it. **All eight exports agree on all 61**: the class, the type's class and the predefined type of both.

22 of the 61 were new to rvt-rs:

| category | class | predefined type |
|---|---|---|
| Medical Equipment | `IfcMedicalDevice` | `NOTDEFINED` |
| Fire Protection | `IfcFireSuppressionTerminal` | `NOTDEFINED` |
| Audio Visual Devices | `IfcAudioVisualAppliance` | `NOTDEFINED` |
| Telephone Devices | `IfcElectricAppliance` | `NOTDEFINED` |
| Nurse Call Devices | `IfcSwitchingDevice` | `NOTDEFINED` |
| Mechanical Control Devices | `IfcController` | `NOTDEFINED` |
| Structural Stiffeners | `IfcPlate` | `NOTDEFINED` |
| MEP Ancillary Framing | `IfcBuildingElementPart` | `NOTDEFINED` |
| Abutments, Bridge Decks | `IfcSlab` | `FLOOR` |
| Piers | `IfcColumn` | `COLUMN` |
| Security Devices, Signage, Temporary Structures, Roads, Bridge Cables, Bearings, Bridge Framing, Vibration Management, Expansion Joints, Structural Tendons, MEP Fabrication Ductwork Stiffeners | `IfcBuildingElementProxy` | `NOTDEFINED` |

Each has the type that goes with its class. One other project at hand has a family of one of them: `rst_advanced` 2019 has two structural stiffeners, and they are `IfcPlate` in Revit 2024's export of it (local only). rvt-rs's exports of the projects that Revit 2024, 2025 and 2026 made have the same class, type class and predefined types on 59 of the 61. On the one by Revit 2027 the elements have no predefined type of their own, only their types do: the later exporters of that release write it so (RE-427).

Pipe Accessories (`IfcValve`) and Fire Alarm Devices (`IfcAlarm`) were written without a predefined type, and have `NOTDEFINED` now.

## 3. The type's name in the common sets

Revit writes the type's name as the `Reference` of the sets that apply to a class, and rvt-rs does so in each set that an export of Revit's confirms. The exports by Revit 2024, 2025 and 2027 confirm eight more (that by Revit 2026 has no property sets, which is how the cloud runs that release): those of alarms, audiovisual appliances, cable carrier fittings, controllers, medical devices, switching devices, transport elements and valves. Two of them are in Revit's exports of other projects too: a cable carrier fitting's on all 364 of `rme_basic` 2024, `rme_advanced` 2024 and Snowdon Towers Electrical, and a transport element's on Snowdon Towers' two lifts (local only).

System furniture has `Pset_EnvironmentalImpactIndicators.Reference` again. RE-352 left it out because Revit 2017's export of `rac_basic` had no such set on its three. That exporter wrote the set on nothing, and Revit 2024's has it on the same three.

## 4. Framing that isn't a beam

A family of the Structural Framing category that was placed as an ordinary object, not as a beam or a brace, is an `IfcBuildingElementProxy`. Autodesk's open-source exporter starts from the category's own class, a proxy, and makes a beam or a member of what was placed as one (revit-ifc, `ExporterUtil.OverrideExportTypeForStructuralFamilies`, CLEANROOM.md source 5, read and cited, not copied).

The instance's record says which it is: `m_structType` and `m_structUsage` are both 0. All four releases write the one of our project so, and Revit 26.5 the one framing instance of `rac_advanced` 2026 that has them, a curved beam (local only). Every other framing instance of 30 samples and four public models has `m_structType` 1.

The rule holds for files from Revit 2024 on. Revit 2015's own export of BIMcollab's structural example, which is held out, has 91 such instances as `IfcBeam`, and no export says what a later Revit makes of one in a file from before 2024.

## 5. Left out

- **Masses.** Revit 24.3 and later write a mass as a proxy by default. The public exports of the same projects by Revit 2018 and 2021 have none, and neither have those of the BIM4LCA buildings. The exporters disagree, so masses stay out unless the project gives one an "Export to IFC As" value (#864).
- **A site family** in a project without terrain is the project's `IfcSite` in Revit 26.5's export and a further `IfcSite` in 24.3's. rvt-rs writes it as an `IfcGeographicElement`, as Revit does once a project has a site.
- **What isn't a family.** MEP fabrication parts, flexible pipes, fascias, soffits, duct linings, rebar couplers, curtain systems, parts and placeholders have records of their own kinds and are still not read.
- **Quantities.** Revit gives a proxy its `NetSurfaceArea`, a column its sections and areas, and a fitting its length and areas from the family's shape. rvt-rs has the volumes.
