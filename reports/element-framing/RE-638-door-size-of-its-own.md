# RE-638: a door's or window's own Width and Height

**Date:** 2026-12-27
**Issues:** #1016 (W7). Follows RE-215 and RE-612
**Status:** Positive. 138 doors of the BIM4LCA office's two files gain Revit's `Width`, `Height` and `Area`, none different
**Artefacts:** the BIM4LCA office as built and at permit (Revit 2024, with Revit's IFC4 exports), and the pinned Autodesk samples of 2015 to 2027
**Tools:** `probes/examples/probe_re638_instance_sizes.rs`, `tools/re/qtos_vs_ifc.py`

## 1. What was missing

rvt-rs wrote a door's quantities only where the symbol that draws it and its type have the same built-in Width and Height. 73 of the office's 269 doors as built had none, and 75 at permit. The code said why: where the two differ, some doors took Revit's value from the symbol and others from the type.

## 2. The parameter says whose value it is

A symbol's `FamilyParams.m_params` has an entry for each parameter of its family, and `m_instance` says whether that is an instance parameter. The probe reads it for every family instance whose drawing symbol has the built-in Width or Height:

| | the drawing symbol's value is the type's | is the instance's own |
|---|---|---|
| type parameter | always | the instance holds none |
| instance parameter | never, on the files read | always |

That is so on every file read: both office files, Core Interior, and the samples of 2015, 2023, 2024 and 2027. The symbol that draws the instance therefore holds the right value of either kind. Revit makes a symbol of its own for an instance of another size, and stores that size there.

## 3. Families without a built-in Width

66 of the office's 68 doors gained as built are of five families (`O-12`, `O-13`, `O-14`, `UO-1`, `UO-2`) with no built-in Width or Height at all. They have two shared instance parameters captioned `Width` and `Height`. On every one of those doors, 66 as built and 68 at permit, the drawing symbol's value of them is Revit's quantity. It is 40 mm and 20 mm less than the opening, so the cut could not have given it.

revit-ifc's `WidthCalculator` and `HeightCalculator` (CLEANROOM.md source 5, read at `IFC_v24.2.0`; cited, not copied) read the built-in parameter and one of the quantity's own name, on the element or its type.

## 4. The rule

`native_symbol_sizes::instance_sizes` runs for the doors and windows RE-612's rule leaves out. For Width and Height each it takes from the drawing symbol:

1. the built-in parameter, if it is an instance parameter;
2. in a family without the built-in one, the instance parameter captioned `Width` or `Height`.

A symbol gets nothing where either value is missing, where the built-in one is a type parameter, or where another instance parameter of the same caption has another value.

| `Qto_DoorBaseQuantities`, each of `Width`, `Height`, `Area` | before | after | Revit has it on |
|---|---:|---:|---:|
| office as built | 196 | 264 | 269 |
| office at permit | 194 | 264 | 269 |

Nothing else in the census moves, and none differs.

## 5. Files with no Revit export

On the pinned samples three projects change, and only by these sets:

- `rac_basic` gains 15 windows' `Width` and `Height` on each save from 2015 to 2027. The type's size is not theirs. `Area` comes with them on 2024 to 2026 only, as RE-346 and RE-612 have it.
- Core Interior gains 6 windows, and Snowdon Towers Architectural 1 door. 38 more windows of Snowdon have a size of their own, but draw nothing, so no window is written for them.

The value on 2015 to 2023 rests on the record reading alike there, not on an export.

## 6. Open

- Four hatches (`LU-1`) have a built-in Width and no Height. Revit's value, 600 mm, is from the body it extrudes.
- One curtain panel that Revit writes as a door has neither.
- `Perimeter` on 46 and 44 of the doors is that of the last profile in the door's body. It isn't read.
