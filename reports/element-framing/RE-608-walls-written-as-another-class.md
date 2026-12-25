# RE-608: a wall that's written as another class is still a wall

**Date:** 2026-12-24
**Issue:** #1194
**Files:** the BIM4LCA housing and office (Revit 2024, exported by Revit 24.0.5; CC BY-SA 4.0), as built and at building permit
**Code:** `IfcEntity::is_drawn_as_wall` (`src/ifc/entities.rs`), asked for wherever a rule is about walls
**Status:** positive

## 1. What was wrong

A wall's type can say with "Export to IFC As" which class it's written as. On both projects thin walls of one layer line others, and their type makes them `IfcCovering`: 28 on the concrete housing, 60 on the timber housing and 21 on the concrete office, as built.

rvt-rs read that class right, and then left these walls out of every rule about walls, as each asked for an `IfcWall`. So they had no `Axis`, no opening was cut from them, and their ends and tops kept what the first reading gave.

## 2. What Revit does

Revit's exports treat them as walls in all but the class. Each of them has an `Axis` beside its body, as every wall does (RE-606), and an opening that nothing fills cuts seven of them on the concrete housing as built (§5).

## 3. The rule

An element is drawn as a wall when it's an `IfcWall`, or when its own record is a wall's (`SWall`, or `ArcWall` on Revit 2023) and it's written as anything but a curtain wall, which its parts draw. The rules for joins, ends, tops, columns, cut openings, saved bodies and the `Axis` ask for that now.

A wall's quantities still go by the class it's written as. A covering has `Qto_CoveringBaseQuantities`, as in Revit's exports (RE-297).

## 4. Against Revit's exports

`tools/re/bodies_by_class_vs_ifc.py`, coverings of all kinds. "Right" is the same box, volume and area:

| BIM4LCA housing | coverings | right before | now | wrong before | now |
|---|---:|---:|---:|---:|---:|
| concrete, as built | 88 | 72 | 76 | 4 | 0 |
| concrete, permit | 71 | 55 | 59 | 4 | 0 |
| timber, as built | 129 | 110 | 117 | 7 | 0 |
| timber, permit | 71 | 52 | 59 | 7 | 0 |

The ones that were wrong are seven linings, and each has the cut now. The others here have the right volume to 0.1 % and corners elsewhere.

All 28 linings of the concrete housing and all 21 of the concrete office have Revit's `Axis`, where none had one.

No wall written as `IfcWall` changes, on any of the eight models.

`tests/wall_axis.rs` holds three of the linings of the concrete housing at building permit to Revit's `Axis` and openings.

## 5. What an opening is given

rvt-rs gave an opening its quantities only where its wall is an `IfcWall`, so those in the linings had none. Two kinds of opening cut the seven linings:

| on the concrete housing | Revit gives it |
|---|---|
| a rectangular wall opening, 1 | `Depth`, `Height`, `Width` |
| a hole in the wall's own edited profile, 6 | `Height`, `Width` |

The second row corrects RE-381. That report had one such opening to go by, on the terrain files, and Revit gives it its `Area` alone. Its outline isn't a rectangle. Where it is one, Revit gives the opening its `Height` and its `Width` along the wall, and no `Area`: on these linings and on three walls of the timber office, as built. It's what RE-244 found on the openings of floors.

So rvt-rs had given those three an `Area` that Revit doesn't write. Now each gets what Revit gives it. A rectangle that leans, or that has a side of two lines, gets nothing, since no export here shows one.

`Height` isn't always the upright side. rvt-rs reads eight such openings that Revit gives both: three of the concrete house, three of the timber office and two of `rac_basic` (local only). On seven the profile's first line is upright and `Height` is the upright side. On the eighth, 3623493 of the timber office, that line is level, and Revit gives an opening 4.2 m long and 0.3 m tall a `Height` of 4.2. So on these eight `Height` is as long as the first line. It isn't the whole rule: of 59 rectangular holes in the floors and ceilings of both offices and the concrete house, squares left out, it's the first line on 45 and the second on 14. rvt-rs writes neither quantity where the first line is level, as on a door's opening, which Revit turns the same way (RE-235).

rvt-rs writes four of the seven openings, and all their quantities are Revit's. It cuts the other three, those of 1496179, 1550900 and 1566654, into the body from the wall's saved shape, and writes no opening for them.

## Reproduce

```bash
rvt-ifc ARK_NordicLCA_Housing_Concrete_As-Built.rvt -o rvt-rs.ifc
python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Housing_Concrete_As-Built_Revit.ifc
python3 tools/re/wall_axes_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Housing_Concrete_As-Built_Revit.ifc
```
