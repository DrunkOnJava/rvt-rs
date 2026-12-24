# RE-602: doors with their opening's property set

**Date:** 2026-12-24
**Issue:** #2053, which RE-477 left; the openings that a door cuts in a second wall are RE-572's
**Files:** the four exports by Revit 2021 here. BIM Whale's `AdvancedProject` (MIT, IFC2X3, exporter 21.1.10), and BIM-Speed's Warmond (IFC4, exporter 21.0.0) and Gdynia (CC BY 4.0) are held out, so this looked at counts alone. The fourth is `rac_advanced` from the three.js repository (IFC2X3, exporter 21.0.0). To compare with, Revit 2024's exports of seven files, two of them local only
**Status:** Answered. The ElementIds of the walls decide. rvt-rs writes the right set, and the census counts these apart

## 1. The question

Revit's export of BIM Whale's project has no `Pset_DoorCommon.Reference` on 11 of its 126 doors, and no `Pset_WindowCommon.Reference` on 6 of its 263 windows. rvt-rs writes it on all of them. #2053 asked what tells those 17 apart.

@WallanceLee tried to make it happen, with a new project in Revit 2020 and Autodesk's `rac_basic` in Revit 2019 and 2020. Every door and window had its `Reference`. That led to a second look at the counts here: the 17 lack `IsExternal` as well, so it's not about that one property.

## 2. They have the wrong set, not none

The 17 have `Pset_OpeningElementCommon`, which IFC defines for an opening, instead of their own. And 8 of the 38 unfilled openings have `Pset_DoorCommon` or `Pset_WindowCommon`.

## 3. What decides

A door that cuts two walls has a second opening in the export, which nothing fills. `tools/re/second_opening_sets.py` finds it by the type that its `Reference` names and by its place, and compares the ElementId of its wall with the door's:

| BIM Whale's project | second openings | they have | their doors and windows have |
|---|---:|---|---|
| the wall's ElementId is below the door's | 19 | the opening's set, all 19 | the opening's set, all 17 |
| it's above the door's | 8 | the door's or window's set, all 8 | their own set, all 7 |

So a door and its second opening get one and the same set, that of whichever has the lower ElementId, wall or door. The other 365 doors and windows have no second opening, and have their own set.

Autodesk's open-source exporter shows how that comes about (CLEANROOM.md source 5). It keeps one IFC class for each ElementId, the first that it registers (`ElementToHandleCache.Register`). A door's second opening is registered under the door's ElementId, too. When the property sets are written, `ExporterUtil.GetCurrPSetsToCreate` asks for the class kept for the ElementId, and not for the class of the object at hand. From version 21.4.3 on it checks first that the two are the same object.

## 4. Which versions do it

| exporter | files | wall below: doors and windows with the opening's set | wall above: openings with the door's set |
|---|---|---:|---:|
| 21.1.10 | BIM Whale | 17 of 17 | 8 of 8 |
| 21.0.0 | Warmond | 6 of 6 | there are none |
| 24.0 to 24.3 | BIM4LCA's office and housing, concrete and timber; `rac_basic`; Snowdon Towers and Vitoria `ALD26 Before` (both local only) | 0 of 83 | 0 of 70 |

It isn't about doors alone. On BIM Whale two proxies have the opening's set, and on `rac_advanced` two curtain walls do (169402 and 169602). No door or window of that project has a second opening, and all 124 have their own set. Gdynia has one door or window with it.

On Warmond 12 more windows have the opening's set. They fill no opening in the export. An opening that was registered and then left out would do that, but the counts can't show it.

In the source, versions 19.3 to 19.5.1, 20.1 to 20.3.3 and 21.1 to 21.4.2 all ask for the class that way. No export by one before 21 is at hand, so for those it isn't shown on a file. The exports that @WallanceLee made are by 19.0 and 20.0.0, which are older.

## 5. What changed

rvt-rs writes the element's own set, as the later versions do, and it did before. `tools/re/psets_vs_ifc.py` counts such an element apart now, in an export by Revit 2021: the opening's set on it there, and its own in rvt-rs's. That's `pset-swapped-with-opening` in `docs/counted-apart.md`. If another version did it, the values would count as missing, as before.

On the full Measure ([51553561325](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51553561325), commit `2df590e98`) that's 40 elements: 19 on BIM Whale's project, 18 on Warmond, two on `rac_advanced` and one on Gdynia. With them go 40 values of Revit's and 80 of rvt-rs's, the `Reference` of the one set and the `Reference` and `IsExternal` of the other. rvt-rs's exports don't change.

## Reproduce

```bash
python3 tools/re/second_opening_sets.py revit.ifc
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
```
