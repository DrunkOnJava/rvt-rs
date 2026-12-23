# RE-536: a family can hold its types' IFC class among its own parameters

**Date:** 2026-12-22
**Issues:** #792 (plumbing fixtures' class); follows RE-45 (the four IFC export parameters), RE-417 (which values Revit acts on)
**Artefacts:** BIM4LCA office as built and housing (concrete) as built (Revit 2024, MIT); flowbim's `AA-SingleDwellingHouse` (Revit 2026, held out)
**Reference exports:** each project's own Revit export
**Probe:** `probes/examples/probe_native_records.rs` (prints any record by ElementId)
**Status:** positive. The house's six plumbing fixtures have Revit's class and predefined type, and no export of an open model moves

## 1. What was missing

An element's IFC class can be chosen in Revit by four built-in parameters: "Export to IFC As" and "IFC Predefined Type" of the element, and the same two of its type. RE-45 reads each as an entry of the element's or type's own parameter values:

```text
i64 BuiltInParameter · u32 n · n UTF-16 units
```

A family that has the type's two among its own family parameters stores them elsewhere, and rvt-rs read none of those. It showed on a house measured as a held-out project: its six plumbing fixtures are `IfcSanitaryTerminal` in Revit's export because their families say so. rvt-rs had them right only as long as every plumbing fixture was one (RE-531).

## 2. Where it is

A family type's record, a `FamilySymbol`, holds a `FamilyParams` with the family's own parameters. Each entry has the parameter's id (`m_paramId`) and one value for each kind (`m_str`, `m_value`, `m_int`, `m_elemId`). In the stream the value stands before the id:

```text
u32 n · n UTF-16 units · f64 0 · i32 0 · i64 -1 · i64 BuiltInParameter · ...
```

| model | types with an entry there | with a value | what it says |
|---|---:|---:|---|
| BIM4LCA office as built | 78 | 53 | `IfcDoorType`, `DOOR` |
| BIM4LCA housing as built (concrete) | 9 | 7 | `IfcWindowType`, `WINDOW` |
| the house | 9 | 9 | `IfcSanitaryTerminal` with `WASHHANDBASIN` or `TOILETPAN`, `IfcWindowType` with `NOTDEFINED`, `IfcFurniture` |

A type has the parameter in one place or the other. On the office and the housing no type has both, and no `FamilyInstance` has one in a `FamilyParams`. An empty text is no value.

## 3. What it gives

On the house all six fixtures are `IfcSanitaryTerminal` with the predefined type Revit's export gives the element and its type: three `WASHHANDBASIN`, two `TOILETPAN` and one `NOTDEFINED`. Before, the fixtures had none and their types `NOTDEFINED`. (Exported on one machine with this change, since a held-out file leaves Measure as counts only.)

On the twelve BIM4LCA files, which hold the other two rows of the table, every export is byte for byte the one before (run [50996696453](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50996696453)): their families say `DOOR` and `WINDOW`, which rvt-rs wrote already.

## 4. What is left

- Two of the house's windows are of a type whose family says `NOTDEFINED` outright, and Revit's export writes that. rvt-rs writes `WINDOW`, as for a type that says nothing. It is one type on one held-out file, so no rule is made from it.
- Revit 2015 to 2023: rvt-rs reads none of the four parameters there (RE-417).
