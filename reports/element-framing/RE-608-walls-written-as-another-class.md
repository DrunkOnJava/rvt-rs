# RE-608: a wall that's written as another class is still a wall

**Date:** 2026-12-24
**Issue:** #1194
**Files:** the BIM4LCA housing and office (Revit 2024, exported by Revit 24.0.5; CC BY-SA 4.0), as built and at building permit
**Code:** `IfcEntity::is_drawn_as_wall` (`src/ifc/entities.rs`), asked for wherever a rule is about walls
**Status:** positive

## 1. What was wrong

A wall's type can say with "Export to IFC As" which class it's written as. On both projects thin walls of one layer line others, and their type makes them `IfcCovering`: 28 on the concrete housing, 60 on the timber housing and 21 on each office, as built.

rvt-rs read that class right, and then left these walls out of every rule about walls, as each asked for an `IfcWall`. So they had no `Axis`, no opening was cut from them, and their ends and tops kept what the first reading gave.

## 2. What Revit does

Revit's exports treat them as walls in all but the class. Each of them has an `Axis` beside its body, as every wall does (RE-606), and a door's opening cuts it: OPENINGS on the concrete housing as built.

## 3. The rule

An element is drawn as a wall when it's an `IfcWall`, or when its own record is a wall's (`SWall`, or `ArcWall` on Revit 2023) and it's written as anything but a curtain wall, which its parts draw. The rules for joins, ends, tops, columns, cut openings, saved bodies and the `Axis` ask for that now.

A wall's quantities still go by the class it's written as. A covering has `Qto_CoveringBaseQuantities`, as in Revit's exports (RE-297).

## 4. Against Revit's exports

`tools/re/bodies_by_class_vs_ifc.py`, coverings of all kinds. "Right" is the same box, volume and area:

COVERINGS

AXES

Walls written as `IfcWall` are as they were: WALLS.

`tests/wall_axis.rs` holds three of the linings of the concrete housing at building permit to Revit's `Axis` and openings.

## Reproduce

```bash
rvt-ifc ARK_NordicLCA_Housing_Concrete_As-Built.rvt -o rvt-rs.ifc
python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Housing_Concrete_As-Built_Revit.ifc
python3 tools/re/wall_axes_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Housing_Concrete_As-Built_Revit.ifc
```
