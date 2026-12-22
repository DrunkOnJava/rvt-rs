# RE-540: an element can store its own GlobalId

**Date:** 2026-12-22
**Issues:** follows RE-48 (an element's GlobalId from its episode and ElementId), #878 (the ones the project and its Levels store)
**Artefacts:** Snowdon Towers HVAC, Electrical and Plumbing (Revit 2024), as `research/autodesk-sample-projects.tsv` pins them; BIM4LCA housing (concrete and timber, Revit 2024, CC BY-SA 4.0)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of Snowdon Towers, kept local: Revit 2024's of Plumbing, Revit 2026's of the others. BIM4LCA's own
**Probe:** `probes/examples/probe_native_records.rs --class RbsDuctCurve` (and the other classes below)
**Status:** positive. Every element of the six files has Revit's GlobalId

## 1. What was wrong

Revit makes an element's GlobalId from the episode it was created in and its ElementId (RE-48), and so does rvt-rs. On three projects 121 pipes, ducts and conduits had another:

| file | elements both exports hold | with a GlobalId that isn't Revit's |
|---|---:|---:|
| Snowdon Towers HVAC | 2,627 | 14 ducts |
| Snowdon Towers Electrical | 2,423 | 5 conduits |
| Snowdon Towers Plumbing | 6,414 | 99 pipes, 3 ducts |

## 2. Where it is

Revit's exporter can write the GlobalId back into the element, in a built-in parameter, `IFC_GUID` (-1019000). On its next export it reads that first (revit-ifc `GUIDUtil.cs`, CLEANROOM.md source 5).

Split a pipe and both halves keep the parameter, with one value: the whole pipe's. So a stored GlobalId isn't always the element's. Of these ducts, conduits, pipes and fittings 453 hold one, and Revit writes it for 121.

The exporter's rule is that a GlobalId already given isn't given again. It meets elements in the order of their ids, so the first one that holds a value has it, and the others have their own as before. If the element the value came from is still there, it has the lower id and keeps it.

An element whose own is taken in that way, by a copy with a lower id, would get a random one from Revit. rvt-rs derives one, so that no GlobalId is written twice. None of these files has such an element.

By that rule every one of the 11,464 elements has Revit's GlobalId, the 453 with a stored one among them.

- A curtain wall's is never read: the exporter doesn't store one on it.
- A type can store one too (`IFC_TYPE_GUID`). No type of these files does, so it isn't read.

## 3. What it gives

Elements both exports hold, and how many of them have Revit's GlobalId:

| file | elements | before | after |
|---|---:|---:|---:|
| Snowdon Towers HVAC | 2,627 | 2,613 | 2,627 |
| Snowdon Towers Electrical | 2,423 | 2,418 | 2,423 |
| Snowdon Towers Plumbing | 6,414 | 6,312 | 6,414 |
| Snowdon Towers Structural | 1,247 | 1,247 | 1,247 |

These had no part in the rule ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51010894527)). On the BIM4LCA housing 3, 3 and 2 elements of three files had another GlobalId than Revit's, and now none has:

| file | elements | with Revit's GlobalId, before | after |
|---|---:|---:|---:|
| concrete, as built | 1,430 | 1,427 | 1,430 |
| concrete, permit | 1,386 | 1,383 | 1,386 |
| timber, permit | 1,579 | 1,577 | 1,579 |

No property value moves against Revit's in that run, and it passes the gates between saves of one project.

## 4. What is left

Revit 2015 to 2023: rvt-rs reads none of an element's IFC parameters there (RE-417), this one included.
