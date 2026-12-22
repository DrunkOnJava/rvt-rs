# RE-545: before Revit 2024, a family's type is split by the symbol that draws each instance

**Date:** 2026-12-22
**Issues:** follows RE-167 (the same from 2024 on), RE-477 (older files' types) and RE-542 (which way a door opens)
**Artefacts:** BIM-Speed's Vitoria project, "ALD26 Before" (Revit 2018, CC BY 4.0, pinned in `research/holdout-archive-models.tsv`, spent) with Revit 2018's own IFC2X3 export of it; Autodesk's public samples `rst_basic`, `rst_advanced`, `rac_basic`, `rac_advanced` and `rme_basic`, pinned in `research/autodesk-sample-projects.tsv`; Revit 2024's own IFC4 exports of `rst_basic` 2024 and `rst_advanced` 2019 (local only)
**Probe:** `probes/examples/probe_re545_type_symbols.rs`
**Status:** Positive. On four older files every element that has a type in Revit's export too is in the same type object there, but for four sketched stairs and four elements beside them.

## 1. What was missing

Revit's export writes a door type once for each side its doors open to, and any family's type once for each variant of its shape. rvt-rs did so from Revit 2024 on (RE-167). On an older file it wrote one type object for all of them:

- a door type held doors of both sides, so it could say of none which way they open (RE-542);
- no door's, window's or cut column's type had Revit's GlobalId.

## 2. Where the file says it

A family instance's own record, `FamilyInstance`, names the symbol that draws it in its `InstanceInfo` (`m_symbolId`). That is its type, or a variant Revit made of it: for a wall of another thickness, the other side, a curtain wall's opening of another size. All releases from 2015 have it.

An instance that keeps a copy of its shape for itself, as a column that a slab cuts, has a `CopyGeomToInstGStep` in the record.

## 3. What Revit's exports make of it

Revit 2018's own export of the Vitoria project:

| class | elements | type objects | symbols | the type's GlobalId |
|---|---:|---:|---:|---|
| windows | 70 | 57 | 57 | the symbol's, as its sub-element 21: 57 of 57 |
| doors | 68 | 9 | 9 | the same: 9 of 9 |
| columns, each with a shape of its own | 114 | 114 | 33 | the column's, as its sub-element 2048: 114 of 114 |
| mullions | 206 | 17 | 17 | another, made for the export |
| pipe fittings | 202 | 108 | 108 | another |
| curtain panels | 67 | 5 | 5 | another |
| other | 43 | 16 | 16 | 2 the symbol's own, 14 another |

Each symbol has one type object there, and each type object one symbol. The two numbers are those of `IFCDoorSubElements.DoorStyle` (and `IFCWindowSubElements.WindowStyle`) and `IFCFamilyInstanceSubElements.InstanceAsType` in Autodesk's open-source exporter (`IFCSubElementEnums.cs`), which its versions up to 22.5 and its 23.1 use for a door or window. From 22.6 and 23.2.3 on it hashes that GlobalId with the door's side, as RE-167 found on 2024.

Which instances have a type of their own, in Revit 2024's exports:

| file | own type | with the step | shared type | with the step |
|---|---:|---:|---:|---:|
| `rst_basic` 2019, beams and columns | 25 | 25 | 375 | 0 |
| `rst_advanced` 2019 | 547 | 547 | 55 | 0 |

A foundation family, which Revit writes as a slab, shares its type even with the step (26 on `rst_basic`), and so does the one beam of the Vitoria project in Revit 2018's export.

## 4. The rule

On Revit 2015 to 2023:

- a family instance's type object is that of its symbol, with the symbol's GlobalId, for a door or window as its sub-element 21;
- an instance with a shape of its own has a type of its own, its sub-element 2048;
- a family written as a covering, a stair or a slab keeps its one type.

Where Revit made another GlobalId for the export, the symbol's own stands, as Revit has it from 2024 on.

## 5. What it gives

Each older file held to Revit's export of the same project, by ElementId:

| file | Revit's export by | typed in both | the type's GlobalId, before | after | the same elements in one type, before | after |
|---|---|---:|---:|---:|---:|---:|
| Vitoria 2018 | Revit 2018 | 1,278 | 538 | 759 | | |
| `rst_basic` 2019 | Revit 2024, of its 2024 save | 454 | 54 | 454 | 94 | 454 |
| `rst_advanced` 2019 | Revit 2024 | 905 | 305 | 905 | 319 | 905 |
| `rme_basic` 2023 | Revit 2024, of its 2024 save | 6,884 | 2,753 | 6,756 | 2,675 | 6,876 |

On the Vitoria project all 252 doors, windows and columns have it now, where none had. The 519 left are the mullions, panels, fittings and the like whose GlobalId Revit 2018 made for that export. On `rme_basic` the 124 doors have the GlobalId of an older exporter, and the 4 stairs are drawn as sketches.

Which way each door opens, held to the same project's 2024 save, where rvt-rs says what Revit's export says (RE-542):

| save | doors the 2024 save says it of | the same, before | after | another |
|---|---:|---:|---:|---:|
| `rac_advanced` 2019 and 2023 | 77 each | 8 each | 77 each | 0 |
| `rac_basic` 2015 and 2023 | 10 each | 3 each | 10 each | 0 |
| `rme_basic` 2023 | 107 | 0 | 107 | 0 |

FULLRUN

## 6. What is left

- Revit 2022's and 2023's own exports of a door weren't at hand. Which of the two GlobalIds they have depends on the exporter's version.
- Of the Vitoria project's 66 doors whose operation Revit 2018 wrote, rvt-rs says 2, and none wrongly. The other 64 are of one family, whose leaf hangs 0.13 ft beyond the reach RE-542's rule gives a door's box about its type's origin. That rule is of Revit 2024's exporter; Revit 2018's had another.
- The one beam of the Vitoria project has a type of its own here and Revit's shared one there.
