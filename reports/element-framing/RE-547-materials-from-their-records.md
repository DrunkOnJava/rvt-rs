# RE-547: a material's name and colour from its own record, and an element's own Structural Material

**Date:** 2026-12-22
**Issues:** #2426 (a contributor's Revit 2019 project, where one material without a name accounts for 704 of 827 differences); follows RE-53, RE-58 and RE-113 (names and colours by byte pattern), RE-82 (a type's material map) and RE-200 (an instance's material parameters)
**Artefacts:** 47 files of 2015 to 2027: Autodesk's public samples (pinned in `research/autodesk-sample-projects.tsv`), Snowdon Towers, the RE1 models, Core Interior, 255ribeiro's four, BIM-Speed's Vitoria and BIMcollab's structural example. Revit's own IFC exports of 16 of them, those of Autodesk's samples and of Snowdon local only. And the BIM4LCA office and housing, as built in concrete, with Revit's exports
**Probe:** `probes/examples/probe_re547_materials.rs`, counts only. **Scorers:** `tools/re/element_materials_vs_ifc.py`, `tools/re/material_colours_vs_ifc.py`
**Status:** Positive. On Autodesk's `rst_advanced` 919 of 920 elements have Revit's materials, from 288, and on `rst_basic` 813 of 816, from 596. No element of the 18 files with an export that had them lost them.

## 1. What was missing

rvt-rs found a material's name and colour by the bytes around them, and missed some. By 0.29.0:

| file | materials | without a name |
|---|---:|---:|
| `rst_advanced` 2015 | 194 | 146 |
| `rst_advanced` 2019 | 196 | 76 |
| Snowdon Towers Structural | 113 | 34 |
| `rst_basic` 2024 to 2027 | 93 | 6 |
| Vitoria 2018; `modelo_bim` 2023; `rst_basic` 2019 and 2023 | 86; 109; 76 and 93 | 2; 1; 1 each |

An element drawn in such a material had none, or lacked one of several. The colour was another's too: on 13 of 18 files, for 1 to 5 materials each. "Default Roof" and "Poche" were black.

And a beam, column or foundation had its type's material where it has one of its own. The 96 light gauge joists of `rst_basic` are "Aluminum" in Revit, and were "Metal - Light Gauge".

## 2. Where the file says it

- **A material** is a `MaterialElem`. Its record holds a `Material` with `m_name`, `m_color`, `m_transparency` and `m_shininess`. On the 47 files each material has one record, every record has a name, and no material was found that has none.
- **An element's Structural Material** is a parameter of its own (`FamilyParams.m_params`, `m_paramId` -1005500, `m_elemId` the material). Its type has the same parameter, which is the default.
- **A type's material map** (`m_geomTag2MaterialId`, RE-82) says what each part is drawn in. In a structural family every part names the type's Structural Material, or is unset where that is. Three types of the BIM4LCA office are the exception: their parts are unset though they have one, since they take another parameter's.
- **A wall foundation's type** (`ContFootingType`) names its material in `m_renderStyleId`, as a curtain panel's does (RE-367).

## 3. The rule

From Revit 2015 on names and colours are the records'. The byte patterns stand for the releases before.

An element with a Structural Material of its own is in that one, where every value of its type's map is the type's parameter. On six projects with a Revit export that is every element with one, 1,471, and Revit's export has exactly that material for all of them:

| project | elements with their own | in Revit's export the same |
|---|---:|---:|
| `rst_basic` 2024 | 405 | 405 |
| `rst_advanced` 2019 | 894 | 894 |
| Snowdon Towers Structural | 13 | 13 |
| `modelo_bim` 2023 | 20 | 20 |
| Vitoria 2018 | 114 | 114 |
| `rac_basic` 2024 | 25 | 25 |

Where the type leaves the parameter unset, so are its parts, and they could be another parameter's. Eight beams of the BIM4LCA office have a steel for their Structural Material and a copper paint for their finish, and Revit's export gives them the paint alone. So an element that sets another material too keeps what it had. None of the 1,471 does.

A type whose parts aren't all in its Structural Material keeps its own materials.

A material's transparency is written in whole percent, as in Revit's exports: its value times 100 in single precision, the fraction dropped. That gives all 35 that aren't 0 in Revit's exports of `rac_basic`, `rac_advanced`, `rme_basic` and Snowdon Towers, where 97.5% is written as 0.97 and 0.79999995 as 0.79.

## 4. What it gives

Elements that are in both files, and those whose set of material names is Revit's:

| file | in both | before | after |
|---|---:|---:|---:|
| `rst_advanced` 2019 | 920 | 288 | 919 |
| `rst_basic` 2024 | 816 | 596 | 813 |
| `rst_basic` 2026 | 816 | 596 | 813 |
| Snowdon Towers Structural | 1,261 | 1,240 | 1,249 |
| `modelo_bim` 2023 | 37 | 31 | 35 |

The other 11 are as before: `rac_basic` 399 of 456, `rac_advanced` 5,466 of 5,567, `rme_basic` 6,676 of 6,805, `rme_advanced` 6,663 of 6,792, Snowdon Towers 5,535 of 5,945, Core Interior 836 of 854, Vitoria 1,214 of 1,314, RE1 Architecture 72 of 73, and three small ones. So are the BIM4LCA office, 11,940 of 12,666, and its housing, 1,157 of 1,430.

The 2019 and 2023 saves of `rst_basic` have the same elements as its 2024 save, but for reinforcing bars. Held to the export of that one, 467 of 470 have Revit's materials on each.

Every material Revit's exports of `rst_basic`, `rst_advanced`, `rac_basic` and `rme_basic` style has Revit's colour and transparency, 158 of 158.

FULLRUN

## 5. What is left

- Floors whose layers don't add up to the height of their box, as a sloped floor's don't, and foundation slabs: 13 on these files have no material.
- Trees and people (`RPC` families), which Revit writes as `<Unnamed>`.
- Railings, stair stringers, runs and landings of some types, and the windows of `rac_basic` and Vitoria.
- Elements in a paint or a finish: most of what differs on the BIM4LCA files.
