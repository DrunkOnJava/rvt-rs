# RE-590: a beam's line, length and roll from its own records

**Date:** 2026-12-24
**Issues:** #2358 and #2357 (a contributor's roof truss), #1016 (base quantities); follows RE-428 (a beam's length, span and slope from its line), RE-276 (a beam's roll) and RE-561 (a long native record is read whole)
**Reference exports:** Revit's own of `truss-f24.rvt` (a contributor's extract, Revit 2024), and of Autodesk's `rst_basic` 2024, `rst_advanced` 2019, Snowdon Towers Structural 2024 and `rac_advanced` 2026 (all local only)
**Reader:** `src/research/partition_schema_mvp/framing.rs` (`named_curve`, `attach_beam_lengths`, `roll_of`), `src/ifc/export_content.rs` (`add_beam_length`, `add_beam_roll`)
**Status:** exported by default. The five projects are local only, so no test in the repository holds these values

## 1. Beams without a span

Revit's export gives every framing element of the truss its `Span` and `Slope`. rvt-rs left them out on 17 of the 67: the truss's four chords and 13 of its web members. On `rst_advanced` 2019 it left them out on 333 of 375 beams.

rvt-rs looks for a beam's line in the first part of its data. The truss's 17 have a record of over 100,000 values, with many bolts cut into them, and the line comes later. The record itself says where: `m_pCrv` of its `FamInstCurveDriver` names it. So a beam that has no line from the first search takes the one its record names, if that lies in the beam's box, too.

A beam that a column cuts, as those of `rst_advanced` are, was passed over altogether, because its box is the cut one and says nothing of its line. It takes the line its record names as it is. That's for the values alone. The body stays what it was.

## 2. Length

Revit's `Span` and `Length` aren't always the length of the line. On 111 of the 1,808 straight beams and braces it's up to 0.96 mm more or less: 4,242.6 mm on a brace of 4,242.641, 157 7/8 inches on one of 4,010.48 mm.

The symbol that a framing element is drawn with (`InstanceInfo.m_symbolId`) stores a length of its own, `m_Length` of its `StructSetbackSymFamRef`. That's Revit's on every straight one. Why it's rounded on some isn't known.

Five beams are curved. Revit has the arc's length there. On three the symbol's is the same to 0.05 mm, and Revit's is the symbol's. The other two are drawn on an arc 43 mm inside their own, and their symbol's length is 16.7 mm less. So the symbol's length is taken where it's within a sixteenth of an inch of the curve's, and the curve's elsewhere.

## 3. Roll

`Pset_BeamCommon.Roll` is the beam's Cross-Section Rotation parameter (`RollCalculator` in Autodesk's open-source exporter revit-ifc). rvt-rs wrote it only where the rotation its record stores is 0, since no model measured until then had another. These five have:

| stored rotation | elements | Revit's roll |
|---|---:|---|
| 0, not a truss's web | 1,624 | 0 |
| 45, 41.24, 38.9, 11 or 8.5 degrees, either way | 144 | the same |
| a truss's web, -90 degrees | 35 | 0 |
| a truss's web, -45 degrees | 8 | 45 |
| an upright arch, -90 degrees | 2 | 0 |

So a truss's web members, the ones with structural usage 12, store a quarter turn less than the parameter says, on both projects that have one. The two arches may do the same. Two aren't enough to tell, and they get no roll. Everything else stores the parameter.

An element whose usage isn't read gets a roll only where its rotation is 0, as before.

## 4. Measured

Framing elements with Revit's value, of those that Revit's export writes in the same class:

| | elements | `Span`, before | now | `Slope`, before | now | `Roll`, before | now |
|---|---:|---:|---:|---:|---:|---:|---:|
| the truss, Revit 2024 | 67 | 50 | 67 | 50 | 60 | 10 | 67 |
| `rst_advanced` 2019 | 397 | 38 | 397 | 54 | 384 | 42 | 395 |
| `rst_basic` 2024 | 370 | 321 | 370 | 370 | 370 | 258 | 370 |
| Snowdon Towers Structural 2024 | 917 | 895 | 917 | 915 | 915 | 915 | 917 |
| `rac_advanced` 2026 | 37 | 37 | 37 | 37 | 37 | 37 | 37 |
| together | 1,788 | 1,341 | 1,788 | 1,426 | 1,766 | 1,262 | 1,786 |

`Length` in the base quantities goes with `Span`, on the 834 of the three exports that have those. No value differs from Revit's any more, where 95 did, and none is written that Revit's export doesn't have.

The full Measure has none of these five with Revit's export beside it, and on the models it does have no `Span`, `Slope`, `Roll` or `Length` moves, but for `rac_advanced`'s saves of 2015 to 2020. There four more beams have their line. That export is an IFC2X3 one, which writes `Slope` and `Span` on no beam, so the values it doesn't have go from 357 to 365 ([run 51494321288](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51494321288)).

## 5. What's left

- 17 upright members have no `Slope`. Revit's export has 0 on each. By the exporter's source that's the slope of the largest face on top of the member (`SlopeCalculator`), which isn't read.
- The five curved beams have no `Slope` either, where Revit's is 0, for the same reason.
- 25 purlins of Snowdon Towers are beams here and members in this export, by Revit 2026. Revit 2024 writes a purlin as a beam (RE-507).

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/psets_vs_ifc.py rvt-rs.ifc revit.ifc
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc revit.ifc
```
