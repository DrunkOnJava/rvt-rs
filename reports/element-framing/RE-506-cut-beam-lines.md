# RE-506: a beam a column cuts holds a location line the reader skips; on `modelo_bim` Revit's Span is the line's and its Length the cut run's

**Date:** 2026-12-05
**Issues:** #2044; follows RE-122 (beams cut at the columns their records name), RE-362 (beam lines on Revit 2015 to 2023) and RE-428 (a beam's `Length`, `Span`, `Slope` and `Roll` from its line)
**Artefacts:** the held-out `modelo_bim` (Revit 2023, with Revit's IFC4 export; counts only), the other 17 held-out models (counts only), and Autodesk's structural samples saved by Revit 2015 to 2023 (`rst_basic` 2015 to 2023, `rst_advanced` 2015 and 2019; no Revit export)
**Probe and scorer:** `probes/examples/probe_2044_cut_beam_lines.rs`, `tools/re/beam_lines_vs_ifc.py`
**Runs:** Measure [47486301011](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47486301011) (`rst_basic` 2024, probe only, at `1d9be9ae`); [47483446712](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47483446712) (`modelo_bim`, `holdout=true`, at `1e9b5a1d`), [47484370684](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47484370684) (every held-out model, at `202b2148`, with the scorer's distance counts), [47485486763](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47485486763) (`modelo_bim`, the spent pairs and the BIM4LCA timber office at permit, at `f9cdf503`, with the Axis item counts and both probes) beside [47485488923](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47485488923) (the timber office with `main`'s scorer), and [47483478812](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47483478812) (the 11 structural samples, probe only, at `1e9b5a1d`)
**Status:** measured; the reader is unchanged. Why the 8 beams of #2044 get no line is read from the code and confirmed by the probe. What Revit's export gives them rests on those 8 beams of one file, all level, the file RE-122's cut was derived on, while the samples hold 1,034 cut beams with no Revit export.

## 1. Why the 8 get no line

`attach_beam_axes` (`src/research/partition_schema_mvp/framing.rs`) leaves out every structural-framing element a column cuts (`beam_column_cut`: it carries `BEAM_BODY_SOURCE_FIELD`) before it reads any line, so such a beam gets no `Length`, `Span`, `Slope` or `Roll` from one. Only the 32-bit record path cuts a beam: `recover_2023_records` is the one caller of `beam_column_trims`, so cut beams exist on Revit 2023 and earlier only. By then the beam's record box fields are the cut box's (`apply_beam_column_trim`), and a line running to the column centres would also fail the reader's inside-the-box test.

RE-428's probe, `probe_1697_beam_lines`, reads lines through `scan_bounded_lines`, which is gated to 2024 to 2027, so on `modelo_bim` (Revit 2023) it printed no line. That was the probe's gate, not the file: `probe_2044_cut_beam_lines` reads lines as the exporter does (`scan_beam_lines`, on the releases `beam_axis_read_on` names) and finds one on each of the 8. Every one is longer than the cut box's run along it, and none lies inside the cut box. RE-428 is corrected in four places.

## 2. What Revit's export gives them (`modelo_bim`, counts only)

| value | against the line | against the cut box's run |
| --- | ---: | ---: |
| `Pset_BeamCommon.Span` | 8 of 8 equal (within 1e-9 ft) | 0 of 8 |
| `Qto_BeamBaseQuantities.Length` | 0 of 8 (each 1 to 10 ft off) | 8 of 8 equal (within 1e-9 ft) |
| `Pset_BeamCommon.Slope` | 8 of 8 equal | |
| `Pset_BeamCommon.Roll` | held by Revit on 8; not read on a cut beam | |

All 8 lines are level, so `Slope` equal on 8 is 0 against 0 and proves little. Revit's export holds an `Axis` on all 8, but as an `IfcTrimmedCurve`, which the scorer does not read, so RE-428's third witness, the Axis curve, does not break the tie here. RE-428's rule (`Length` and `Span` both the line's length) held on 291 beams none of which rvt-rs cuts; on these 8 the two part. Autodesk's exporter (revit-ifc at `7fe314fddf`, `Source/Revit.IFC.Export/Exporter/PropertySet/PropertyUtil.cs`, `CreateBeamColumnBaseQuantities`; CLEANROOM.md source 5) takes `Length` from a parameter named `Qto_BeamBaseQuantities.Length` or one the user maps, and otherwise from the `ScaledLength` its type info carries, which `BeamExporter` sets from the body it extrudes, where it extrudes one.

