# RE-544: a beam's Level on Revit 2015 to 2023

**Date:** 2026-12-22
**Issues:** #2395 (a contributor's Revit 2019 project, where 3,966 of its beams had no Level and 200 elements another than Revit's), #1980 (RE-119's rule rests on eight beams of one file); follows RE-119, RE-174, RE-175, RE-369 and RE-454
**Artefacts:** Autodesk's public samples `rst_basic` (2015 to 2024 saves), `rst_advanced` (2015 and 2019) and `rac_advanced` (2019, 2023 and 2024), pinned in `research/autodesk-sample-projects.tsv`; Revit 2024's own IFC4 export of `rst_advanced` 2019 (local only); 255ribeiro's `modelo_bim` (Revit 2023) and BIMcollab's Revit 2015 structural example, each with Revit's own export of it (local only)
**Probe:** `probes/examples/probe_re544_beam_levels.rs`, counts only
**Status:** Positive. Every beam of every `rst_basic` save of 2016 to 2023 has the 2024 save's Level, and all 397 of `rst_advanced`, 2015 and 2019, and all 8 of `modelo_bim` are in Revit's storey. One case has no answer, and is given no Level (section 5).

## 1. The question

From Revit 2024 on, rvt-rs reads a beam's Level from the second of the two id lists in its element record (RE-454), which holds its `Reference Level` (RE-174). On 2015 to 2023 it read the first list. Where that named none, or the beam's top was exactly at a Level's height, RE-119's rule took the Level at its top. Neither says what Revit says of a beam set lower than its Level, like the one the contributor looked up, 150 mm below.

## 2. Where the Level is

A beam names its Level in one of two ways in its own native record. Either it holds it (`FamInstCurveDriver.m_refLevelId`), or it lies on a sketch plane (`FamilyInstance.m_assocSketchPlaneId`) that lies on the Level (`OnDatumPlaneRef.m_datumPlaneId`). No beam of these files has both. A sketch plane may also lie on no Level.

The probe holds each list of the element record to both:

| save | beams | the beam's own Level: first list the same | second list names one | the sketch plane's: first list the same | second list the same | on a plane that lies on no Level | second list names one |
|---|---:|---:|---:|---:|---:|---:|---:|
| `rst_basic` 2015 | 159 | 45 of 45 | 0 | 0 of 114 | 0 (names none) | 0 | - |
| `rst_basic` 2016 | 370 | 355 of 355 | 0 | 3 of 12 | 9 (3 name none) | 3 | 3 |
| `rst_basic` 2017 to 2023, and 2024 | 370 each | 355 of 355 | 0 | 0 of 12 | 12 | 3 | 3 |
| `rst_advanced` 2015 | 397 | 69 of 69 | 0 | 0 of 328 | 0 (names none) | 0 | - |
| `rst_advanced` 2019 | 397 | 69 of 69 | 0 | 0 of 328 | 328 | 0 | - |
| `modelo_bim` 2023 | 8 | - | - | 0 of 8 | 8 | 0 | - |
| `rac_advanced` 2019 | 38 | 14 of 14 | 0 | - | - | 23 | 21 |
| `rac_advanced` 2023 | 38 | 14 of 14 | 0 | - | - | 23 | 23 |

So from 2016 on the second list names the Level of a beam that doesn't hold it itself, but for three of 2016 and two of `rac_advanced` 2019. The first list names another Level for it, that of what it is joined to, or none. On 2015 neither list holds it, and the sketch plane does.

## 3. The rule

On Revit 2015 to 2023 a beam or brace is on, in this order:

1. the Level its own record holds (RE-369);
2. the Level its element record's second list names, the highest of several (RE-454's rule);
3. the Level its sketch plane lies on;
4. what it was on before: the Level at its top (RE-119), else the first list's.

The first three are also written as its `Reference Level`, as on 2024.

## 4. What it gives

Each save's beams held to the 370 beams that have a Level in the project's 2024 save, whose `Reference Level` is Revit's on every one (RE-175):

| save | beams | the 2024 save's Level before | after | the same `Reference Level` before | after |
|---|---:|---:|---:|---:|---:|
| `rst_basic` 2016 | 370 | 358 | 370 | 355 | 370 |
| `rst_basic` 2017 to 2023 | 370 each | 355 each | 370 each | 355 each | 370 each |

Held to Revit's own exports:

- `rst_advanced`: 397 of 397 beams and members of the 2019 save in Revit's storey, and 397 of 397 of the 2015 save held to the same export, as before. RE-119's rule had 328 of them right because their tops are at the Level.
- `rst_basic` 2015 is the building of `rst_advanced`: 157 of the 157 beams both hold are in Revit's storey, as before.
- `modelo_bim`: 8 of 8 beams in Revit's storey, by the second list now. These are the beams RE-119's rule was made from.
- BIMcollab's example: 91 of 91 beams in Revit's storey, the two files' storeys paired by height. These beams hold their Level themselves.

The full measurement of this with three other changes ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51039302514)) moves no score of a storey, a property or a body against Revit's exports, the held-out ones included, and passes the gates between saves of one project. None of its models with a Revit export has a beam that only the second list or a sketch plane puts right, so that rests on the files above.

## 5. What is left

- **The 23 joists of `rac_advanced`** are hosted on a beam system and lie on a plane that lies on no Level. The 2019 save's second list names `01 - Entry Level` for 21 of them, and the 2023 and 2024 saves' `03 - Floor` for all 23. The first is the Level below them. No Revit export of the 2019 save holds them: the public one (three.js, IFC2X3) has no beam. So before 2024 such a joist is given no Level of its own, and is where its beam system is. The three beams of `rst_basic` on such a plane have no host, and their list is right on every save.
- **RE-119's rule** now stands only for a beam that none of the first three gives a Level: none on the `rst` saves above. It stays for files of 2008 to 2014, whose native records aren't read for this. #1980 asked for a second project with Revit's own export to hold it to: `rst_advanced`, where it had 328 of 328 right.
