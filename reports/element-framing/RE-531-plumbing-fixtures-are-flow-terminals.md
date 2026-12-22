# RE-531: a plumbing fixture is an `IfcFlowTerminal` unless its family says otherwise

**Date:** 2026-12-22
**Issue:** #792 (fixture 3095244 of the BIM4LCA office); follows RE-190 (the "Export to IFC As" values Revit's export acts on)
**Artefacts and reference exports, all IFC4:** Autodesk's `rme_basic` and Snowdon Towers Plumbing by Revit 2024, `rme_advanced` and `rac_basic` by Revit 2026 (2024 saves; exports by Autodesk's cloud Revit, kept local); Snowdon Towers Architectural by a desktop Revit 2024 (kept local); the BIM4LCA office, concrete, as built, by Revit 24.0.5 (CC BY-SA 4.0)
**Status:** positive

## The question

rvt-rs wrote a family instance of the Plumbing Fixtures category as an `IfcSanitaryTerminal`. On the BIM4LCA office Revit's export does so for 144 of 145, and writes one, sink 3095244, as an `IfcFlowTerminal`. Every field of its records, its type's and its family's was compared with its peers' in October. Nothing set it apart.

## The answer

The one is the rule, and the 144 are the exceptions. In the other five exports every plumbing fixture is an `IfcFlowTerminal`:

| file | plumbing fixtures | `IfcFlowTerminal` | `IfcSanitaryTerminal` |
|---|---:|---:|---:|
| `rme_basic` | 11 | 11 | 0 |
| `rme_advanced` | 11 | 11 | 0 |
| `rac_basic` | 9 | 9 | 0 |
| Snowdon Towers Plumbing | 179 | 179 | 0 |
| Snowdon Towers Architectural | 134 | 134 | 0 |
| BIM4LCA office, as built | 145 | 1 | 144 |

It is Revit's default for the category, as Autodesk's published table of defaults for Revit 2027 lists it too. The office's 144 carry `IfcSanitaryTerminal` as their own "Export to IFC As" value or their type's, and the sink carries none.

Revit types each such fixture by an `IfcDistributionElementType`, which has no `PredefinedType`, and gives it `Pset_EnvironmentalImpactIndicators.Reference` and no `Pset_SanitaryTerminalTypeCommon`. So does rvt-rs now, on every release.

RESULT
