# RE-582: `IsExternal` and `LoadBearing` on Revit 2015 to 2023, as on 2024

**Date:** 2026-12-23
**Issues:** #1158 (Revit 2015 to 2023), #35 (a door's, a window's and a wall's properties); follows RE-193 and RE-283 (a wall's `IsExternal`), RE-429 (`LoadBearing`), RE-573 and RE-576 (the value of an element's host)
**Artefacts:** Autodesk's `rac_basic`, `rac_advanced`, `rme_basic` and `rst_advanced`, saved by Revit 2015 to 2023 (pinned in `research/autodesk-sample-projects.tsv`), and Revit's own IFC4 exports of a save of each (local only); the Vitoria project of Revit 2018 with Revit 2018's own IFC2X3 export (counts only)
**Reader:** `src/research/native_hosts.rs`, `src/research/partition_schema_mvp/parameters.rs`
**Status:** Positive. On seven saves of five projects every value is the one in Revit's export but for 3 windows in walls that rvt-rs doesn't write, and one wall whose type changed between two saves of its project.

## 1. What was missing

revit-ifc works `IsExternal` out in steps (`CategoryUtil.IsElementExternal`, read and cited): a parameter named for it, the Function of the element's type, the host, a roof's yes, and no for the rest. On files from before Revit 2024 rvt-rs did that for walls alone, and for structural framing and columns. A door, a window, a floor, a stair, a railing, a roof, a room or a covering had no value.

`LoadBearing` was written there for columns and beams, whose category decides, and for a wall or floor only where the project has a parameter of that name (RE-283), as BIMcollab's has for its walls.

## 2. Where the answers are

| asked | record | member |
|---|---|---|
| a door's or a floor's type for its Function | `FamilySymbol`, `FloorAttributes` | `-1001006` in the type's set of integers (`ParamValueSetInt`) |
| a door's type, where the family has the parameter as one of its own | `FamilySymbol` | the slot of `-1001006` in its `FamilyParams` |
| a wall for its Structural box and usage | `SWall`, `ArcWall` | `m_isStructuralSignificant`, `m_wallStructuralUsage` (RE-429) |
| a floor for its Structural box | `Floor` | `-1001954` in its own set of integers |
| an element for its host | `FamilyInstance` | `m_hostId` (RE-573) |

Of 24 door types in four of the files, 15 have their Function in the first place and 9 in the second. None has both.

A building pad's type has no Function on any release, so the last step decides: not external. The three pads of `rac_basic` and `rac_advanced` had no value on 2024 and later either, and have it now. So has a foundation slab, a floor of the Structural Foundations category, for `LoadBearing`.

## 3. Held to Revit's exports

An element counts where both exports have it. The same project's later save stands in where Revit has exported only that.

| file | Revit's export | `IsExternal` | in 0.30.0 | `LoadBearing` | in 0.30.0 |
|---|---|---:|---:|---:|---:|
| `rac_basic` 2015 | 26.5.0.14, of the 2024 save | 395 of 396 | 268 | 59 of 59 | 3 |
| `rac_basic` 2018 | the same | 396 of 396 | 269 | 59 of 59 | 3 |
| `rac_advanced` 2019 | 26.5.0.14, of the 2026 save | 5,352 of 5,352 | 4,857 | 376 of 376 | 214 |
| `rac_advanced` 2023 | the same | 5,411 of 5,411 | 4,857 | 376 of 376 | 214 |
| `rme_basic` 2023 | 24.3.60.12, of the 2024 save | 3,237 of 3,237 | 2,375 | 285 of 285 | 131 |
| `rst_advanced` 2019 | 26.5.0.14, of this save | 905 of 905 | 900 | 611 of 611 | 600 |
| Vitoria, Revit 2018 | Revit 2018's own, of this save | 816 of 819 | 644 | 370 of 370 | 114 |

- **One value differs,** on wall 418079 of `rac_basic`. Its type in the 2015 save is an interior one, and an exterior one from 2018 on, so that's the project's own change.
- **Three are missing.** They're windows of Vitoria in basic walls that stand in a curtain wall's grid, and rvt-rs doesn't write those walls on this release.
- **Nothing is written that Revit's IFC4 exports leave out.** Vitoria's is IFC2X3, whose definitions have no `IsExternal` for a building element proxy or a space. The scorer sets those apart.
- **On 2024 and later** the only changes are the three pads and the one foundation slab, and all four values are Revit's.

[Measure run 51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999), with four other changes, holds it to projects it wasn't made on: eight held-out ones from Revit 2018 to 2023, each against its own export (counts only).

| held-out projects of | `IsExternal` | before | `LoadBearing` | before |
|---|---:|---:|---:|---:|
| 2018 | 654 of 687 | 482 | 488 of 488 | 120 |
| 2020 | 150 of 180 | 77 | 93 of 93 | 0 |
| 2021, three | 1,727 of 1,795 | 773 | 838 of 838 | 15 |
| 2022, two, and 2023 | 82 of 97 | 44 | 45 of 45 | 18 |

None differs. On three of them 36 doors and windows have an `IsExternal` that Revit's export lacks, as they had a `Reference` it lacks: it has no such set on them.

BIMcollab's Revit 2015 example (IFC2X3, passed through another tool) differs on five floors. Their Structural box is off (`-1001954` is 0), no parameter on them or their type is named for the property, and the file calls them load bearing. revit-ifc goes by the box in its code of 2017 and of 2026 (`LoadBearingCalculator`, branches `Revit2017` and `Release_26.x.x`), and so do Revit's exports of 85 floors in five of the held-out projects. rvt-rs goes by it too.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
```
