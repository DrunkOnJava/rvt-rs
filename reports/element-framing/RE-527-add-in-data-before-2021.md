# RE-527: an add-in's data on an element no longer hides the element's record on Revit 2015 to 2020

**Date:** 2026-12-21
**Issues:** #2395 (WallanceLee's report); follows RE-280 §3 (the catalogue that failed) and RE-507 (an old element's Level and type name from its own record)
**Artefacts:** Autodesk's sample projects saved by Revit 2015 to 2020, as `research/autodesk-sample-projects.tsv` pins them
**Probe:** `probes/examples/probe_2395_native_reads_by_class.rs`
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of the same projects' 2024 saves, kept local: Revit 2026's of `rme_advanced`, Revit 2024's of `rme_basic`
**Runs:** Measure [50984015927](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50984015927) (`main` at `0b254504`) and [50984019168](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50984019168) (with this), the samples of 2015, 2019 and 2023
**Status:** positive. Every value it adds on Autodesk's samples is Revit's, and WallanceLee's doors and windows have Revit's types again. Their beams' missing Level has another cause

## 1. The report

On a structural project saved by Revit 2019, rvt-rs gave 3,966 of 4,664 beams no Level. Where it had read a beam's own record the Level was Revit's, 698 of 698. For the others it had none, and the first thing to rule out was that those records weren't read.

## 2. Why a record isn't read

A Revit add-in can store data of its own on an element (Extensible Storage). Each stored value is laid out by a schema the add-in declared, and `Global/Latest` holds the file's catalogue of those schemas. A record with such data can be read past it only with the catalogue.

The catalogue's fields have a spec, `ESField.m_specTypeId`, from Revit 2021. Revit 2015 to 2020 save a unit type in its place, `m_unitType`, an `int32`. rvt-rs asked for the first on every release. So on an older file with any schema the whole catalogue failed, and with it every record that holds a stored value. RE-280 had measured the failure and left it.

Neither value says how the data is laid out, so the unit type is taken for what it is and not read further.

## 3. What it hid

Four of the twelve samples saved by Revit 2015 and 2019 hold such records: their duct and pipe fittings. rvt-rs reads a fitting's joins and the direction of its flow from its own record. Held to Revit's exports of the same projects' 2024 saves, by element and connector index:

| file | connections written before | now | of those in Revit's export, before | now | ports with Revit's direction, before | now |
|---|---:|---:|---:|---:|---:|---:|
| `rme_advanced` 2015 | 2,825 | 2,895 | 2,804 | 2,874 | 5,890 of 7,059 | 6,537 |
| `rme_basic` 2015 | 2,865 | 2,937 | 2,859 | 2,931 | 5,981 of 7,161 | 6,641 |
| `rme_advanced` 2019 | 2,748 | 2,895 | 2,748 | 2,895 | 5,714 of 7,100 | 6,579 |
| `rme_basic` 2019 | 2,770 | 2,938 | 2,770 | 2,938 | 5,723 of 7,172 | 6,653 |

All 457 connections it adds are in Revit's export. The 27 of the two 2015 files that aren't were written before. The other eight samples of those years and the four of 2023 export as before.

## 4. On the reporter's project

WallanceLee ran the commit `4f53a572`, which holds this change, on the project of the report ([#2395](https://github.com/DrunkOnJava/rvt-rs/issues/2395#issuecomment-7938166827)). Its catalogue of 9 schemas is read, and so is the record of every one of its 4,790 beams, 736 doors and windows and 15 site objects.

- **Types.** 123 doors and windows had lost their type name (#2394). All 736 now have the name and type Revit gives them.
- **Levels.** 4,054 beams still have none: their records are read, and no member of them names a Level. So this was not what hid it, and #2395 stays open.
