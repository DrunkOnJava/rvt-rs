# RE-547: a material's name and colour from its own record

**Date:** 2026-12-22
**Issues:** #2426 (a contributor's Revit 2019 project, where one material without a name accounts for 704 of 827 differences); follows RE-53, RE-58 and RE-113 (names and colours by byte pattern) and RE-367 (a curtain part type's material)
**Artefacts:** 47 files of 2015 to 2027: Autodesk's public samples (pinned in `research/autodesk-sample-projects.tsv`), Snowdon Towers, the RE1 models, Core Interior, 255ribeiro's four, BIM-Speed's Vitoria and BIMcollab's structural example. And the BIM4LCA office and housing, as built in concrete. Revit's own IFC exports of 18 of these files, those of Autodesk's samples and of Snowdon local only
**Probe:** `probes/examples/probe_re547_materials.rs`, counts only. **Scorers:** `tools/re/element_materials_vs_ifc.py`, `tools/re/material_colours_vs_ifc.py`
**Status:** Positive. Every material of the 47 files has its name, where up to 146 of a file's had none, and every one that Revit's exports of 18 files style has Revit's colour and transparency.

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

## 2. Where the file says it

- **A material** is a `MaterialElem`. Its record holds a `Material` with `m_name`, `m_color`, `m_transparency` and `m_shininess`. On the 47 files each material has one record, every record has a name, and no material was found that has none.
- **A wall foundation's type** (`ContFootingType`) names its material in `m_renderStyleId`, as a curtain panel's does (RE-367).

## 3. The rule

From Revit 2015 on names and colours are the records'. The byte patterns stand for the releases before. A wall foundation has its type's material.

A material's transparency is written in whole percent, as in Revit's exports: its value times 100 in single precision, the fraction dropped. That gives all 35 that aren't 0 in Revit's exports of `rac_basic`, `rac_advanced`, `rme_basic` and Snowdon Towers, where 97.5% is written as 0.97 and 0.79999995 as 0.79.

## 4. What it gives

Elements in rvt-rs's export and in Revit's, and those with exactly Revit's materials:

| | elements | before | after |
|---|---:|---:|---:|
| `rst_advanced` 2019 | 920 | 288 | 366 |
| `rst_basic` 2024 and 2026, each | 816 | 596 | 635 |
| Snowdon Towers Structural | 1,261 | 1,240 | 1,249 |
| `modelo_bim` 2023 | 37 | 31 | 35 |
| the other 13 projects | 41,949 | 40,003 | 40,003 |

None of them lost Revit's.

Every material Revit's exports style has Revit's colour and transparency, 210 of 210.

The full measurement covers this change with RE-548 and RE-550 and is in RE-550 §4.

What an element is drawn in, where its type or the element itself says it, is RE-548's (stairs, railings and layers) and RE-550's (family elements).

## 5. A saved name with a colon (2026-12-23)

WallanceLee compared the materials of 14,824 elements of a Revit 2019 project with Revit's own (#2426, #2463). Three differed by their name alone, all in one of two mortars:

| saved in `m_name` | Revit's API (`Material.Name`) and its IFC export |
|---|---|
| `1:1:4水泥石灰砂浆` | `1:4水泥石灰砂浆` |
| `1:3水泥砂浆` | `3水泥砂浆` |

Both are read from after the first colon. Revit takes no colon in a name that's typed, so few materials have one: none of the 6,232 in the 41 files looked at for it, Autodesk's samples of 2015 to 2027 and the BIM4LCA, Snowdon Towers and RE1 models among them. The project is private, so nothing CI fetches shows it, and the rule rests on its two names. They're the only two of its 186 materials with a colon, and WallanceLee's run of the probe below reads both as Revit gives them.

`MaterialRecord::name` is the name from after the first colon, and `saved_name` all of it. `probe_re547_materials --colons` lists the materials of a file that have one, with both.
