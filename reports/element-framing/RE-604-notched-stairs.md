# RE-604: a precast stair that ends in a notch

**Date:** 2026-12-24
**Follows:** RE-52 (runs drawn from their sketch), #824 (landings drawn from their outline) and RE-603 (their volumes)
**Files:** Autodesk's `rac_basic`, saved by Revit 2015 to 2024, and Revit 2024's export of the last one, made in Autodesk's cloud (local only)
**Reader:** `stairs_with_a_notch` (`src/research/native_stairs.rs`), `leave_notched_stairs_to_their_meshes` (`src/research/partition_schema_mvp/stair_bodies.rs`)
**Status:** positive on one project

## 1. What was wrong

A precast run can end in a notch: a strip at its top that rests on the floor or landing above, which has a cut to receive it. rvt-rs draws a run of Revit 2024 and later from its sketch, and a landing from its outline. Neither says anything about a notch. On `rac_basic` both of its precast stairs were off:

| part | before | Revit |
|---|---:|---:|
| flight 513309, volume | 0.7101 m³ | 0.7397 m³ |
| flight 513309, length in plan | 0.90 m | 1.00 m |
| landing 725396, volume | 3.573 m³ | 3.489 m³ |

The `NetVolume` of that flight was wrong with it. The other flight, 725046, was drawn from its saved shape already, as the stairs of files before 2024 are, and it's right.

## 2. What the file says

The stair's type has the notch: `StairsType.m_geomUnjoinedEndCutStyle` is 1, and `m_notchExtension` and `m_notchThickness` are both 0.1 m. That's the strip in Revit's export.

So a run or landing of a precast stair whose type has that style, and a length for it, isn't drawn from its sketch or outline any more. It gets the shape that Revit saved for it, which has the notch and the cut. All of these have one. A part without a saved shape would be drawn as its record's box.

54 files were searched. Most of them have such a type, but only two projects have stairs of it: `rac_basic` two, and the BIM4LCA housing four in concrete and one in timber. The housing's notch has a length of 0, so there's none to draw, and nothing changes there.

## 3. Measured

Both flights and the landing have Revit's volume now, within 1e-5 of it. The landing's `NetVolume` wasn't written before. The flight keeps its `Length` and the landing its `PitchAngle`, which are Revit's, too, though neither is drawn from what gives them any more. Nothing else in that export changes, and the run and the landing are as in the saves of 2015 to 2023.

On the full Measure ([51560185953](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51560185953), commit `d7611c71d`) it changes four of the 127 exports: `rac_basic` as saved by Revit 2024 to 2027. In that run the two parts had lost their `Length` and `PitchAngle`, which a later commit keeps. With it, on the project's 13 saves ([51588916089](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51588916089), commit `fb5c56a6f`), the same four change, and in the 2024 save it's these two bodies and one more set of quantities.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_native_records -- model.rvt --class StairsType
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc revit.ifc
cargo test --test integration notched_stairs
```
