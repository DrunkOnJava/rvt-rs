# RE-590: a beam's line from its own record, and the roll of a turned one

**Date:** 2026-12-24
**Issues:** #2358 and #2357 (a contributor's roof truss), #1016 (base quantities); follows RE-428 (a beam's length, span and slope from its line), RE-276 (a beam's roll) and RE-561 (a long native record is read whole)
**Reference exports:** Revit's own of `truss-f24.rvt` (a contributor's extract, Revit 2024), and of Autodesk's `rst_basic` 2024, `rst_advanced` 2019, Snowdon Towers Structural 2024 and `rac_advanced` 2026 (all local only)
**Reader:** `src/research/partition_schema_mvp/framing.rs` (`driver_line`), `src/ifc/export_content.rs` (`add_beam_roll`)
**Status:** FRAMINGSTATUS

## 1. Seventeen beams without a span

Revit's export gives every framing element of the truss its `Span` and `Slope`. rvt-rs left them out on 17 of the 67: the truss's four chords and 13 of its web members.

rvt-rs looks for a beam's line in the first part of its data. These 17 have a record of over 100,000 values, with many bolts cut into them, and the line comes later. The record itself says where: `m_pCrv` of its `FamInstCurveDriver` names it. So a beam that has no line from the first search takes the one its record names, if that lies in the beam's box, too. It's for the values alone. The body stays as it is.

## 2. Roll

`Pset_BeamCommon.Roll` is the beam's Cross-Section Rotation parameter (`RollCalculator` in Autodesk's open-source exporter revit-ifc). rvt-rs wrote it only where the rotation its record stores is 0, since no model measured until then had another. These five have. Every framing element that has a rotation in its record, and what Revit's export has as its roll:

| stored rotation | elements | Revit's roll |
|---|---:|---|
| 0, not a truss's web | 1,293 | 0 |
| 45, 41.24, 38.9, 11 or 8.5 degrees, either way | 144 | the same |
| a truss's web, -90 degrees | 35 | 0 |
| a truss's web, -45 degrees | 8 | 45 |

So a truss's web members, the ones with structural usage 12, store a quarter turn less than the parameter says, on both projects that have one. Everything else stores the parameter.

An element whose usage isn't read gets a roll only where its rotation is 0, as before.

## 3. Measured

FRAMINGTABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
```
