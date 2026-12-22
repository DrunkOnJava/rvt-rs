# RE-541: an HVAC zone lists its spaces

**Date:** 2026-12-22
**Issues:** #528; follows RE-528 (MEP spaces)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (2015, 2019, 2023 to 2027 saves)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of the 2024 saves, kept local: Revit 2024's of `rme_basic`, Revit 2026's of `rme_advanced`
**Probe:** `probes/examples/probe_native_records.rs --class ZoneElement`
**Status:** positive. All 51 zones of each file are Revit's

## 1. What was missing

An MEP model groups its spaces into the zones its air handling serves. Revit's IFC4 exports of `rme_basic` and `rme_advanced` hold 51 `IfcZone` each, and every one of their 87 spaces is in one. rvt-rs wrote none.

## 2. Where it is

A zone is a `ZoneElement` record. It lists its spaces in `m_spaceIds`, and its name is a saved built-in parameter of its own (-1114300).

`rme_basic` and `rme_advanced` are one building with the same 53 zones. Revit leaves out two: the project's default zone (`m_bDefault`), which holds the spaces put in no other, and one without a space.

## 3. What is written

As in Revit's exports: an `IfcZone` with the zone's own GlobalId, named `<name>:<ElementId>`, that groups its spaces, with `Pset_ZoneCommon` (`Reference` the name, `IsExternal` false) and `Pset_AirSideSystemInformation` (`Name`).

A zone whose spaces are all left out, as a linked model bounds them (RE-528), isn't written.

## 4. What it gives

On the 2024 saves of `rme_basic` and `rme_advanced` all 51 zones have Revit's GlobalId, name, spaces and property values, 87 spaces in each file. `rme_basic`'s 2023 save gives the same 51.

The other saves of the two projects gain their zones too, from 2015 to 2026, and no other model gains one ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51010894527)). No property value moves against Revit's in it, the IFC4 schema check finds nothing, and it passes the gates between saves of one project.

## 5. What is left

**Revit 2027.** Its files have no `ZoneElement`. The 2027 saves hold 52 `GenericZone` records in their place, with new ElementIds: a name (`m_strName`), a type of class `MEPSystemZoneElementType`, an outline and the spaces in it (`SpacesDefinedVolumeCell.m_spaceElemIds`). No export of a 2027 file at hand shows what Revit writes for them, so none is written.
