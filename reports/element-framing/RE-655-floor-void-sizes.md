# RE-655: which side of a floor's void is its Width

**Date:** 2026-12-28
**Issues:** #1016 (W7). Follows RE-151, RE-355 and RE-294
**Status:** Positive, narrowed. Two of Revit's exporters read the two sides by different rules, so `Width` and `Height` are written only where both rules give one answer: 16 voids of three files, all equal
**Artefacts:** the BIM4LCA office as built and at permit, with the exports of exporter 24.0.5; Snowdon Towers Structural saved by Revit 2025, with the export of exporter 25.4 (not public; counts only here). All three are IFC4 Reference View
**Tools:** `tools/re/qtos_vs_ifc.py`, `probes/examples/probe_re355_void_loop_directions.rs` for the lines of a loop

## 1. What was missing

Revit's export gives the opening of a rectangular void in a floor's sketch a `Width` and a `Height`. rvt-rs has the outline to the scorer's tolerance, and wrote neither: both sides are level, so nothing about the void says which is which.

## 2. Exporter 24.0.5: the line that tags the opening

RE-355 finds the sketch line whose ElementId Revit writes as the opening's `Tag`, which is the one Revit's loop starts at. On the office, `Height` is the length of that line and `Width` the other side:

| | rectangular voids | `Height` is that line's |
|---|---:|---:|
| as built | 31 | 31 |
| at permit | 29 | 29 |

The profile of each is centred on the void, with its X axis square to that line.

## 3. Exporter 25.4: the model's axes

On Snowdon the same rule is right on 3 of the 5 voids compared and has the two sides swapped on 2. The profiles there aren't centred. They are drawn in the model's own axes, and `Width` is the extent along X and `Height` along Y, on all 5.

So the same void would get other values from the two. Which release between them changed it isn't known, as no export of one was read.

## 4. The rule

Where Revit's exporters disagree on a value it is left out (RE-294). They agree where the line that tags the opening runs along the model's Y axis. `Width` and `Height` are written there, where:

1. the void is four square corners with its sides along the axes;
2. the direction its first line is stored in was read, so that the tag is RE-355's and not RE-339's guess;
3. that line is as long as the void's extent along Y.

| | voids with both, before | after | different | left out |
|---|---:|---:|---:|---:|
| as built | 0 | 7 | 0 | 24 |
| at permit | 0 | 6 | 0 | 23 |
| Snowdon | 0 | 3 | 0 | 2 |

The sizes go in the model as a set of the opening's own, so `--no-base-quantities` empties them as it does the rest.

## 5. Open

- The voids that the two exporters size differently: 24, 23 and 2.
- A void turned from the model's axes. None was seen in the 25.4 export.