No other model read here holds a cut beam with a Revit export. Among the held-out models, Gdynia 2021 (a Revit 2020 save) has 10 structural-framing elements and Vitoria 2018 one, none cut, and the rest none; the one spent pair, `bimspeed-vitoria-before-2018`, has none. BIMcollab's Revit 2015 example has 91 beams, none cut and none holding a line (RE-362), and the `racadv` export holds no `IfcBeam` (RE-362).

**Cross-check that the probe reads as the exporter does.** On the BIM4LCA timber office at permit, `probe_1697_beam_lines` with this branch's scorer prints byte for byte what it prints with `main`'s (47485486763 against 47485488923), so the scorer's additions change nothing where no beam is cut. `probe_2044_cut_beam_lines` there reads a line for the 7 beams `probe_1697_beam_lines` finds none for, the beams whose copies disagree (RE-428 §7, #1719), and Revit's `Length`, `Span`, `Slope` and `Roll` equal them on 7 of 7.

## 3. How many beams a change would touch

| sample | structural framing | cut by a column | with a line | line inside the cut box | not counted as longer than the cut run |
| --- | ---: | ---: | ---: | ---: | ---: |
| `rst_advanced` 2015, 2019 (each) | 397 | 333 | 333 | 0 | 3 |
| `rst_basic` 2015 | 159 | 120 | 120 | 0 | 3 |
| `rst_basic` 2016 to 2023 (each of 8) | 370 | 31 | 31 | 5 | 4 |

(The last column counts the cut beams the probe did not count as longer than their cut run: a line no longer than it, or a beam with no record box or no run in plan.)

That is 1,034 cut beams across 11 files, every one with a line, against 8 measured. It is a floor: only the structural samples were probed, and RE-362 counts beams on `rac_advanced` too. 40 of them have a line inside the cut box and 41 are not counted as longer than their cut run, cases none of the 8 shows.

## 4. Why the reader stays as it is

Writing `Span` and `Slope` from the line and `Length` from the cut run on every cut beam would give 1,034 sample beams values that no Revit export checks, on a rule from 8 level beams of the file the cut itself was fitted on. The samples' later saves do not check it either: the cut never runs on a 2024 to 2027 save, so there rvt-rs writes the line's length as `Length` (RE-428), the opposite of what the 8 show. What would decide it is Revit's own export of a structural sample saved by 2023 or earlier and by 2024, one that holds beams ending in columns.

## 5. What this leaves open on Revit 2024 to 2027

RE-428 writes the line's length as `Length` on every beam whose line is attached. Its "no beam is cut by a column in these models" read rvt-rs's own flag, which no 2024 file can set, so whether Revit's `Length` on a 2024 beam ending in a column is the line's or the cut length is not read. On the 8 above it is the cut length.

Autodesk's `rst_basic` shows what is at stake (Measure [47486301011](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47486301011), probe only). The 31 beams its 2023 save cuts are all in its 2024 save, by ElementId. There each has its line attached, inside its uncut record box and of the same length as in 2023 to 1e-9 ft. So by RE-428's rule rvt-rs writes the line's length as their `Length` on that save (the run reads the probe, not the export). One Revit export of that 2024 save would hold both answers by ElementId: Revit's `Length` and `Span` on 2024 beams ending in a column, and on the beams the 2023 save cuts.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=202b2148d352febfce2c92d85d8ae3d0f105617e \
  -f base=none -f holdout=true -f models="holdout-*" -f scorers=none \
  -f probe=probe_2044_cut_beam_lines -f probe_scorer=beam_lines_vs_ifc
gh workflow run measure.yml --ref main -f ref=1e9b5a1db87076f3d1715303afa678b6ac54da16 \
  -f base=none -f samples=true -f sample_years="2015 2023" -f models="sample-*-rst*" -f scorers=none \
  -f probe=probe_2044_cut_beam_lines -f probe_scorer=-
gh workflow run measure.yml --ref main -f ref=f9cdf50345ea9fe108774bef05470c07189fd9d5 \
  -f base=none -f holdout=true -f nordic=true -f models="holdout-modelo_bim spent-* nordic-office-timber-permit" -f scorers=none \
  -f probe="probe_1697_beam_lines probe_2044_cut_beam_lines" -f probe_scorer="beam_lines_vs_ifc beam_lines_vs_ifc"
```
