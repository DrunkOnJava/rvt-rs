# RE-602: doors with their opening's property set

**Date:** 2026-12-24
**Issue:** #2053, which RE-477 left; the openings that a door cuts in a second wall are RE-572's
**Files:** Three projects with Revit 2021's own export: BIM Whale's `AdvancedProject` (MIT, IFC2X3, exporter 21.1.10), and BIM-Speed's Warmond (IFC4, exporter 21.0.0) and Gdynia (CC BY 4.0). All three are held out, so this looked at counts alone
**Status:** Answered. rvt-rs writes the right set, and the census counts these apart

## 1. The question

Revit's export of BIM Whale's project has no `Pset_DoorCommon.Reference` on 11 of its 126 doors, and no `Pset_WindowCommon.Reference` on 6 of its 263 windows. rvt-rs writes it on all of them. #2053 asked what tells those 17 apart.

@WallanceLee tried to make it happen, with a new project in Revit 2020 and Autodesk's `rac_basic` in Revit 2019 and 2020. Every door and window had its `Reference`. That led to a second look at the counts here: the 17 lack `IsExternal` as well, so it's not about that one property.

## 2. What the counts say

The 17 don't lack a set. They have `Pset_OpeningElementCommon`, which IFC defines for an opening, instead of their own. And 8 of the 38 unfilled openings have `Pset_DoorCommon` or `Pset_WindowCommon`.

| doors and windows of BIM Whale's project | with their own common set | with the opening's instead |
|---|---:|---:|
| that cut one wall | 362 | 0 |
| that cut a second one, too | 10 | 17 |

"A second one" means that an unfilled opening lies within 0.5 m of the door's own, covers at least 80 % of its size, and is cut in another wall.

So Revit 2021's exporter mixes up the sets of a door and of its second opening. It doesn't do that each time, and what decides isn't known.

## 3. Which versions do it

The full Measure scores 40 models with doors or windows. In three of them, some lack their own set, and those three are the projects that Revit 2021 exported:

| project | exporter | doors and windows with the opening's set |
|---|---|---:|
| BIM Whale | 21.1.10 | 17 |
| Warmond | 21.0.0 | 18 |
| Gdynia | Revit 2021's | 1 |

On Warmond 6 of the 18 cut a second wall. The other 12 are windows that fill no opening in the export, so there may be a second way into it.

Revit 2024 exported Vitoria `ALD26 Before`, too (exporter 24.3.60, local only). 25 of its doors and windows cut a second wall there, and all have their own set. No export by a version from 2018 to 2020 or from 2022 on shows it.

So it's a defect that later versions don't have. rvt-rs writes the later versions' value in such a case, and it does here already.

## 4. What changed

`tools/re/psets_vs_ifc.py` counts such a door or window apart: the opening's set on it in Revit's export, and its own in rvt-rs's. That's `pset-swapped-with-opening` in `docs/counted-apart.md`.

SWAPMEASURE

## Reproduce

```bash
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
```
