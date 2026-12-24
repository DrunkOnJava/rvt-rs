# RE-602: doors with their opening's property set

**Date:** 2026-12-24
**Issue:** #2053, which RE-477 left; the openings that a door cuts in a second wall are RE-572's
**File:** BIM Whale's `AdvancedProject` (MIT), Revit's IFC2X3 export of it by Revit 2021, exporter 21.1.10.26. It's a held-out model, so this looked at counts alone
**Status:** Answered. rvt-rs writes the right set, and the census counts these apart

## 1. The question

Revit's export of this project has no `Pset_DoorCommon.Reference` on 11 of its 126 doors, and no `Pset_WindowCommon.Reference` on 6 of its 263 windows. rvt-rs writes it on all of them. #2053 asked what tells those 17 apart.

@WallanceLee tried to make it happen, with a new project in Revit 2020 and Autodesk's `rac_basic` in Revit 2019 and 2020. Every door and window had its `Reference`. That led to a second look at the counts here: the 17 lack `IsExternal` as well, so it's not about that one property.

## 2. What the counts say

| doors and windows | with their own common set | with `Pset_OpeningElementCommon` instead |
|---|---:|---:|
| no unfilled opening beside them | 362 | 0 |
| at least one | 10 | 17 |

The 17 don't lack a set. They have the one that IFC defines for an opening. And 8 of the 38 unfilled openings have `Pset_DoorCommon` or `Pset_WindowCommon`, which they can't use.

An unfilled opening beside a door is the one it cuts in a second wall (within 0.5 m of its own, and over at least 80 % of its size). So Revit 2021's exporter mixes up the two sets of a door that cuts two walls. It doesn't do so each time, and what decides that isn't known.

## 3. Other versions

None of these has a door or window with an opening's set:

- the BIM4LCA projects' eight exports, by 24.0.5
- Snowdon Towers', by 24.0.20
- `rac_basic`'s and `rme_basic`'s, by 24.3.60, and `rac_advanced`'s and `rme_advanced`'s, by 26.5.0 (local only)
- RE1's, by 26.2.0
- both of Vitoria's `ALD26 Before`, by 18.4.0 and, local only, 24.3.60. In the second, 25 doors and windows cut a second wall, and all have their own set

So it's a defect that later versions don't have. For those, rvt-rs writes the later version's value (the maintainer, 2026-12-23), and it does here already.

## 4. What changed

`tools/re/psets_vs_ifc.py` counts such a door or window apart: the opening's set on it in Revit's export, and its own in rvt-rs's. That's `pset-swapped-with-opening` in `docs/counted-apart.md`.

SWAPMEASURE

## Reproduce

```bash
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
```
