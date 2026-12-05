# RE-506: a beam a column cuts holds a location line the reader skips; on `modelo_bim` Revit's Span is the line's and its Length the cut run's

**Date:** 2026-12-05
**Issues:** #2044; follows RE-122 (beams cut at the columns their records name), RE-362 (beam lines on Revit 2015 to 2023) and RE-428 (a beam's `Length`, `Span`, `Slope` and `Roll` from its line)
**Artefacts:** the held-out `modelo_bim` (Revit 2023, with Revit's IFC4 export; counts only), the other 17 held-out models (counts only), and Autodesk's structural samples saved by Revit 2015 to 2023 (`rst_basic` 2015 to 2023, `rst_advanced` 2015 and 2019; no Revit export)
**Probe and scorer:** `probes/examples/probe_2044_cut_beam_lines.rs`, `tools/re/beam_lines_vs_ifc.py`
**Runs:** Measure [47486301011](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47486301011) (`rst_basic` 2024, probe only, at `1d9be9ae`); [47483446712](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47483446712) (`modelo_bim`, `holdout=true`, at `1e9b5a1d`), [47484370684](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47484370684) (every held-out model, at `202b2148`, with the scorer's distance counts), [47485486763](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47485486763) (`modelo_bim`, the spent pairs and the BIM4LCA timber office at permit, at `f9cdf503`, with the Axis item counts and both probes) beside [47485488923](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47485488923) (the timber office with `main`'s scorer), and [47483478812](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47483478812) (the 11 structural samples, probe only, at `1e9b5a1d`)
**Status:** measured; the reader is unchanged. Why the 8 beams of #2044 get no line is read from the code and confirmed by the probe. §2 to §5 rest on those 8 beams of one file, all level, the file RE-122's cut was derived on. §6 (2026-12-05) adds Revit 2024's cloud exports of two structural samples: a cut beam's `Span` is its line on 368 of 369, its `Length` is not, and the cut bodies miss Revit's.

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

All 8 lines are level, so `Slope` equal on 8 is 0 against 0 and proves little. Revit's export holds an `Axis` on all 8, an `IfcTrimmedCurve` on an `IfcLine` trimmed by two points, which the scorer reads since §6's change (Measure [47546566015](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47546566015), scorer at `3fe1888f`). It equals the line and `Span` on all 8, and differs from `Length` on all 8, so here `Length` parts from Revit's own Axis. RE-428's rule (`Length` and `Span` both the line's length) held on 291 beams none of which rvt-rs cuts; on these 8 the two part. Autodesk's exporter (revit-ifc at `7fe314fddf`, `Source/Revit.IFC.Export/Exporter/PropertySet/PropertyUtil.cs`, `CreateBeamColumnBaseQuantities`; CLEANROOM.md source 5) takes `Length` from a parameter named `Qto_BeamBaseQuantities.Length` or one the user maps, and otherwise from the `ScaledLength` its type info carries, which `BeamExporter` sets from the body it extrudes, where it extrudes one.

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

Writing `Span` and `Slope` from the line and `Length` from the cut run on every cut beam would give 1,034 sample beams values that no Revit export checks, on a rule from 8 level beams of the file the cut itself was fitted on. The samples' later saves do not check it either: the cut never runs on a 2024 to 2027 save, so there rvt-rs writes the line's length as `Length` (RE-428), the opposite of what the 8 show. What would decide it is Revit's own export of a structural sample saved by 2023 or earlier and by 2024, one that holds beams ending in columns. §6 has two, and they do not support writing `Length` from the cut run.

## 5. What this leaves open on Revit 2024 to 2027

RE-428 writes the line's length as `Length` on every beam whose line is attached. Its "no beam is cut by a column in these models" read rvt-rs's own flag, which no 2024 file can set, so whether Revit's `Length` on a 2024 beam ending in a column is the line's or the cut length is not read. On the 8 above it is the cut length.

Autodesk's `rst_basic` shows what is at stake (Measure [47486301011](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47486301011), probe only). The 31 beams its 2023 save cuts are all in its 2024 save, by ElementId. There each has its line attached, inside its uncut record box and of the same length as in 2023 to 1e-9 ft. So by RE-428's rule rvt-rs writes the line's length as their `Length` on that save (the run reads the probe, not the export). §6 reads Revit's export of that save: there `Length` is the line on all 31.

## 6. Addendum (2026-12-05): Autodesk's structural samples exported by Revit 2024

I ran two cloud exports by Revit 2024 (24.3) on Autodesk's Design Automation engine, with base quantities on:

- `rst_basic` saved by 2024;
- `rst_advanced` saved by 2019, which the 2024 engine opened and upgraded.

Both IFCs stay local: they are Autodesk's samples exported through a cloud service, and Measure can't fetch them. The 2024 cloud engine has been checked against desktop Revit for walls, slabs, plates, doors, members and proxies, but not for beams. Each is scored by ElementId with `tools/re/beam_lines_vs_ifc.py`, against the probe lines of Measure 47483478812 (the 2023 and 2019 saves) and 47486301011 (the 2024 save).

**A cut beam's `Span` and `Length`.**

| | cut beams | `Span` = line | `Length` = line | `Length` = cut run | Axis curve = line |
| --- | ---: | ---: | ---: | ---: | ---: |
| `rst_basic`: the 2023 save's cut beams in the 2024 export | 31 | 31 | 31 | 3 (beams whose cut run is their line) | 31 |
| `rst_advanced` 2019 | 333 | 329 | 329 | 0 of 331 | 330 |
| `modelo_bim` (§2; Revit 26.2, Measure 47546566015) | 8 | 8 | 0 | 8 | 8 |

Three of `rst_advanced`'s 4 misses are lines the probe misread. They are exactly the 3 where the scorer finds Revit's Axis curve different from the line. 127308 gives a 0.41 m line where Revit's Axis is 13.21 m, and 132740 and 133227 give 0.32 m vertical lines on beams whose Axes are 4.76 m and level. The fourth, 128135, is read right (its Axis equals the line), and its `Length` is 0.1 mm off. So `Span` is the line on 368 of the 369 cut beams whose line was read right, across three files.

`Length` is the line in Autodesk's samples. On `modelo_bim` it is the cut run, and there it also parts from Revit's own Axis curve, which is the line. So the line alone does not give `Length`. Every correctly read cut line is level, so `Slope` has not been tested on a sloped cut beam. A reader change would write a wrong `Span` on the 3 misread lines. The inside-the-box test can't tell them apart on a cut beam: all 3 lie outside the cut box, but so does every one of `rst_advanced`'s 333 cut lines, the right ones included. And it is the exporter's own reader that picks those lines, not only the probe.

**Cut bodies against Revit's.** I kept rvt-rs's exports of the 2023 and 2019 saves (Measure 47546433833, `main` at `510456e0`), where each cut beam's body is `partition_element_record_column_cut`. Each body's long extent (the first principal axis of its mesh) was measured against Revit's:

- `rst_basic` (the 2023 save's bodies against Revit's export of the 2024 save): rvt-rs's body is longer on all 31, by 0.04, 0.08 or 0.22 ft.
- `rst_advanced`: none of the 333 is within 0.01 ft. 299 are shorter than Revit's, 141 of them by 0.80 to 0.82 ft, and 34 longer.

The ruler holds on #2273's export of the 2024 save: by ElementId, all 232 of its saved-mesh beams are within 0.01 ft of Revit's, 198 of them beams Revit stops short of their line, and all 138 it leaves along their line are not. The control shows the cause is not the cut alone. Revit's bodies stop short of their lines on uncut beams too:

- On `rst_basic`'s 2024 save, `main`'s 345 beams along their line are within 0.01 ft of Revit's bodies on 27, exactly the 27 whose Revit body reaches its line. The other 318 are longer, most by 0.44 or 0.52 ft, cut back as in #1839; which element each end meets is not read. The 25 saved-mesh beams are all within.
- On `rst_advanced`, Revit's uncut bodies are 0.6 to 1.6 ft shorter than their lines on 41 of 42.

Two caveats apply: the engine has not been checked for beams, and `rst_advanced` is Revit 2024's regeneration of a 2019 file.

**RE-428's rule on a Revit 2024 file.** On `rst_basic`'s 2024 save, rvt-rs's own export at `ff5574d8` (Measure 47545314992) gives, out of 370 beams:

- `Length` and `Span` equal to Revit's on 321, different on 49 (both scorers allow 1e-5 relative; the quantity scorer's floor is 1e-6 and the property scorer's 1e-5);
- `Slope` equal on 370 at the property scorer's bar, read in radians, where the beam scorer's 1e-6 of a turn finds 14 different (45.00055 degrees against 45);
- `Roll` missing on 112.

On the 63 beams whose line differs from Revit's `Length` at 1e-6, Revit's own Axis equals the line. Its `Length`, though, is up to 0.7 mm shorter than that Axis on 59 and 0.3 mm longer on 4. Why is unread.

**No reader change.** A cut beam's `Span` from its line rests on 368 level beams in three files. Its `Length` rests on nothing read. The cut body sits inside #1839's wider gap.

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
# §2's Axis (a probe's scorer comes from -f ref, so it names the commit holding the trimmed-line reader)
gh workflow run measure.yml --ref main -f ref=3fe1888f46b00d5dbeb70e80cbee8c9ef1134402 \
  -f base=none -f holdout=true -f models="holdout-modelo_bim" -f scorers=none \
  -f probe=probe_2044_cut_beam_lines -f probe_scorer=beam_lines_vs_ifc
```

§6's two cloud exports are local only and cannot be reproduced by Measure; the counts above come from `tools/re/beam_lines_vs_ifc.py`, `qtos_vs_ifc.py` and `psets_vs_ifc.py` run on them, and from each body's first principal axis measured with IfcOpenShell.
