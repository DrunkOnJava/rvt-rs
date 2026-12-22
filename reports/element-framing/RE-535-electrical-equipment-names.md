# RE-535: electrical equipment is named by its panel name

**Date:** 2026-12-22
**Issues:** follows RE-38 (`Family:Type:ElementId`) and RE-79 (electrical equipment, whose name was left out)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (Revit 2024 saves), Snowdon Towers Electrical (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic`, Revit 2026's of the others
**Status:** positive for all but one kind, which keeps no name

## 1. What was missing

Revit names an element `Family:Type:ElementId`, and a panel by its panel name in place of the type: `M_Lighting and Appliance Panelboard - 208V MLO - Surface:EP-2:471580`. rvt-rs knew that from RE1 Electrical (RE-79) but not where the panel name is, so every piece of electrical equipment was `ElectricalEquipment-471580`.

## 2. Where it is

The panel name is a saved built-in parameter of the element's own record, `-1140078`. What Revit's exports make of it, by ElementId:

| the element's record | Revit's name | Snowdon Towers Electrical | `rme_advanced` |
|---|---|---:|---:|
| has a panel name | `Family:<Panel Name>:ElementId` | 55 of 55 | 29 of 29 |
| has none, and is on no distribution system | `Family:Type:ElementId` | 140 of 140 | |
| has none, and is on one (`-1140064`) | `Family:<Type>, <voltages>, <phase>, <wires>, <configuration>:ElementId` | 5 of 5 | |

The last kind is five battery cabinets, `PV Battery Cabinet:36"x26.5", 277 V/480 V, Three Phase, 4 Wires, Wye:1431243`. How Revit words a distribution system isn't read, so they keep the name they had. `ObjectType` and `Reference` name the type, as before.

## 3. What it gives

RESULT
