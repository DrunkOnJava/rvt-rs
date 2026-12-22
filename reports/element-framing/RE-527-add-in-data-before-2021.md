# RE-527: an add-in's data on an element no longer hides the element's record on Revit 2015 to 2020

**Date:** 2026-12-21
**Issues:** #2395 (WallanceLee's report); follows RE-280 §3 (the catalogue that failed) and RE-507 (an old element's Level and type name from its own record)
**Artefacts:** Autodesk's sample projects saved by Revit 2015 to 2020, as `research/autodesk-sample-projects.tsv` pins them
**Probe:** `probes/examples/probe_2395_native_reads_by_class.rs`
**Status:** positive on Autodesk's samples. Whether it is what WallanceLee met is open until they have run it.

## 1. The report

On a structural project saved by Revit 2019, rvt-rs gave 3,966 of 4,664 beams no Level. Where it had read a beam's own record the Level was Revit's, 698 of 698. For the others it had read nothing.

## 2. Why a record isn't read

A Revit add-in can store data of its own on an element (Extensible Storage). Each stored value is laid out by a schema the add-in declared, and `Global/Latest` holds the file's catalogue of those schemas. A record with such data can be read past it only with the catalogue.

The catalogue's fields have a spec, `ESField.m_specTypeId`, from Revit 2021. Revit 2015 to 2020 save a unit type in its place, `m_unitType`, an `int32`. rvt-rs asked for the first on every release. So on an older file with any schema the whole catalogue failed, and with it every record that holds a stored value. RE-280 had measured the failure and left it.

Neither value says how the data is laid out, so the unit type is taken for what it is and not read further.

## 3. What it hid

RESULT
