# RE-543: reinforcing bars

**Date:** 2026-12-22
**Issues:** #1444 (rvt-rs read no reinforcing bars); follows RE-350, which found them as element records and no Revit export that shows how they are written
**Artefacts:** Autodesk's public sample `rst_basic` (2015 to 2027 saves), pinned in `research/autodesk-sample-projects.tsv`, with IFC4 exports of its 2024 save by Revit 2024 and of its 2026 save by Revit 2026 (both local only); Snowdon Towers Structural (Revit 2024) with Revit 2026's IFC4 export of it (local only)
**Probe:** `probes/examples/probe_re543_reinforcing_bars.rs`, counts only. **Scorer:** `tools/re/bars_vs_ifc.py`
**Status:** Positive from Revit 2023 on. Every bar of all three exports is written: 3,680, 346 sets and 14 sets, with Revit's centre line, radius, type, material and place. On the first two each has Revit's GlobalId; the third is in another form than Revit's, so its GlobalIds can't be compared. Files from before Revit 2023 save no line for their bars, and none is written there.

## 1. What the file holds

A bar element is a set: one or more like bars, laid by hand (`Rebar`) or by an area reinforcement (`RebarInSystem`). Its element record has the category `OST_Rebar`, a phase and a box around all its bars, as RE-350 found. Its own native record has the rest:

| what | where |
|---|---|
| how many places the set has, and which hold a bar | `RebarInstance.m_numberOfBarPositions`, `m_includedBars` |
| where each place is, from the first | `m_barPositionsRelativeToFirstBarArr`, then the bar's own move, `m_individualBarsTrf` |
| the first bar's centre line, as `GLine`s and `GArc`s | `m_oCacheData`, a `RebarInstCache`: `m_noSelfIntersectingCenterlineCurves` where it isn't empty, else `m_selfIntersectingCenterlineCurves` |
| whether its bars are alike | `m_distributionType`, 0 where they are |
| type, shape and length | `m_barTypeId`, `m_shapeId`, `m_barLength` |
| radius and material | the type's `RebarBarType.m_barModelDiameter`, halved, and `m_barMaterial` |

A `RebarInSystem` names its area reinforcement, a `RebarSystem`, and which layer's which set it is (`m_key`). The `RebarInstance` is in that record. It saves no line where its bar is straight: that runs from the origin of `m_shapeInstTrf` along its −X for `m_barLength`.

A free-form `Rebar`, bent to follow its host, holds a `RebarInstFreeForm`. Its cache saves a line for each bar, where the bar is, and `m_barLength` is 0.

The line is there from Revit 2023 on. In the `rst_basic` saves of 2015 to 2022 there is none.

## 2. How Revit writes them

| | Revit 2024 | Revit 2026 |
|---|---|---|
| an `IfcReinforcingBar` is | one bar | one set |
| its name | `Rebar Bar:Structural Rebar 1 : Shape Stirrup - T1:1372293: 1`, the last number its place | the same without the place |
| its GlobalId | the element's, as sub-element 4 + the place; the element's own for a bar alone | the element's own; for a set of an area reinforcement, that of its last place |
| an `IfcGroup` for | each set of several bars laid by hand, with the element's GlobalId, and each area reinforcement | each area reinforcement |

In both, a bar is an `IfcSweptDiskSolid` along an `IfcIndexedPolyCurve` of lines and three-point arcs, placed in model coordinates. It has no size attributes. Its type is an `IfcReinforcingBarType` named by the type alone. `Pset_ReinforcingBarCommon` has `Reference` and `BarLength`, and two more standard sets have `Reference`. The name of a bar in an area reinforcement leaves out its shape. A free-form bar's `BarLength` is that of its line.

Each stands on the highest storey at or below the bottom of the set's box, or else the lowest. That rests on Snowdon's 14 sets: `rst_basic` has no storeys, and there Revit puts its bars in the site.

Autodesk's open-source exporter (`RebarExporter.cs`, `IFCSubElementEnums.cs`; read and cited, no code copied) changes from the one form to the other in version 25.4, for sets of like bars. Its versions for Revit 2023 and 2024 have the first.

## 3. What is written

