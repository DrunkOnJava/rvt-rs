# RE-611: A family extrusion's elliptical sketch curves

**Date:** 2026-11-25
**Issues:** #156 (the sketch-to-solid pipeline); Discussion #112 (STE1200's team). Follows RE-327, whose §5 left 137 extrusions of Autodesk's sample projects refused by name for a `GEllipse` in their sketch, and RE-311, which read the saved graphics' `GEllipse`.
**Artefacts:** Autodesk's sample projects as `research/autodesk-sample-projects.tsv` pins them, the 29 of them held locally: `rac_basic_sample_project` of Revit 2019 to 2027, `rst_basic_sample_project` of 2019 to 2024 and 2027, `rac_advanced_sample_project` of 2019, 2021, 2026 and 2027, `rme_advanced_sample_project` and `rme_basic_sample_project` of 2019 and 2027, `rst_advanced_sample_project` of 2019 and 2027, and the sample families of 2016, 2026 and 2027. The other 29 samples of the pin list were not run (§5).
**Probe:** `probes/examples/probe_re327_family_extrusions.rs` (a form line now says `ellipse true|false`, and the tallies count `built with an ellipse`, `no mesh, with an ellipse` and `ellipse MATCH|DIFFER, <mesh>`); reader: `src/research/native_form_geometry.rs`; export: `src/ifc/family_extrusions.rs`.
**Status:** positive on the samples run. Every extrusion refused for a `GEllipse` on them is built: 10 on each `rac_basic` save of 2019 to 2027, and none on the other 20 files. 9 on each save have a complete saved mesh, and all 81 match it under RE-327's tests, with every mesh vertex on the rebuilt surface. The tenth, a void, has no mesh and is not measured. On those 20 files every tally of the probe is the same as `main`'s, and so is every tally on the 9 `rac_basic` saves except the 10 forms each one gains. The default export is unchanged on the 11 local samples of 2024 to 2027. `rvt-ifc --family-extrusions` draws one more instance from its extrusions on each `rac_basic` save of 2024 to 2027, and nothing else changes. *Added on 2026-12-24 (§8):* all 137 are built, all 123 with a complete mesh match it, and the instance is Revit's own body.

## 1. The record

A sketch curve's driven curve (`CurveElem`'s `m_pCrv`, RE-327 §2) is a `GEllipse` where the line drawn is an ellipse or a partial ellipse. Its fields are the ones RE-311 read for the saved graphics' `GEllipse`: `m_center`, `m_xVec` and `m_yVec` (unit axes, at right angles), `m_xLen` and `m_yLen` (the semi-axes, feet), and `m_endParams`. The points are `m_center + m_xLen cos t m_xVec + m_yLen sin t m_yVec`, `t` from the first of `m_endParams` to the second, as for `GArc` with one radius per axis. On the samples run, every `GEllipse` read has orthonormal axes in its sketch plane, finite positive semi-axes and a range within one turn. The reader takes two equal parameters as a whole turn, as it does for an arc. No form read here has equal parameters, so that case is not measured. The single-curve form (one closed `GEllipse`, area 0.1595 ft²) has a range of one full turn.

## 2. The rebuild

The ellipse joins the loops as an arc does (RE-327 §3). The quantities the solid needs follow from the parametrisation:
- **Signed area.** The term `½∮(x dy − y dx)` is the arc's with `m_xLen · m_yLen` for `r²`, which is exact, because `(a cos t X + b sin t Y) × (−a sin t X + b cos t Y) = ab (X × Y)` for every `t`.
- **Extent along a direction.** Computed by the arc's method (`a cos t + b sin t`, with `a` and `b` scaled by each semi-axis). That code is now one helper for both curves.
- **Distance from a point.** It has no closed form. The reader takes the nearest of 256 samples per turn and refines it by Newton's method on the squared distance, kept inside the range.
- **Length.** Simpson's rule over 256 steps per turn. It feeds the chord allowance of the volume test (RE-327 §4), as an arc's length does.
- **Polygons for nesting.** Built as for an arc, at π/32 steps of the parameter.

A line's and an arc's values come out as before.

A revolution whose profile holds a `GEllipse` stays refused (`ellipse profile unsupported`). RE-391 to RE-394 measured revolutions on lines and arcs only.

## 3. Measured against the saved mesh

These are the probe's tests (RE-327 §4): the volume within the arcs' chord allowance and 1%, the bounding box within 0.01 ft, every mesh vertex within 0.01 ft of the solid's surface, and sampled surface points within 0.01 ft of the mesh. The results come from the probe on the 29 files, on this branch and on `main` `a79664d0`:

| | `main` | this change |
|---|---|---|
| unbuilt: `unsupported curve class GEllipse` | 10 on each `rac_basic` save, 2019 to 2027 | none |
| built with an ellipse | – | 90 (10 on each `rac_basic` save) |
| of them, with a complete mesh, matching | – | 81 of 81 |
| of them, differing | – | 0 |
| of them, with no mesh | – | 9 (one void on each save) |
| `MATCH, complete mesh` on each `rac_basic` save | 203 | 212 |
| any tally on the other 20 files | – | identical |

