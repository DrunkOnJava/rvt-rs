# RE-513: a wall foundation's type is named only in its native record

**Date:** 2026-12-06
**Issues:** #2318; follows RE-240 and RE-275 (system types named from native records) and RE-512 (#2281, wall foundations as `IfcFooting` `STRIP_FOOTING`)
**Artefacts:** Autodesk's `rst_basic` sample, saves of 2024 to 2027 (`research/autodesk-sample-projects.tsv` pins them), and `rac_basic`, saves of 2024 to 2027. The oracle is two IFC4 exports of `rst_basic`'s 2024 save, by Revit 24.3 and by Revit 26.5, made on Autodesk's cloud engine (local, not redistributable).

**Status:** positive (cause read; the fix's measurement is in §3).

## 1. What Revit writes

Both exports name each of `rst_basic`'s 4 wall foundations `Wall Foundation:Bearing Footing - 900 x 300:<ElementId>`, give it `Reference` `Bearing Footing - 900 x 300` and type all four by one `IfcFootingType` `STRIP_FOOTING`, one GlobalId between them. The 24.3 export also writes the `ObjectType` `Wall Foundation:Bearing Footing - 900 x 300`; the 26.5 exports write no `ObjectType` on any foundation or slab, with either of the two export setups held. rvt-rs wrote each as `StructuralFoundation-<ElementId>`, with no `ObjectType`, no type object and no `Reference`.

## 2. Cause

`probe_2318_wall_foundation_types` ([run 47687686942](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47687686942) on `rst_basic` 2024; [run 47689280522](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47689280522) on `rst_basic` and `rac_basic`, 2024 to 2027):

- Each wall foundation's reference list holds ElementId 85113, the one type record of the Structural Foundations category, and `unique_type_reference` picks it, as `attach_system_type_names` does. Each one's native `ContFooting` record names the same type in `m_typeId`.
- No element data holds a name for 85113 (`find_element_data_names`), and `attach_type_picks` attaches a pick only with a name, so the wall foundations get no type.
- Type 85113's native record is a `ContFootingType` whose `SymbolInfo.m_name` is `Bearing Footing - 900 x 300`, on each save of both projects (`rac_basic` holds the type and no wall foundation).

The fix reads the name there: `native_element_types` gains a `ContFooting` that names its `ContFootingType` in `m_typeId`, beside the pipe, wall sweep, ramp and Level, and a wall foundation named that way takes the family `Wall Foundation`, the name Revit's ENU exports give it (a system family's name is not in the file; one ENU save backs it). A family instance of the category has a `FamilyInstance` record, which the entry does not match.

## 3. Measured

Native names alone, at `4d47a386` against `main` ([run 47695362241](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47695362241), exports kept): exports moved on `rst_basic`'s 2024 to 2027 saves and Snowdon Towers Structural only, and its 2015 to 2023 saves stay identical; held out, 25 of 25 exports and 7 of 7 diagnostics are identical ([run 47695371422](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47695371422)). By Tag on the 2024 save, each of the 4 wall foundations' name, type, type GlobalId and `STRIP_FOOTING` equal both exports', and its `ObjectType` equals 24.3's.

Before 2024: the native read is refused on 2015 to 2022 by its default releases, and on 2023 it ran on no save at first: recovery reads 2015 to 2023 saves in a branch of their own, which returned before the 2024 steps that name types. This report first put that save's miss down to `native_json::element_id` reading only the 2024 shape of an ElementId, read from the code; with #2326 reading both shapes, that save's export was still byte-identical to `main`'s (Measure run 47731929140). #2337 runs the step in that branch: on `rst_basic`'s 2023 save the 4 wall foundations are named, and by Tag their name, `ObjectType`, `Reference`, type and `STRIP_FOOTING` equal Revit 24.3's export of the project's 2024 save (Measure run 47745621544; held out, 25 of 25 identical, run 47745632586). No export of a 2023 save holds a wall foundation. #2338 widens the read to every native release for wall foundations alone: on `rst_basic`'s 2016 to 2022 saves the 4 are named, equal by Tag to the same export on 2016 and 2022 (Measure run 47753301592). On the held-out project saved in Revit 2021, whose export is Revit's own IFC2X3, all 11 take Revit's type and `Reference`, but their family differs from Revit's, as it does for every system family on that file, likely because Revit localizes it (#2339; run 47753311501).

`Reference` did not: Revit's exports write the type's name as `Pset_FootingCommon.Reference` on every footing they hold (4 in each of three `rst_basic` exports, 9 on Snowdon Towers Structural, all wall foundations), equal to rvt-rs's type name on each by Tag, and rvt-rs wrote none, since that set was not among those a Revit export had confirmed (`CONFIRMED_REFERENCE_SETS`). It joins them for `STRIP_FOOTING` only. Revit's two exports of `rst_advanced`'s 2019 save (by 24.3 and 26.5, each upgrading the file on open, so neither is Revit 2019's own export) write its 294 foundations as `IfcSlab` `BASESLAB` and no footing, where rvt-rs writes them as `IfcFooting` with no predefined type on saves before 2024 (RE-512's rule covers 2024 to 2027), so a footing set on them would be one Revit doesn't write.

With the `Reference`, at `6435f192` against `main` ([run 47699752682](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47699752682), exports kept): the same 5 exports differ, and against the first run's, with ids left out, each `rst_basic` save from 2024 to 2027 gains exactly 4 `Pset_FootingCommon` sets, each with its `Reference` and relation, and Snowdon Towers Structural 9, with nothing removed; `rst_advanced`'s 2015 and 2019 saves stay identical. By Tag the `Reference` equals Revit's on all 4 in 24.3's and 26.5's exports of the 2024 save, and on Snowdon's 9 in 26.5's. The same-project gates pass; held out, 25 of 25 exports and 7 of 7 diagnostics are identical ([run 47699762503](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47699762503)).

## 4. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=02cdd75d851318da1db514e1cf6141d0e3be3754 -f base=none -f samples=true -f sample_years="2024 2027" \
  -f models="sample-*-rstbasicsampleproject sample-*-racbasicsampleproject" \
  -f probe=probe_2318_wall_foundation_types -f probe_scorer=- -f scorers=none
```
