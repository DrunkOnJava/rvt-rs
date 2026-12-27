# RE-637: a railing's symbol stores its Length

**Date:** 2026-12-27
**Issues:** #1016 (W7). Follows RE-254, whose rule it replaces
**Status:** Positive. Every railing measured has Revit's `Length`, level, on a stair or on a slope, of lines, arcs or helices
**Artefacts:** the BIM4LCA office as built and at permit and the housing on terrain at permit (Revit 2024), six R2025 models with stairs, and the 40 pinned Autodesk samples of 2015 to 2027 that hold a railing
**Tools:** `probes/examples/probe_re637_railing_lengths.rs`, `tools/re/qtos_vs_ifc.py`

## 1. Where the value is

RE-254 found no length in a railing's own record, and rebuilt it from the path's sketch and the stair's risers and treads. That worked where the path is one line along the stair's runs, on 4 of the office's 41 railings.

The record also names a symbol, `BaseRailing.m_baseRailingSymbolId`. That `BaseRailingSym` holds `m_approxLength`, and names the railing back in `m_baseRailingId`. `m_approxLength` is Revit's `Qto_RailingBaseQuantities.Length`:

| model | railings with a `Length` in Revit's export | equal to `m_approxLength` |
|---|---:|---:|
| office as built | 41 | 41 |
| office at permit | 41 | 41 |
| housing on terrain at permit | 2 | 2 |
| R2025: straight, ending without a riser, without risers, monolithic, spiral, and with a gable roof | 12 | 12 |

Equal is within 1e-6 ft or one part in a million. Despite its name the value is exact on all 96. They include what RE-254 left open: the 20 stair-well railings with a placement offset, the spiral stairs, and the railings on ramps and floors.

## 2. Is there always one symbol?

The probe reads each `BaseRailing` and `BaseRailingSym` record. On the 40 samples with a railing, each of the 735 railings names one symbol that is read, that names it back, and whose length is above zero. Snowdon Towers Architectural has 36 more symbols than railings; none is named by a railing.

## 3. Older releases

There is no Revit export with railings from before 2024 here. What can be checked is the same project saved in several releases:

| project | saves read | railings | lengths equal to the 2024 save's |
|---|---|---:|---|
| `rac_basic` | 2015 to 2027 | 10 | all, on every save |
| `rme_basic` | 2015, 2019, 2023 to 2027 | 14 | all, on every save |
| `rme_advanced` | 2015, 2019, 2024 to 2027 | 14 | all, on every save |
| `rac_advanced` | 2021 to 2027 | 22 | all, on every save |
| `rac_advanced` | 2015 to 2020 | 22 | the project was redrawn after 2020: 9 of the 22 ids are in the 2024 save, 1 with the same length. The six saves are read alike |

So the field is read on 2015 to 2027. The stair a railing is aggregated under stays on 2024 to 2027, where it was measured.

## 4. The change

`native_stairs::railing_records` reads the railings and their symbols in one pass, and the second pass over sketches, stairs and runs is gone. A railing whose symbol is not read, names another railing or has no positive length gets no `Length`.

| `qtos_vs_ifc.py` | before: equal, missing | after: equal, missing |
|---|---|---|
| office as built | 38,536, 1,509 | 38,573, 1,472 |
| office at permit | 38,962, 1,339 | 38,999, 1,302 |
| housing on terrain at permit | 1,461, 12 | 1,463, 10 |

Nothing else in the census moves: one value differs on each office file before and after, a mullion's `Length`, and rvt-rs writes no quantity that Revit doesn't.

On the pinned samples each export gains one `Length` on each `IfcRailing` it writes and changes in nothing else. `rac_advanced` has 35 of those for 22 railings on 2021 to 2023, as the railings of a multistorey stair are written on each storey.

## 5. Open

- What `m_approxLength` approximates. No railing measured shows a difference.
- A railing whose symbol serves several railings, if Revit makes one. It would get no `Length`.
