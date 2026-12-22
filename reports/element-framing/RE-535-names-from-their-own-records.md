# RE-535: the names of electrical equipment, sketched stairs and model text

**Date:** 2026-12-22
**Issues:** follows RE-38 (`Family:Type:ElementId`), RE-79 (electrical equipment, whose name was left out), RE-67 (model text) and RE-534 (a stair drawn as a sketch)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (Revit 2024 saves), Snowdon Towers Electrical (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic`, Revit 2026's of the others
**Probe:** `probes/examples/probe_native_records.rs` (prints any record by ElementId)
**Status:** positive for all but one kind of equipment, which keeps no name

## 1. What was missing

Revit names an element `Family:Type:ElementId`, and a panel by its panel name in place of the type: `M_Lighting and Appliance Panelboard - 208V MLO - Surface:EP-2:471580`. rvt-rs knew that from RE1 Electrical (RE-79) but not where the panel name is, so every piece of electrical equipment was `ElectricalEquipment-471580`. On the same files eight stairs were `Stair-576198` and a model text `GenericModel-577821`. Those 38 were the last elements of `rme_basic` without Revit's name.

## 2. A panel's name

It is a saved built-in parameter of the element's own record, `-1140078`. What Revit's exports make of it, by ElementId:

| the element's record | Revit's name | Snowdon Towers Electrical | `rme_basic`, `rme_advanced` | RE1 Electrical |
|---|---|---:|---:|---:|
| has a panel name | `Family:<Panel Name>:ElementId` | 55 of 55 | 29 of 29 each | 1 of 1 |
| its family defines Panel Name itself | the same, by the family's value | | | 2 of 2 |
| has none, and is on no distribution system | `Family:Type:ElementId` | 140 of 140 | | |
| has none, and is on one (`-1140064`) | `Family:<Type>, <voltages>, <phase>, <wires>, <configuration>:ElementId` | 5 of 5 | | |

A family can define Panel Name as a parameter of its own, among its `FamilyParams`. Then the family's value counts: the one in the element's record, or else the default in its type's. What is saved beside it doesn't. On RE1 Electrical the control panel 872430 has `BAS-1` saved and the default `BAS`, and Revit names it `260900-BAS:BAS:872430`. The fire panel 925565 has its own value, `FirePanel`, and nothing saved.

The last kind is five battery cabinets and inverters, `PV Battery Cabinet:36"x26.5", 277 V/480 V, Three Phase, 4 Wires, Wye:1431243`. How Revit words a distribution system isn't read, so they keep the name they had. `ObjectType` and `Reference` name the type, as before.

## 3. A sketched stair and model text

Each names its type in its own record, as a pipe does (RE-240):

| element | its record | names its type in | Revit's name |
|---|---|---|---|
| a stair drawn as a sketch | `Stairs` | `m_stairsAttrId`, a `StairsAttributes` | `Stair:Massiv - Stufen Naturstein:576198` |
| model text | `Text3dElem` | `m_attrId`, a `Text3dAttrSymbol` | `Model Text:Logo:577821` |

RE-67 found a model text's type by its font, on Revit 2024 alone. This reads it on every release.

## 4. What it gives

Names that weren't Revit's and are now:

| model | names |
|---|---:|
| `rme_basic`, `rme_advanced` | 38 each, the last ones |
| Snowdon Towers Electrical (local only) | 195 of 200 |
| BIM4LCA office, each of four files | 52 |
| BIM4LCA housing, each of four files | 41 |
| RE1 Electrical | 3, the last ones |
| three held-out projects | 13, 6 and 2, all that were left on proxies |

No name that was Revit's changed.

The full measurement of this with six other changes ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50999479655)) has no more property values that differ from Revit's than before, 33, and passes the gates between saves of one project.
