# RE-580: an empty curtain panel's type says that it's empty

**Date:** 2026-12-23
**Issues:** #2468 (where it came up: two panels of WallanceLee's Revit 2019 project that Revit's export leaves out, which turned out not to be empty); follows #309 (empty panels are left out, by their family's name) and RE-578 (a panel's own record names its type)
**Artefacts:** Snowdon Towers Architectural 2024, `rac_advanced` 2019, 2023 and 2026, and `rac_basic` 2015 and 2018 (Autodesk's samples); the BIM4LCA housing in timber and office in concrete, as built (Revit 2024, CC BY-SA 4.0); the spent Vitoria project (Revit 2018, in Spanish)
**Reader:** `rvt::research::native_instance_types::empty_panel_types`
**Status:** Positive on eight files, 2015 to 2026. None of them has an empty panel in another language than English, and none from before Revit 2024 has one placed, so those two parts rest on the member itself.

## 1. The gap

A curtain wall's grid cell can hold a panel of the family `Empty System Panel`, which draws nothing. Revit's export skips a panel without geometry (`CurtainSystemExporter.ExportCurtainObjectCommonAsContainer` in revit-ifc, CLEANROOM.md source 5), so it writes none of them: none of Snowdon Towers' 24 is in its export (#309).

rvt-rs knew these by that name, which is Revit's English one, and on Revit 2024 to 2027 alone. In a file saved in another language, and in every file from before 2024, it wrote a plate with the cell's box.

## 2. Where the file says it

A panel type's record, `SysPanelFamSym`, has a member `m_empty`. On every type, and every copy of one, it's true for the empty family's and false for the others:

| file | types of the empty family | `m_empty` | other panel types | `m_empty` |
|---|---:|---|---:|---|
| Snowdon Towers Architectural 2024 | 5 | true on 5 | 140 | false on 140 |
| `rac_advanced` 2023 and 2026, each | 1 | true | 164 | false on 164 |
| `rac_advanced` 2019 | 1 | true | 161 | false on 161 |
| BIM4LCA housing, timber, as built | 15 | true on 15 | 14 | false on 14 |
| BIM4LCA office, concrete, as built | 270 | true on 270 | 161 | false on 161 |
| `rac_basic` 2015 | 0 | | 24 | false on 24 |
| `rac_basic` 2018 | 0 | | 25 | false on 25 |
| Vitoria, Revit 2018, in Spanish | 0 | | 14 | false on 14 |

So it's there from Revit 2015 on, and true on an empty type of a 2019 save. The Spanish file calls its panels `Panel de sistema` and has the member as well.

## 3. What rvt-rs does

A panel whose type has it set is left out on Revit 2015 to 2027. The family's English name still counts where the type's record can't be read. On Revit 2015 to 2023 the diagnostics count such panels in `element_record_stages`, as `empty_curtain_panel`.

## 4. Measured

[Measure run 51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999) has this and four other changes, on 127 files. No file has fewer or more elements of any kind for it, and the new count is 0 on all of those from before Revit 2024. So nothing is left out that was written before, and no file measured shows the gain.

WallanceLee ran it on the project where the question came up. All 217 of its roof's panels keep their place there, the two that Revit's export leaves out among them: their type has `m_empty` false. Why Revit leaves those out isn't known (#2468).

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <a panel type's id>   # m_empty
```
