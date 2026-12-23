# RE-531: a plumbing fixture is an `IfcFlowTerminal` unless its family says otherwise

**Date:** 2026-12-22
**Issue:** #792 (fixture 3095244 of the BIM4LCA office); follows RE-190 (the "Export to IFC As" values Revit's export acts on)
**Artefacts and reference exports, all IFC4:** Autodesk's `rme_basic` and Snowdon Towers Plumbing by Revit 2024, `rme_advanced` and `rac_basic` by Revit 2026 (2024 saves; exports by Autodesk's cloud Revit, kept local); Snowdon Towers Architectural by a desktop Revit 2024 (kept local); the BIM4LCA office, concrete, as built, by Revit 24.0.5 (CC BY-SA 4.0)
**Status:** positive

## The question

rvt-rs wrote a family instance of the Plumbing Fixtures category that names no class as an `IfcSanitaryTerminal`. On the BIM4LCA office Revit's export writes one such fixture, sink 3095244, as an `IfcFlowTerminal`, beside 129 that are `IfcSanitaryTerminal`. Every field of its records, its type's and its family's was compared with its peers' in October. Nothing set it apart.

## The answer

The one is the rule, and the others are the exceptions. In the other five exports every plumbing fixture is an `IfcFlowTerminal`:

| file | plumbing fixtures | `IfcFlowTerminal` | `IfcSanitaryTerminal` | `IfcWasteTerminal` |
|---|---:|---:|---:|---:|
| `rme_basic` | 11 | 11 | 0 | 0 |
| `rme_advanced` | 11 | 11 | 0 | 0 |
| `rac_basic` | 9 | 9 | 0 | 0 |
| Snowdon Towers Plumbing | 179 | 179 | 0 | 0 |
| Snowdon Towers Architectural | 134 | 134 | 0 | 0 |
| BIM4LCA office, as built | 208 | 1 | 129 | 78 |

It is Revit's default for the category, as Autodesk's published table of defaults for Revit 2027 lists it too. On the office the other 207 name a class themselves: each has an "Export to IFC As" value, its own or its type's. That shows in the result below, where the default has changed and all 207 keep their class. The sink names none. (15 more `IfcSanitaryTerminal` of the office are casework with such a value.)

Revit types each such fixture by an `IfcDistributionElementType`, which has no `PredefinedType`, and gives it `Pset_EnvironmentalImpactIndicators.Reference` and no `Pset_SanitaryTerminalTypeCommon`. So does rvt-rs now, on every release.

## What it gives

Run [50976746740](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50976746740), and the kept exports held to Revit's locally:

- All 345 have Revit's class, GlobalId and name, and a type of Revit's class and GlobalId. No other element changes class.
- On the office every element now has Revit's class. The sink loses `Pset_SanitaryTerminalTypeCommon.Reference`, the one property value rvt-rs wrote there on an element of Revit's that Revit does not (#792).
- RE1 Architecture's 7 fixtures and RE1 Plumbing's 6, whose Revit exports are IFC2X3, are `IfcFlowTerminal` in both too.

The scorer counts 13 values fewer as equal on those two. Revit's IFC2X3 exports write the type's name in `Pset_DistributionFlowElementCommon.Reference`, a set IFC4 doesn't have, and rvt-rs's `Pset_SanitaryTerminalTypeCommon.Reference` had been held to it. In the IFC4 exports above Revit writes neither on an `IfcFlowTerminal`.

One value was nearly lost with the change. A type's `Pset_ManufacturerTypeInformation` was kept under `<entity>Type`, and the writer looks for it under the entity it writes, so RE1 Plumbing's 5 manufacturers went missing. Both now ask the same function, which also covers gutters, typed by an `IfcPipeSegmentType`.

## Where the family says otherwise

A Revit 2026 house measured as a held-out project has six plumbing fixtures, and Revit's export writes all six as `IfcSanitaryTerminal`. That looked like a counter-example, and isn't one: their families name the class among their own parameters, which rvt-rs didn't read. It does since RE-536, and the six have Revit's class and predefined type.

## What is left

The office's building-permit model has one column Revit's export leaves out (#792).
