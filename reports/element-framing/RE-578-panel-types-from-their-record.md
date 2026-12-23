# RE-578: before Revit 2024 a curtain panel's or mullion's own record names its type too

**Date:** 2026-12-23
**Issues:** #2468 (WallanceLee's Revit 2019 project, and WallanceLee's reading of its records); follows RE-532 (any family instance can name its type itself), RE-477 (the rule) and RE-367 (these parts' types from their reference lists)
**Artefacts:** Autodesk's `rac_basic` saved by Revit 2018, `rac_advanced` by 2019 and by 2023 (pinned in `research/autodesk-sample-projects.tsv`)
**Reader:** `rvt::research::native_instance_types`
**Status:** Positive. It gives every part the type RE-367's rule gives it, and needs no guess about a list. TYPESTATUS

## 1. The gap

On Revit 2015 to 2023 a panel's or mullion's type was the one id in its element record's reference list that has a name and no record of its own (RE-367). On a roof of WallanceLee's project 29 of 217 panels came out as `CurtainWallPanel-<id>` with no type, though their lists do name the type, `玻璃`.

RE-532 already asks any family instance's own native record for its type where the list gives none, and it asked these 29 as well. It looked the answer up among `FamilySymbol` records, and a panel's type isn't one. WallanceLee read two of them: the type is a `SysPanelFamSym`, as is the unnamed copy that draws the panel, and that copy's `m_masterId` is the type.

## 2. The rule

A panel's type is a `SysPanelFamSym` and a mullion's a `SysMullionFamSym`. Both have the members of a `FamilySymbol`:

- the instance's `m_masterSymbolId` names the type,
- the type's `SymbolInfo.m_name` is its name,
- the type's `m_familyId` names a `Family`, whose `m_name` is the family's.

On `rac_basic` 2018, panel 423100 names the type 232758, `Glazed`, of family 12609, `System Panel`. The symbol its `InstanceInfo` names, 978909, has no name and has 232758 as its master.

So rvt-rs takes these two classes too, with the master symbol as the type, which is the id RE-367's rule gives. That rule is left for a part whose own record can't be read.

## 3. What it gives

TYPERESULT

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <a panel's id> <its m_masterSymbolId>
```