The form of the file's release: up to 2024 a bar each, from 2025 on an element for a set of like bars. The first bar of a set has the element's other values too, such as where its record is.

Left out and counted, `element_record_rebar_without_centre_line` in the diagnostics:

- every bar of a file from before Revit 2023;
- a set laid by a rule whose bars have several lengths. `RebarInstance.m_distributionType` tells: it is 0 on every set of the files here, 346 in each `rst_basic` save from 2023 to 2027 and 12 in Snowdon, whose bars are alike. A set with another value isn't read, and none was seen;
- a bar of an area reinforcement with a hook and no saved line.

The element record's box holds all bars of the set, so none is drawn from it.

## 4. What it gives

Each bar, or set, held to Revit's by name:

| file | Revit's export by | bars or sets, Revit | rvt-rs | the same centre lines, radius, type, material, container and `BarLength` | the same GlobalId and groups |
|---|---|---:|---:|---:|---:|
| `rst_basic` 2024 | Revit 2024 | 3,680 | 3,680 | 3,680 | 3,680 |
| `rst_basic` 2026 | Revit 2026 | 346 | 346 | 346 | 346 |
| Snowdon Towers Structural | Revit 2026, of a 2024 file | 14 sets, 149 bars | 14 sets, 149 bars | 14 | the two forms differ |

A centre line is the same where every point is within 0.001 ft and the same pieces are arcs.

The other saves of `rst_basic` agree with their neighbours: 2023 gives the 3,680 bars of 2024, and 2025 and 2027 the 346 sets of 2026, GlobalIds and all.

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51056673948)) moves the exports of those six files alone, `rst_basic` 2023 to 2027 and Snowdon Towers Structural. No score against Revit's exports moves, the held-out ones included, and the gates between saves of one project pass. Measure has no Revit export of those six.

## 5. What is left

- **Files from before Revit 2023.** They hold each set's shape and its values, `m_shapeId` and `m_params`, from which Revit works out the line.
- **Not seen in any file at hand:** path and fabric reinforcement, couplers, rebar containers, and a set of several lengths.
- **A bar in a Revit assembly.** Revit's exporter puts it in the assembly and makes no group. rvt-rs reads no assemblies (#1444) and writes the group.

## 6. Saved parameters

The native record also holds the bar's saved parameters, which are not in its
element record's parameter sets. `Rebar`/`RebarInSystem` has `m_schedMark`;
`RebarInstance` has `m_layoutRule`, `m_maxSpacing`, `m_barLength` and `m_params`,
a map from `ParamElemExternal` ids (1372240..1372251 on `rst_basic`) to indices
into `m_values.m_doubles`. A `RebarShape` resolves its `m_pParamDef` pointers to
`ParamDefValue.m_caption`, giving the language-neutral dimension letters. The
measured captions on the official samples are `A`..`H`, `J`, `K`, `O` and `R`;
the shape letters not seen there are not claimed.

`m_layoutRule` is Revit's `RebarLayoutRule`: 0 Single, 1 Fixed Number, 2 Maximum
Spacing, 3 Number With Spacing, 4 Minimum Clear Spacing. All five measured
values occur on `rst_basic` (346 sets) or `rst_advanced` (11 sets). rvt-rs writes
the proven values into the project-defined `RvtRebarParameters` set on the
derived bar: `A`..`R`, `Layout Rule`, `Spacing`, `Bar Length`, `Number of Bars`
and `Schedule Mark`. `Spacing` is `m_maxSpacing` and is written only for the
three spacing-driven layouts; a missing or unmeasured layout rule omits both
properties and is counted by `exported.rebar_sets_without_layout_rule` rather
than named by guess. These are English Revit parameter names, not IFC standard
property names.

Probe (reproducible from a local official sample):

```text
cargo run --profile ci -p rvt-probes --example probe_rebar_type_parameters -- \
  exports/official-samples/Revit2023/rst_basic_sample_project.rvt \
  --id 1372293 --id 1377785 --id 1372240 --id 1372245 --id 1372251
```

It shows `Rebar` 1372293 with 39 objects and its parameter map to
`ParamElemExternal` ids, `RebarShape` 1377785 with its 17-entry
`FamilyTypeTable`, and the `ParamElemExternal` records with their ids.