Over the 81 matches:
- **Mesh vertex to the rebuilt surface:** 0.000000 ft on every form.
- **Surface sample to the mesh:** 0.000117 to 0.000652 ft.
- **Bounding box:** 0.000033 to 0.000640 ft.
- **Volume:** the mesh's falls short of the solid's by at most 0.000014 ft³, never beyond the chord allowance (at most 0.000031 ft³).

All 81 match under the reader's default convention. The forms are the same on each save: one closed ellipse in `family-285361` (ExtrusionElem 1010958) and eight extrusions of 72 curves in 8 loops with 2 holes, in eight families. The void is 1039117 in `family-732643`.

## 4. The export

IFC4's `IfcIndexedPolyCurve` has line and arc segments and no elliptical one. `indexed_curve` writes an ellipse as chords. None lies more than `FLAT_ARC_SAGITTA` (1.6e-5 ft) from the ellipse, the depth below which an arc is already written as a chord. A chord over a parameter step `h` lies at most `h²/8` times the larger semi-axis from the ellipse. An ellipse that would take more than 4,096 chords leaves the instance on its saved mesh. Each instance is still checked against its own mesh, through the exact ellipse, before its body is replaced (RE-327 §7).

The comparison ran the current `main` (`a79664d0`) and this change on the 11 local samples of 2024 to 2027, with the two lines that hold the export's time (`FILE_NAME`, `IFCOWNERHISTORY`) set aside:
- **Default export:** identical on all 11.
- **`--family-extrusions`:** identical on 7. On `rac_basic` of 2024, 2025, 2026 and 2027, one more body is drawn from its family's extrusions, 13 to 14: the Miele fridge/freezer, `Miele MasterCool KF 1911 Vi:Miele Fridge/Freezer KF 1911 Vi`, instance 684791, written as an `IfcBuildingElementProxy`. No body that was replaced on `main` is left out.

No Revit export of these samples is on Measure, so this one body is checked only against its own saved mesh, not against Revit's IFC (it has been since, §8).

## 5. Not done

- *(Done in §8.)* The 29 samples of `research/autodesk-sample-projects.tsv` that are not held locally. RE-327 counted 137 `GEllipse` forms over all 58 samples, and 90 are accounted for here. The other 47 need the probe on Measure (`-f probe=probe_re327_family_extrusions -f samples=true -f sample_years="2015 2027"`).
- *(Done in §8.)* Revit's own IFC export of an instance drawn this way. None of the 251 bodies RE-327 §9 scored has an ellipse, and the one body this change adds is on a sample with no Revit export.
- Revolutions, sweeps and blends with an elliptical profile, and splines (`GNurbSpline`, `GHermiteSpline`) in an extrusion's sketch. These are still refused by name.
- Equal `m_endParams` read as a whole ellipse (§1), which no form here has.

## 6. Reproduce

```
cargo build --profile ci -p rvt-probes --example probe_re327_family_extrusions
target/ci/examples/probe_re327_family_extrusions rac_basic_sample_project.rvt | grep -E "ellipse true|^tally"
cargo build --profile ci --bin rvt-ifc
target/ci/rvt-ifc rac_basic_sample_project.rvt -o out.ifc --family-extrusions
grep -c "'family_extrusions'" out.ifc   # 14 on 2024 to 2027; 13 on main
```

## 7. Credit

The pipeline is STE1200's team's (Discussion #112); RE-327 reproduced its stages on Revit 2015 to 2027.

## 8. On every sample, and against Revit's own export (2026-12-24)

Measure ran the probe on 67 files, 54 sample projects and 13 families ([51638578098](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51638578098), commit `5ffbb8524`). It fetches Snowdon Towers too, but no probe runs on those five files there, so they were run locally. So were the saves of `rst_advanced` from 2024 to 2027, which it doesn't fetch and which have no ellipse.

| file | built with an ellipse | with a complete mesh, matching it | with no mesh |
|---|---:|---:|---:|
| `rac_basic`, on each of its 13 saves from 2015 to 2027 | 10 | 9 of 9 | 1 |
| Snowdon Towers Plumbing, 2024 (local only) | 6 | 6 of 6 | 0 |
| Snowdon Towers Structural, 2024 (local only) | 1 | – | 1 |
| all | 137 | 123 of 123 | 14 |

These are the 137 that RE-327 counted. No extrusion of any of these files is refused for a `GEllipse` now.

**Revit's export.** Revit 24.3.60 exported `rac_basic` 2024 in Autodesk's cloud (local only). With `--family-extrusions`, rvt-rs draws 14 of its instances from their families' extrusions, and the fridge/freezer 684791 is one of them. All 14 are Revit's own bodies: the box is the same within 5e-5 ft, and the volume and the surface within 0.0005 %.

`probe_export_ifc` takes `--family-extrusions` now, for a check like this one.
