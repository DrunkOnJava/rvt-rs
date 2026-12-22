# RE-523: before Revit 2024 a wall's type is in its own record, and a list of ids is no type's name

**Date:** 2026-12-21
**Issues:** #2394 (WallanceLee's report, which this answers); follows RE-111 (a wall's type picked from its reference list), RE-180 and RE-451 (a list of one id read as a name), RE-185 (`m_WallAttributesId`), RE-230 (a curtain wall type's name), RE-440 and RE-462 (a curtain wall by its type)
**Artefacts:** Autodesk's sample projects saved by Revit 2015 to 2024, as `research/autodesk-sample-projects.tsv` pins them, and Einhoven (Revit 2023, MIT). The project of the report, saved by Revit 2019, is not shared; what is said of it is its owner's count.
**Probe:** `probes/examples/probe_2394_wall_types_pre2024.rs`
**Status:** positive. On three held-out projects of Revit 2018, 2020 and 2021 every one of 834 walls has the type name Revit's own export gives it, where 667 had. In 33 old saves of Autodesk's samples every wall has the name a later save of the project gives it, but for one that was edited in between. That no list of ids is read as a name any more rests on hand-made bytes and on the owner's file, since no public file holds one where a name is looked for.

## 1. The report

On one Revit 2019 project, rvt-rs's `TypeName` was Revit's on 8,139 of 8,187 elements. The other 48, all walls, had names of unrelated characters, such as `䢽E䢾E䢿E吓` for wall 4540593. Its `Type Id` was 4540595, two after its own.

## 2. What was read

Read as 32-bit numbers, that name is 4540605, 4540606, 4540607 and the first half of a fourth: a list of ElementIds. In a file of Revit 2015 to 2023 a list of ids is framed as a name is:

```text
a name      ff ff ff ff · u16 tag · u32 n · n UTF-16 units
a list      ff ff ff ff · u16 tag · u32 n · n u32 ElementIds
```

So the first half of a list of `n` ids reads as `n` letters. From 2024 an id has 64 bits, and the zeros in it are no letters.

The reader looked for a wall's type among the ids its element record names, by the name each one's element data frames, and took the one named by the fewest categories (RE-111). An element that only one wall names, and whose data holds such a list, so had a "name" and won over the wall's real type. A sketch, which lists its curves, would be one; which element 4540595 is was not looked at. A curtain wall's type frames no name at all, so there nothing stood against it: 26 of the report's 48 have a curtain wall type.

RE-180 met the same thing with a list of one id, and drops a name of one letter for it.

## 3. What is read now

- **The type.** A wall's own native record names its type in `m_WallAttributesId`, and the type's record holds its name in `SymbolInfo.m_name`, a curtain wall type's too. On Revit 2015 to 2023 a wall takes both, in place of the pick. The two records are the ones its type's Function already comes from, so no pass over the file is added.
- **A list of ids** of two or more, each one an element the file declares, is passed over where a name is looked for. The name after it is taken only from the element's own data. That still serves floors, roofs and ceilings, whose type is picked as before.
- **A wall of a curtain wall type** is a curtain wall by its type on 2015 to 2022 too, as on 2023 to 2027.

## 4. The old pick against the wall's own record

The probe on 33 saves and Einhoven (Measure [50946473906](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50946473906)). Every wall's own record names a type with a name. In each save:

| save | walls | the pick was the wall's type | another element | none |
|---|---:|---:|---:|---:|
| `rac_advanced`, 2015 to 2023 (each) | 180 | 146 | 0 | 34 |
| `rac_basic`, 2015 to 2022 (each) | 56 | 44 | 3 | 9 |
| `rac_basic`, 2023 | 56 | 40 | 7 | 9 |
| `rme_advanced`, 2015 and 2019 (each) | 166 | 133 | 0 | 33 |
| `rme_basic`, 2015, 2019 and 2023 (each) | 166 | 133 | 0 | 33 |
| `rst_basic` 2016 to 2023, `rst_advanced` 2015 and 2019 | 9, 6 | all | 0 | 0 |
| Einhoven, 2023 | 2 | 1 | 0 | 1 |

- Every "none" is a curtain wall.
- The three of `rac_basic` had a material as their type: `Finishes - Exterior - Timber Cladding`, for walls of `Wall - Timber Clad`.
- Four more on 2023 had the element named `p` (RE-180).

No list of ids was read as a name in any of them.

## 5. Before and after

Both tables are of one run, Measure [50950202678](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50950202678).

**Against Revit's own exports,** on the three held-out projects with walls that Measure holds, counts only:

| held-out project | walls | Revit's type name before | after |
|---|---:|---:|---:|
| Vitoria, Revit 2018 | 367 | 343 | 367 |
| Frigento, Revit 2020 | 77 | 64 | 77 |
| BIMWhale Advanced, Revit 2021 | 390 | 260 | 390 |
| all | 834 | 667 | 834 |

With its type a wall has its layers too: on BIMWhale 389 of the 390 walls now stand between Revit's own two faces, within 0.001 ft, where 259 did. No value that Revit's exports contradict was added on any of them.

**Against a later save.** The exported family and type name of each wall of Autodesk's samples, against the export of the same project's 2024 save (`rst_advanced`: 2019), by ElementId:

| | walls | the same name before | after |
|---|---:|---:|---:|
| `rac_advanced`, 2015 to 2023 | 1,620 | 1,348 | 1,620 |
| `rac_basic`, 2015 to 2023 | 504 | 400 | 503 |
| `rme_advanced`, 2015 and 2019 | 332 | 266 | 332 |
| `rme_basic`, 2015, 2019 and 2023 | 498 | 432 | 498 |
| `rst_basic`, 2016 to 2023, and `rst_advanced`, 2015 | 78 | 78 | 78 |
| all | 3,032 | 2,524 | 3,031 |

The one left is wall 418079 of `rac_basic`'s 2015 save, a `Cavity wall_sliders` there and a `Wall - Timber Clad` from 2016 on: the wall's own record and the old pick say so alike, so the model was edited. A later save is read by the same reader, so this table can't catch an error the two share. The one above can.

A wall that now has its type also has what comes with it: its layers and material, its type object and its type's parameters.

## 6. What is still open

- **Floors, roofs and ceilings** before 2024 still take the pick. Their own records may name their type as a wall's does.
- **The report's 48**: their owner's to confirm.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=879bb573bddd8f5c1ee3ba82f28d81363a0174cc -f base=none -f samples=true -f sample_years="2015 2023" \
  -f models="einhoven sample-*" -f scorers=none -f probe=probe_2394_wall_types_pre2024
gh workflow run measure.yml --ref main -f ref=af94138e82438c8f4157eee926006b3c1c57570b -f base=986791aaacc52e6bfc31ebb9b97314e371d13a68 \
  -f nordic=true -f r2025=true -f samples=true -f holdout=true -f keep_ifc=true
```
