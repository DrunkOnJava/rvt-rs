# RE-519: a rolled steel section's fillets are in its type

**Date:** 2026-12-21
**Issues:** #1839 (found while scoring its beams, RE-517); follows RE-103 and RE-104 (I sections of beams and columns) and RE-365 (the same on Revit 2017 to 2023)
**Artefacts:** Autodesk's `rst_basic` sample saved by Revit 2023 and 2024 and its Snowdon Towers structural sample saved by Revit 2024
**Reference exports:** Autodesk's cloud Revit, 24.3 for `rst_basic` 2024 and 26.5 for Snowdon, kept local (RE-506 §6)
**Status:** positive

## 1. The value

RE-103 reads an I section's width, height, web and flange from its type's value block, each an entry `f64 feet · ff×8 · i64 parameter` (`ff×4 · i32` on Revit 2017 to 2023). The radius of the fillet between the web and each flange is one more entry of the same block, under parameter −1005528:

| type | sample | −1005528 | the section's area with it | the same with square corners |
|---|---|---:|---:|---:|
| 200UB25.4 | `rst_basic` | 0.3504 in (8.9 mm) | 3,230 mm² | 3,162 mm² |
| W18x55 | Snowdon structural | 0.6875 in | 16.46 in² | 16.06 in² |
| W8x10 | Snowdon structural | 0.6875 in | 3.29 in² | 2.89 in² |
| W12X26 | Snowdon structural | 0.30 in | 7.64 in² | 7.56 in² |

The published section area of a 200UB25.4 (AS/NZS 3679.1) is 3,230 mm², and its fillet 8.9 mm. Snowdon's W shapes store 0.6875 in on most sizes, more than the steel tables give a W8x10. Revit draws the stored one: its body has 3.31 in².

## 2. Against Revit's bodies

The volume of every beam and column that rvt-rs draws as an I section, divided by Revit's, before and with the fillet, from the exports of Measure [50909353597](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50909353597) and [50913949513](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50913949513) (exports kept, scored here):

| sample (local only) | members | before | with the fillet | within 0.5% before | after |
|---|---:|---:|---:|---:|---:|
| `rst_basic` 2024, beams and columns | 35 | 0.978 | 1.0000 | 0 | 35 |
| `rst_basic` 2023, beams, against the 2024 export | 11 | 0.978 | 1.0000 | 0 | 11 |
| Snowdon Towers Structural 2024, beams | 377 | 0.874 to 0.990 | 1.0000 on 376 | 0 | 376 |
| Snowdon Towers Structural 2024, columns | 40 | 0.985 to 0.996 | 1.0000 | 2 | 40 |

The one beam still 2.6% off is the one whose end is within 5 cm of Revit's and not on it (RE-517). The beams' ends are RE-517's: without them a beam's extra length hides the missing corners.

## 3. What rvt-rs does

`IfcIShapeProfileDef.FilletRadius` is written where the type stores a radius that fits between web and flange, and the glTF draws the arcs. The element's record says it in `SectionFilletRadius`. Where the type stores none, or its copies disagree, the corners stay square, as before.

`tests/steel_sections.rs` holds the 11 rolled beams of `rst_basic`'s 2023 save to the 8.9 mm and the 3,230 mm².

## 4. Not covered

- Tees, channels and angles, which rvt-rs draws from the record's box or the saved mesh.
- Revit 2015 and 2016, which hold these values under ids of the document's own (RE-365).
- Welded sections. None is in a model that can be checked here.
