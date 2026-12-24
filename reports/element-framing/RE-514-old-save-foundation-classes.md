# RE-514: a Structural Foundations element's class on saves of 2015 to 2023

Date: 2026-12-07. Issue: #2281. Follows RE-512 (#2317) and RE-513 (#2322).

## Status

Positive on the native class; the export change is measured in §4.

## 1. Question

From Revit 2024, an element record names its own class (RE-76), and #2317 writes a family instance of the Structural Foundations category as `IfcSlab` `BASESLAB` and a wall foundation (`ContFooting`) as `IfcFooting` `STRIP_FOOTING`, as Revit's export does. On a save of 2015 to 2023 the element record names no class, so every element of the category stayed an `IfcFooting`. Does anything in those saves tell the two apart?

## 2. The native record's class

`probe_2281_old_save_foundations` (commit `874def6dac59d66c09b7997dae9b3353443fc355`, Measure run 47700022802, on Autodesk's structural samples of every year) reads, for each element rvt-rs decodes in the category, the class of its native record on every native release (2015 to 2027):

| Sample | Foundations decoded | `ContFooting` | `FamilyInstance` |
| --- | --- | --- | --- |
| `rst_basic` 2016 to 2023 | 36 each | 4 | 32 |
| `rst_basic` 2024 to 2027 | 36 each | 4 | 32 |
| `rst_advanced` 2015, 2019 | 294 each | 0 | 294 |
| `rst_basic` 2015 | 0 | | |

On 2024 to 2027, where the record names its class too, the two agree on all 36. `rst_basic` 2015 decodes no foundation at all, which this change does not touch.

## 3. The rule

On a save before 2024, an element of the category whose record names no class takes its native record's class where that is `ContFooting` or `FamilyInstance`, read with no graph decoded (`attach_native_foundation_classes`, field `m_native_record_class`), and the export classes it exactly as it classes a 2024 to 2027 record (`category_map::lookup_for_record`). The pass runs in recovery's branch for 2015 to 2023 records, which returns before the 2024 steps: placed among those, it ran on no save it was meant for, and its first measurement moved nothing (Measure run 47722060547; `probe_2281_attach_check` at commit `08415ed3`, run 47731275375, found the field on 0 of 36 and 0 of 294 foundations while `extract_graphs` returned every class). An element whose copies disagree, or whose native record names another class, keeps the footing.

A native `Floor` of the category is not taken. From 2024 #1841 writes such a floor as a slab, but none of the structural samples the probe read has one in the category before 2024, so a rule for it would be unmeasured. It stays a footing, as before this change.

What Revit's exporter does with the two classes is the same in Autodesk's `revit-ifc` source at `IFC_v19.2.0` and `IFC_v27.4.0.30` (`Exporter.cs`, the `WallFoundation` branch): only a `WallFoundation` goes to the footing exporter. A family instance's class comes from Revit's category mapping, which the source does not hold. Revit 24.3's and 26.5's IFC4 exports of `rst_advanced` 2019 (upgraded on opening; local only) write all 294 of its foundations as `IfcSlab` `BASESLAB`.

## 4. Measured

At commit `e2c77165` against `main`:

- **Unfiltered**, every scorer, Autodesk's samples of every year and the BIM4LCA and Revit 2025 files ([Measure run 47732092977](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47732092977)): 19 of 101 exports move, all saves before 2024. They are `rst_basic` 2016 to 2023 (32 more slabs with a PredefinedType each; the 4 wall foundations become `IfcFooting` `STRIP_FOOTING`), `rst_advanced` 2015 and 2019 (294 more slabs each), and `rac_basic` 2015 to 2023 (22 more slabs each). `rst_basic` 2015, which decodes no foundation, does not move. No scorer line moves but `schema.txt`'s counts, and the same-project gates pass on `e2c77165`.
- **By Tag on `rst_advanced` 2019**, against Revit 24.3's and 26.5's exports (each upgrading the file on opening; local only): 294 of 294 paired. Entity, `BASESLAB`, `Name`, `Reference` and the type's entity, PredefinedType and GlobalId are equal against both; `ObjectType` equals 24.3's, and 26.5 writes none on any slab, as on 2024 saves. Both exports write `IsExternal` False on all 294, and rvt-rs wrote none at first: a value left out, not a different one (#2336; equal since #2340).
- **Held out** ([run 47732102447](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47732102447)): 2 of 25 move.
  - The project saved in Revit 2023, which Revit 26.2 exported (corrected 2026-12-24; it said Revit 2023): its 4 foundations go from `IfcFooting` (unpaired by class) to `IfcSlab` `BASESLAB`, equal by Tag, with `Pset_SlabCommon.Reference` and `Pset_ReinforcementBarPitchOfSlab.Reference` each 4 more equal. Revit values equal go from 139 to 147, "different" and "values Revit does not write" stay 0.
  - The project saved in Revit 2021: `probe_2281_attach_check` at `70d06e03` ([run 47733959837](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47733959837), counts only) finds its 11 foundations all `ContFooting`. They stay `IfcFooting`, as Revit 2021's export writes 11 of its 12, and gain `STRIP_FOOTING`, which no held-out scorer reads; `revit-ifc`'s `FootingExporter` at `IFC_v21.4.3.0` writes `STRIP_FOOTING` for a wall foundation.

What this leaves:

- For 2015 to 2022 the evidence is the two upgraded exports of `rst_advanced`'s 2019 save and the exporter's source; no held-out save before 2023 moved its classes.
- A wall foundation before 2024 had no type object and a generic name, since the steps that name types did not run on those saves; #2337 and #2338 name it (#2333).
- `IsExternal` on these slabs was not written; since #2340 they take the calculated value (#2336), False on all 294 of `rst_advanced` 2019 as both exports write it and on the held-out 2023 project's 4 as Revit 26.2's export of it does (Measure runs 47760225416 and 47760234633).

## Addendum, 2026-12-09: a Revit 2015 export that disagrees

The release Measure for 0.29.0 ([run 48219598438](https://github.com/DrunkOnJava/rvt-rs/actions/runs/48219598438), `main` at `f7eb8d99` against v0.28.0) holds BIMcollab's structural model saved in Revit 2015 (`bimcollab-str-2015`), which the runs above left out. Its export is Revit 2015's own IFC2X3 (`CoordinationView_V2.0`, written 2014-10-08) run through Solibri's optimizer, so it is counted apart (`docs/counted-apart.md`). It writes 16 foundation family instances, each named "Footing foundation", as `IfcFooting` `NOTDEFINED`. Since #2335 rvt-rs writes them as `IfcSlab`: the class-set line for `IfcFooting` goes from 16 of 16 the same to 16 other, and the 16 gain 48 values that export does not write (`IsExternal`, `Pset_SlabCommon.Reference` and `Pset_ReinforcementBarPitchOfSlab.Reference`, 16 each).

#2335's rule moves a foundation only where its native record names `FamilyInstance`, so their records read as `rst_advanced`'s 294 do and do not tell the two files apart; that is inferred from the rule, and no probe has read these 16 records. An export Revit itself wrote of foundation family instances in a save before 2023 therefore disagrees with the rule, while the upgraded exports of `rst_advanced` 2019 and the held-out 2023 project agree with it. The only other Revit export Measure holds that writes any `IfcFooting`, the held-out project saved in Revit 2021, writes its 11 wall foundations and a twelfth footing that rvt-rs does not export, of a kind not known (its class-set line: 12 in Revit's, 11 the same, 1 absent); if that one is a family instance, it is a second such export. A family instance's class comes from Revit's category mapping (§3), which no file holds; if Revit 2015's sent these instances to `IfcFooting`, the class follows the exporter's year rather than anything in the save. Not yet established. 0.29.0's notes state the disagreement, and #2281 stays open for it.

## Addendum, 2026-12-24: Revit 2018 and Revit 2020 wrote `FLOOR`

Two exports made by the file's own release write these family instances as `IfcSlab`, as rvt-rs does, but with `FLOOR`:

| Saved by | Export by | Family instances | Written as |
| --- | --- | --- | --- |
| Revit 2018, `rac_basic` (the forum attachment of RE-326 §5) | Revit 2018, exporter 17.4.0.0 | 11 pile caps, 11 steel pipe piles | `IfcSlab` `FLOOR` |
| Revit 2020, an isolated footing with three steps (measured by @WallanceLee in #2281, who keeps the files) | Revit 2020.0 | 1 | `IfcSlab` `FLOOR`, and its type |
| Revit 2024, `rac_basic` (local only) | Revit 24.3.60.12 | the same 22 | `IfcSlab` `BASESLAB` |
| Revit 2019, `rst_advanced` (§3, local only) | Revit 24.3 and 26.5 | 294 | `IfcSlab` `BASESLAB` |

The 22 pair by Tag and have the same GlobalIds in both exports of `rac_basic`. The project's one foundation slab, a floor, is `BASESLAB` in both. An old save has `BASESLAB` in a new export (`rst_advanced`), so it's the exporter's age that decides, not the save's. Revit 2020 writes an isolated footing as Revit 2018 writes a pile or a pile cap.

`FLOOR` stands in for a type that's missing. In the exporter's source (revit-ifc, CLEANROOM.md source 5, cited and not quoted) a family instance that is written as `IfcSlab` goes to `FloorExporter.ExportGenericSlab`, at `IFC_v19.2.0`, `IFC_v20.0.0` and `IFC_v24.3.40` alike. That takes the type which Revit's class table gives for the category, and `FLOOR` where there is none. The table isn't in the source. That it had no type for foundations in 2018 and 2020 and has `BASESLAB` now is what fits the exports. When it changed isn't known: no export read here by a Revit between 2020.0 and 24.3 has such an element.

So rvt-rs keeps `BASESLAB` on every release. Where an early exporter had a defect that a later one doesn't, it writes what today's writes (as for `IsExternal`, RE-573).

Two smaller differences are the exporter's age, too. Revit 2018 and 2020 write a `PitchAngle` for these slabs, 0 on the 22, and Revit 2020 a `Pset_SlabCommon` on the type. Revit 2024 writes neither.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=874def6dac59d66c09b7997dae9b3353443fc355 -f base=none -f samples=true \
  -f models="sample-*-rst*" -f probe=probe_2281_old_save_foundations -f scorers=none
```
