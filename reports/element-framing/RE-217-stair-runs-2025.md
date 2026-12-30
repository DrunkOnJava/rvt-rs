# RE-217: A Revit 2025 stair run's treads and risers, from its native records

**Date:** 2026-10-24
**Issues:** #357 (stair flights not yet drawn). Follows RE-52 (a run's side profile from its sketch and run type), RE-92 (a run's ends) and puzzbobb's reading of `StairsRun.m_endWithRiser` by name (#357, 2026-10-05).
**Artefacts:** puzzbobb's `R2025_Models.zip` (Apache-2.0, #356, `research/r2025-models.tsv`, sha256 `8673d803fb0b9b6aa20d08448eeed16eb34222566bfaf7a2dc761c064dc30d6a`), with Revit's own IFC4 export of each model:

| file | sha256 |
|---|---|
| `13_Rooms_Stairs.rvt` | `dec47104b7794ab3f78094842df8a88d121a598f7c7e94948828d062b7ac684a` |
| `13_Rooms_Stairs.ifc` | `5480d5a37439a0f7080cdf92799e2efe5f88a35a69322734d46c5912bac6c69b` |
| `14_Rooms_Stairs_endwithriserOFF.rvt` | `f799ab0e8804ab5cd3e004188ca51822f66c1530cba6b057af1e28b68318c8a5` |
| `14_Rooms_Stairs_endwithriserOFF.ifc` | `f2b767316c16e2775fd070714937276656c8c4a4cad25942a58be17b9f35e8b2` |
| `15_Rooms_Stairs_NoRisers.rvt` | `650ed28b7894ccea2c0747c309860aae2cf927c47624474f5fd88e6ad6ac348f` |
| `15_Rooms_Stairs_NoRisers.ifc` | `6a074508e288d4819e3c4ce46dbec0fe03aa2f6f05dd0238c5c31ddcea60ad75` |
| `16_Rooms_Stairs_Monolithic.rvt` | `b8095380e20593317e7905023b1d616bf419e9bfdb987c8434e789c84efb1b6f` |
| `16_Rooms_Stairs_Monolithic.ifc` | `a56e38df2dc6f25d00c670613b2a8e58ce7c8e05ed9e13cfd9e26e7f7854f93f` |
| `17_Rooms_Stairs_Spiral.rvt` | `18040175103afcc6a57f9bf3e9ab4d7eadf112f9e39151318173aa39d9fe8099` |
| `17_Rooms_Stairs_Spiral.ifc` | `b4f7f3a0c6ea75eb7d989730aaf22ff6bf6108bc43d2e6ca7b8ea4cfe2b0e5b2` |

Measure fetches the archive and stores none of it.
**Probe:** `examples/probe_357_native_runs.rs`. **Scorers:** `tools/re/stair_bodies_vs_ifc.py`, `tools/re/run_types_vs_ifc.py`.

**Status:** positive on the two straight runs with treads and risers (models 13 and 14); the other three keep their box.

## 1. What was missing

RE-52 and RE-92 draw a straight run from its sketch (its bounded lines), its run type and its ends, all found at byte anchors measured on Revit 2024. None of those anchors is found on Revit 2025, so every R2025 flight was its record box: on model 13, 317.83 ft³ where Revit's flight is 4.49 ft³ (`stair_bodies_vs_ifc`, Measure run [40140290382](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40140290382)).

## 2. The run's native records

`native_document::extract_graphs` decodes a run's record by its file's own schema. A `StairsRun` record holds, by member name:

- on the run: `m_actualRunWidth`, `m_bottomElevation`, `m_beginWithRiser` and `m_endWithRiser`, and `m_stairsId`, its stairs;
- one `StairsTreadInfo` per tread, in order of `m_startRiser.m_specifiedIdx`: `m_origin`, where the tread's own riser meets the run's centre line, at the riser's top; `m_actDepth`; `m_runDirProj`, the plan direction the run climbs; `m_riserDir`, along the riser; and `m_runType`, 0 for a straight run and 2 on the spiral.

On model 13 the run (12642) has 8 treads, each 0.91864 ft deep, climbing along +X, with origins 0.57058 ft apart in height. The run's sketch follows: its origin is the first tread's origin less half the width across the run, at the bottom elevation; its risers are at each tread's distance along the run and one tread depth past the last; its riser height is the first origin's height over the bottom elevation. A run is read only where every tread agrees with that to 1e-6 ft (one depth, one direction, on the centre line, one riser height per step) and the run begins with a riser.

The run type's construction is named on its `StairsRunType` record: `m_treadThickness`, `m_riserThickness`, `m_nosingLength`, `m_structuralDepth`, `m_hasMonolithicSupport`, `m_hasTread`, `m_hasRiser`, `m_riserIsSlanted` and `m_riserTreadConnection`, with its name on its `SymbolInfo`.

## 3. Which run type

A run's native record does not name its run type. Its root names its stairs (`m_stairsId`) and its tread-riser symbol (`m_triserSymId`), and no object anywhere in its graph holds the id of a `StairsRunType` (the probe's `typeref` search, Measure run [40145190288](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40145190288)). Two places do:

- the run's element record. Its reference list names exactly one `OST_StairsRuns` type definition (RE-28's `unique_type_reference`), which is how RE-52 finds a 2024 run's type;
- the stairs' type. The run's `StairsElement` names its `StairsType` in `m_typeId`, and that names its default run type in `m_runTypeId`.

Revit lets one run take a type other than its stairs' default, so the two can differ; only the first is stored per run. `tools/re/run_types_vs_ifc.py` compares both with the Tag of the `IfcStairFlightType` Revit relates each flight to (Measure run [40147064143](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40147064143)):

| model | runs | own record type = Revit's | stairs' default = Revit's | the two differ |
|---|---:|---:|---:|---:|
| R2025 models 13 to 17 (Revit 2025) | 5 | 5 | 5 | 0 |
| BIM4LCA office as built (Revit 2024) | 35 | 35 | 35 | 0 |
| BIM4LCA office at building permit (Revit 2024) | 35 | 35 | 35 | 0 |

No measured run has a type of its own, so these files do not tell the two apart. rvt-rs takes the record's, the one stored per run, and a run whose record names no one run type keeps its box. Models 13 to 15 take type 2333, "Non-Monolithic Run:50 mm Tread 10 mm Riser" in Revit's export, and 16 and 17 take 2338, "Monolithic Run".

## 4. What rvt-rs does

`attach_native_stair_run_bodies` reads each run's own run type from its element record (§3). `native_stairs::native_runs` then reads each run's sketch, riser height and ends, and its type's construction and name, in one `extract_graphs` pass, and each run is drawn as RE-92's `run_side_profile` draws a 2024 run, with the type's id and name. A run whose records do not give a sketch, or whose type the profile does not draw, keeps its box. It runs on Revit 2025 (`NATIVE_RUN_REVIT_VERSIONS`), the release measured.

## 5. Measured

`stair_bodies_vs_ifc`, Measure run [40148021632](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40148021632), this change against `main`:

| model | run | before | after | Revit |
|---|---|---|---|---|
| 13 | 12642 | box, 317.832 ft³ | 4.490337 ft³, every Revit vertex within 1.7e-6 ft of rvt-rs's surface | 4.490337 ft³, 104 vertices |
| 14 (end with riser off) | 12642 | box, 316.419 ft³ | 4.428920 ft³, every Revit vertex within 1.4e-6 ft of rvt-rs's surface | 4.428920 ft³, 98 vertices |
| 15 (no risers) | 12765 | box | box | |
| 16 (monolithic) | 13476 | box | box | |
| 17 (spiral) | 13665 | box | box | |

On 13 and 14 the solids are Revit's: the volumes agree to the sixth decimal and every vertex of Revit's body lies on rvt-rs's surface. Revit's mesh splits each riser face at the riser's thickness (0.0328 ft, 10 mm), which adds a vertex pair per riser (104 against rvt-rs's 88 on model 13, 98 against 84 on 14), so the scorer's exact-vertex test still counts them as different. Each flight also carries its type's name: `type_objects_vs_ifc` TypeName equal to Revit's goes from 21 to 22 of 25 on each model.

The other three keep their box, each for its own reason:

- 15: its type has no risers (`m_hasRiser` false). RE-52's profile draws treads and risers, and a riserless run is a set of separate treads (#357), which it does not draw.
- 16: a monolithic run with upright risers. RE-92 draws a monolithic run only with slanted risers.
- 17: a spiral run (`m_runType` 2), whose sketch the straight-run rule rejects.

Core Interior, Einhoven, the four RE1 models, the other 21 R2025 models and both BIM4LCA office files are byte-identical, as are their diagnostics (Measure run [40149007983](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40149007983), this change rebased onto `main` at cc7051b3; models 13 and 14 give the same export as in run 40148021632). The office's runs are Revit 2024 and are drawn by RE-52 or kept as boxes, as before.

## 6. What it does not cover

- Spiral runs (§5). Monolithic runs with upright risers are drawn since §7, riserless ones without a nosing since §9.
- A run whose own type differs from its stairs' default: none was measured (§3). rvt-rs takes the run's own, which is the one Revit stores per run.
- Releases other than 2025. The members are the same on 2024: on the BIM4LCA office, `native_runs` reads the sketch of 34 of its 35 runs (the probe's `native` lines). All 34 are monolithic with upright risers, as model 16 is, so the profile draws none of them, and 2024 runs are still drawn by RE-52 from its byte anchors, measured on Snowdon Towers. Those 35 office flights, with model 16, are the oracle for drawing a monolithic run with upright risers.

## 7. Addendum (2026-10-24): monolithic runs with upright risers

RE-92's monolithic profile draws each riser from the step's inner corner, the nosing length behind the riser line, up to its nosing on the line. With no nosing the riser runs straight up the riser line whether the type calls it slanted or upright, so the profile is the same. `monolithic_side_profile` now also takes a monolithic type with upright risers where its nosing is 0. Every monolithic run measured has no nosing: model 16's "Monolithic Run" (type 2338) and the BIM4LCA office's 35 "Monolithic Run" flights, all with a structural depth of 0.4921 ft.

`stair_bodies_vs_ifc`, Measure run [40150690633](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40150690633), against `main` (beb01811):

| model | flights | before | now |
|---|---:|---|---|
| R2025 model 16 (Revit 2025, native path) | 1 | box, 237.31 ft³ | 14.748815 ft³ against Revit's 14.748816, every Revit vertex within 2.2e-6 ft of rvt-rs's surface |
| BIM4LCA office as built (Revit 2024, RE-52 path) | 35 | every flight its box | 5 with Revit's volume and every Revit vertex on rvt-rs's surface; 29 at 94.1% to 96.4% of Revit's volume; the spiral run 3057703 its box |
| BIM4LCA office at building permit | 35 | every flight its box | the same |

The five that match are 1440878, 1503045, 2598348, 2861134 and 2867922. On each of the other 29 a vertex of Revit's body lies 0.544 to 0.612 ft from rvt-rs's surface, which is the run's structural depth over the cosine of its pitch on each storey (0.5436, 0.5475, 0.5543, 0.5577 and 0.6124 ft): the vertical depth of its soffit below the inner corners. Which part of those 29 bodies differs is not measured yet. It is the same depth by which Revit's landing underside follows a flight's soffit below the landing's slab (RE-214 §3), so the likely remainder is the soffit where a flight meets a floor or a landing, which RE-92's profile cuts at the run's base and its last riser line.

Model 16's `IfcStair` is 14.75 ft³ against Revit's 15.29: Revit's stair holds 0.54 ft³ more than its flight, in a part rvt-rs does not draw. Every other model's IFC is byte-identical: Core Interior, Einhoven, the four RE1 models and the other 22 R2025 models.

## 8. Addendum (2026-10-24): where a monolithic run's underside ends

§7 left 29 office flights at 94.1% to 96.4% of Revit's volume. `tools/re/flight_junctions_vs_ifc.py` (Measure run [40153963831](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40153963831), on a branch that adds it to the Measure script's IFC scorers) lists every vertex of Revit's body off rvt-rs's surface. On each short flight they are at its start. Revit's start face reaches below the run's base: 2859204's to 181.5323 ft, its base 182.0866 less 0.5543 ft, which is the run's structural depth over the cosine of its pitch, where its underside meets its first riser line. RE-92's profile cuts the underside at the base instead. The flights that matched are cut at their base, as RE-92 draws them.

Two members of each run's `StairsRun` record, read by name (`examples/probe_357_native_runs.rs`, Measure run [40154688351](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40154688351)), tell them apart:

| office flights | `m_baseRiserIndex` | `m_extendBelowBase` | Revit's underside |
|---:|---|---|---|
| 5 | 0 (start at the stair's base) | 0 | cut at the base |
| 8 | 0 | −0.98425 ft (300 mm) | runs on to the first riser line, 0.548 to 0.558 ft below the base, above the cut |
| 21 | 8, 10 or 19 (start on a landing) | 0 | runs on to the first riser line |

The 35th, the spiral run 3057703, starts at its base with no extension and is not drawn (§5).

So the floor a run starts on cuts its underside at `m_extendBelowBase` below its base, and a run that starts on a landing is not cut. `RunSketch::base_cut_feet` carries that cut. `native_stairs` reads it for a 2025 run from its record; for a 2024 run drawn from RE-52's byte anchors, `native_run_base_cuts` reads the same two members, and a run that does not give them is cut at its base, as before.

Measure run [40155621830](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40155621830), this change against `main` (25de971b), `stair_bodies_vs_ifc`:

| model | before | after |
|---|---|---|
| BIM4LCA office as built | 5 of 35 flights with Revit's volume | 34 of 35, every vertex of Revit's body on rvt-rs's surface; the spiral run 3057703 its box |
| BIM4LCA office at building permit | 5 of 35 | 34 of 35 |

Every other model's IFC is byte-identical: Core Interior, Einhoven, the four RE1 models and the 23 R2025 models (model 16's run starts at its base with no extension, so it is cut at its base as before).

**Not re-measured: Snowdon Towers** (local only, never measured on CI). RE-92's 4 monolithic Snowdon flights that equal Revit's were drawn with the underside cut at the base. By this rule a flight drawn exactly that way starts at its stair's base with no extension, so it is expected to stay the same, and a Snowdon flight that starts on a landing or extends below its base changes. That is an inference from the office, not a measurement of Snowdon.

## 9. Addendum (2026-10-24): runs with treads and no risers

Model 15's run type has treads and no risers (`m_hasRiser` false, `m_hasTread` true, tread thickness 0.16404 ft, no nosing). Revit's flight is 9 separate boxes, 72 vertices, 4.449648 ft³: exactly 9 times the tread depth (0.91864 ft), the run width (3.28084 ft) and the tread thickness. Each tread spans one riser line to the next, its top at its riser's height. The run's top riser line has no tread, the floor above taking it, as #357 found on Snowdon's riserless type 1557288.

`partition_stairs::riserless_tread_profiles` draws that: one side view per tread, for a type with treads and no risers, not monolithic, with no nosing, on a run ending with a riser. `run_side_pieces` returns it where `run_side_profile` draws nothing. The run's solids are written as one `IfcTriangulatedFaceSet` of their prisms (`StairRunBody::pieces`, field `m_stair_run_pieces`), each prism's faces turned outward.

Measure run [40158238799](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40158238799), this change against `main` (b7990d37): model 15's flight goes from its box, 355.97 ft³, to Revit's 4.449648 ft³, every vertex within 2.3e-6 ft of Revit's and every Revit vertex on rvt-rs's surface (`stair_bodies_vs_ifc`: match). The flight now also carries its type's name (`type_objects_vs_ifc` TypeName equal to Revit's 21 to 22 of 25) and Revit's material set (`element_materials_vs_ifc` 18 to 19 of 19). Every other model's IFC is byte-identical, the BIM4LCA office's included. Snowdon's riserless type has a 3 in nosing shaped by its nosing profile family, which is not decoded, so its runs keep their box; Snowdon is not re-measured (local only).

## 10. Addendum (2026-10-25): the flight's predefined type (#323)

Every `StairsTreadInfo` of a run carries `m_runType`: 0 on the straight runs of R2025 models 13 to 16 and on 34 of the BIM4LCA office's 35 runs, 2 on model 17's spiral run and the office's spiral run 3057703, the same value on every tread of a run. Revit's export writes each of those flights' `PredefinedType` as `.STRAIGHT.` where it is 0 and `.SPIRAL.` where it is 2, and the flight's `IfcStairFlightType` with the same value.

`native_stairs::native_run_shapes` reads it on Revit 2024 and 2025 (`NATIVE_RUN_SHAPE_REVIT_VERSIONS`), for every run whose treads agree, and `flight_predefined_type` names the two values measured; the IFC writer takes it for an `IfcStairFlight` after a predefined type the element's own export parameters set (RE-45). Any other value names nothing, and the flight keeps `.NOTDEFINED.`.

Measure run [40168694898](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40168694898), this change against `main` (eb369d9f), default models plus `-f nordic=true -f r2025=true`, `tools/re/predefined_types_vs_ifc.py`:

| model | flights with Revit's PredefinedType | `IfcStairFlightType` values |
|---|---|---|
| BIM4LCA office as built | 0 → 35 of 35 (34 `STRAIGHT`, 1 `SPIRAL`) | `NOTDEFINED` ×2 → `STRAIGHT`, `SPIRAL`, as Revit's |
| BIM4LCA office at building permit | 0 → 35 of 35 | the same |
| R2025 models 13 to 17 | 0 → 5 of 5 (4 `STRAIGHT`, 1 `SPIRAL`) | rvt-rs writes no flight type object on these, as before |

No other scorer's output changes, and only these seven models' IFC does. The stair's own `PredefinedType` (`STRAIGHT_RUN_STAIR`, `HALF_TURN_STAIR`, `DOUBLE_RETURN_STAIR`, `SPIRAL_STAIR` in Revit's export of the office) is not read: rvt-rs writes `.NOTDEFINED.` on all 16 office stairs, which is Revit's on 2. §12 reads it.

## 11. Addendum (2026-10-25): spiral runs with treads and no risers (#357)

Each `StairsTreadInfo` of a spiral run (`m_runType` 2) holds the spiral's centre in its `m_origin`, at its own top, and its plan extent in `m_bndBox`, as two `[radius, angle]` corners: from the inner radius to the outer one, which differ by the run's `m_actualRunWidth`, and between the angles of the two riser lines it lies between. On the BIM4LCA office's run 3057703 (Revit 2024) all 18 treads share the centre (305.572021, 59.661347) and the radii 0.259402 and 3.638349 ft, each spans 0.372510 rad, the next starting where the one before ends, and the angles wrap by a turn where the run passes −π (−3.44719, then 2.836). `examples/probe_357_spiral_runs.rs` prints those records, and `tools/re/spiral_runs_vs_ifc.py` Revit's flights beside them, their tread solids in STEP form (Measure runs [40168781836](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40168781836) and [40171074325](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40171074325)).

Revit's export writes each tread as an `IfcExtrudedAreaSolid` 30 mm deep, up from its bottom, of an `IfcArbitraryClosedProfileDef` whose outer curve is an `IfcIndexedPolyCurve` of six points: an arc on the outer circle, a line, an arc on the inner circle, a line (`IfcArcIndex((1,2,3))`, `IfcLineIndex((3,4))`, `IfcArcIndex((4,5,6))`, `IfcLineIndex((6,1))`). Both arcs are about the tread's `m_origin` (radii 1108.969 and 79.066 mm), each arc's middle point is its angular midpoint, one line is radial at the riser line the tread starts at, and the other is the line parallel to the next riser line at the run type's nosing length (`m_nosingLength` 0.032808 ft, 10 mm) beyond it: its two ends lie asin(10/1108.97) and asin(10/79.07) rad past the riser line on the two circles. The tread's top is its `m_origin` height and its thickness the type's `m_treadThickness`. The run is mirrored (`m_isMirrored`) and climbs clockwise, and the nosing runs each tread on under the one above it.

`native_stairs::native_spiral_runs` reads that, and `partition_schema_mvp::attach_spiral_run_bodies` draws each tread for a run on Revit 2024 (`NATIVE_SPIRAL_RUN_REVIT_VERSIONS`) whose type has treads and no risers and is not monolithic, as Revit writes it: an `IfcExtrudedAreaSolid` per tread over an `IfcIndexedPolyCurve` with its two arcs (`ProfileDef::IndexedPolyCurve`), the treads the items of one body (`SolidShape::Compound`), `BodySource` `native_spiral_run_treads`. A run with a nosing is drawn only mirrored and climbing clockwise, as measured; one the other way round keeps its box, since which edge the nosing extends is not measured there.

Measure run [40172394814](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40172394814), this change against `main`, `-f nordic=true -f r2025=true`, `stair_bodies_vs_ifc` on both office files: run 3057703's volume is 4.540283 ft³ against Revit's 4.540287, where its box was 1,307.12; its height 236.5503 to 248.3907 ft, Revit's; every vertex of Revit's body lies within 0.00075 ft of rvt-rs's surface. The scorer still reads the run as differing on its vertex test: Revit's mesh has 444 vertices to rvt-rs's 432, and its farthest, 0.0328 ft from rvt-rs's nearest vertex, lies on the outer circle at a tread's riser line, one nosing length from the arc's end, and so on rvt-rs's surface: Revit's mesh has 12 more points on the same arcs, not a different shape. Only the two office files' IFC changes, and no other scorer's output.

Model 17's spiral run is monolithic (type 2338) and Revit writes it as one `IfcPolygonalFaceSet` of 912 vertices: it keeps its box.

## 12. Addendum (2026-10-25): the stair's predefined type (#323)

Revit's export gives each `IfcStair` a `PredefinedType` from its runs and landings. revit-ifc's `StairsExporter.GetValidatedStairType` (CLEANROOM.md source 5) states the rule: a stair with a spiral run is `SPIRAL_STAIR`; one straight run is `STRAIGHT_RUN_STAIR`; two straight runs and one landing are `TWO_STRAIGHT_RUN_STAIR`, `QUARTER_TURN_STAIR` or `HALF_TURN_STAIR` as the second climbs the same way as the first, square to it or back; three straight runs each square to the one before, with two landings, are `DOUBLE_RETURN_STAIR` where two of their flight paths start at one height and `TWO_QUARTER_TURN_STAIR` where none do; four such runs with three landings are `THREE_QUARTER_TURN_STAIR`; anything else is `NOTDEFINED`.

Every three-run stair of the BIM4LCA office is a `DOUBLE_RETURN_STAIR` in Revit's export, all ten, although each one's runs start at three heights (`StairsRun.m_bottomElevation`): the paths revit-ifc compares do not start at the runs' own bottoms, and the test holds on all ten. A first rule that compared the runs' bottoms wrote all ten `TWO_QUARTER_TURN_STAIR`, so rvt-rs writes `DOUBLE_RETURN_STAIR` for three square runs and two landings and does not read the path test.

`native_stairs::native_run_shapes` reads each run's `m_runType` and its climb direction, its first tread's `m_runDirProj`, on Revit 2024 and 2025. `partition_schema_mvp::attach_stair_run_shapes` groups the runs and landings by the stair whose aggregate they are part of, the runs in ElementId order, and `stair_predefined_type` applies the rule; the IFC writer takes the value for the `IfcStair` after a predefined type its own export parameters set (RE-45). A stair with a run that is neither straight nor spiral (winders and sketched runs are not measured), or a layout the rule does not name, keeps `.NOTDEFINED.`. A value the stair's own export parameters hold is not taken before the rule: the office's ten double-return stairs hold `TWO_QUARTER_TURN_STAIR` there, and Revit's export writes them `DOUBLE_RETURN_STAIR` (taking it first turned those ten wrong, Measure run [40182122458](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40182122458)).

Measure run [40175841982](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40175841982), this change against `main` (51287f2f), default models plus `-f nordic=true -f r2025=true`, `tools/re/predefined_types_vs_ifc.py` and `type_objects_vs_ifc.py`:

| model | stairs with Revit's PredefinedType | Revit's values |
|---|---|---|
| BIM4LCA office as built | 2 → 16 of 16 | 10 `DOUBLE_RETURN_STAIR`, 2 `STRAIGHT_RUN_STAIR`, 1 `HALF_TURN_STAIR`, 1 `SPIRAL_STAIR`, 2 `NOTDEFINED` |
| BIM4LCA office at building permit | 2 → 16 of 16 | the same |
| R2025 models 13 to 16 | 0 → 4 of 4 | `STRAIGHT_RUN_STAIR` |
| R2025 model 17 | 0 → 1 of 1 | `SPIRAL_STAIR` |

The office's two `NOTDEFINED` stairs were already Revit's and stay so. Revit writes a type object per type, entity and predefined type and keys all but the first by the predefined type (B73), so with each stair's value the office's stair type objects split as Revit's do and ten more take Revit's GlobalId: 12,029 → 12,039 of 12,358 type objects on the as-built file. No other scorer's output changes, and only these seven models' IFC does.


## 13. Addendum (2026-11-19): a spiral run's treads lie about one centre (#2046)

§10 read `m_runType` 2 on every tread of a run as a spiral run, from the two measured: R2025 model 17's spiral run and the BIM4LCA office's run 3057703. A reporter's Revit 2027 model with no spiral run (#2046, CHL, confidential and not read here) has three runs that rvt-rs 0.25.0 wrote `SPIRAL` by that rule, one in each of its three three-flight stairs. Revit's export does not call them spiral: their flights' types are `USERDEFINED` with an `ElementType` of `NOTDEFINED`, and no flight carries a `PredefinedType` of its own. revit-ifc takes a flight's value from the run's `StairsRunStyle` (`StairsExporter.GetValidatedStairFlightType`, CLEANROOM.md source 5), unless an export parameter on the run sets it: Straight, Spiral and Winder give their names, and any other style, a sketched run among them, gives `NOTDEFINED`. So a tread's `m_runType` 2 does not tell a spiral run from such a run.

`native_run_shapes` now gives a run whose treads all give 2 only where §11's spiral test accepts its treads in riser order: one centre, one pair of radii spanning the run's width, each tread beside and above the one before, all climbing the same way round. Otherwise the run has no shape, and its flight and stair keep `.NOTDEFINED.` (#2100).

Measure run [44589336915](https://github.com/DrunkOnJava/rvt-rs/actions/runs/44589336915), `5e36af9f` against `main` (`69ac3a26`), nordic, r2025, samples, holdout, every scorer: all 120 exports and all 102 `diagnostics.json` are byte-identical, and the same-project gates pass. In `predefined_types_vs_ifc` the office as built and at permit keep 35 of 35 flights (34 `STRAIGHT`, 1 `SPIRAL`) and 16 of 16 stairs with Revit's value, and model 17 keeps `SPIRAL` and `SPIRAL_STAIR`: both measured spiral runs pass the test, model 17's saved by Revit 2025. No open model has a run the narrowing changes, so whether CHL's three now come out `NOTDEFINED` is the reporter's count, with a build of `5e36af9f` (Release binaries run [44589401715](https://github.com/DrunkOnJava/rvt-rs/actions/runs/44589401715)).

Not changed: on the types of six other flights of CHL, Revit writes `USERDEFINED` with an `ElementType` of `NOTDEFINED` where rvt-rs writes `NOTDEFINED`. That rests on one export and is not read on an open model.

## 14. Addendum (2026-12-06): a run's style is its run cell (#2110)

revit-ifc gives a flight type the name of its run's style (`StairsExporter.GetValidatedStairFlightType`, read at the tags `IFC_v19.2.0` and `IFC_v27.3.0.12`, CLEANROOM.md source 5): `STRAIGHT`, `WINDER` or `SPIRAL`, and `NOTDEFINED` for a style the IFC4 enumeration has no member for. The treads' `m_runType` (§10) does not give that style: the BIM4LCA timber office's two runs that Revit 24.0.5 writes `NOTDEFINED` give 0, 1 and 2 across their treads, and the three runs on a reporter's Revit 2027 model whose treads all give 2 are not spirals to Revit (#2046).

Every `StairsRun` record's graph holds exactly one run cell, and its class is the style. The schema's run cell classes are `StairsStraightRunCell`, `StairsSpiralRunCell`, `StairsSketchedRunCell` and `StairsWinderRunCell` (`docs/data/tag-drift-2016-2026.csv`; it also lists `StairsCommonRunCell` and `StairsRunCellBase`, which no run read here holds). The class was found by comparing the office's three groups of runs, and checked against Revit's flight type by Tag on every model with a Revit export that holds stairs ([run 47638192794](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47638192794), `probe_2110_run_types` with `tools/re/run_cells_vs_ifc.py`; every flight paired, none against the reading):

| run cell | Revit's flight type | flights | models |
|---|---|---:|---|
| `StairsStraightRunCell` | `STRAIGHT` | 174 | BIM4LCA housing (6 incl. terrain), office and timber office (as built and permit), R2025 models 13 to 16 |
| `StairsSpiralRunCell` | `SPIRAL` | 5 | BIM4LCA office and timber office (as built and permit), R2025 model 17 |
| `StairsSketchedRunCell` | `NOTDEFINED` | 4 | BIM4LCA timber office (2 runs, as built and permit) |

On Autodesk's 2024 to 2027 sample projects (20 saves, Snowdon left out; [run 47636845858](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47636845858), whose scorer step failed on an argument while the probe's output is complete) the same probe reads 52 straight cells, 4 sketched and no spiral or winder cell. Each straight run's treads give 0, as §10 reads them, and no sketched run carries a shape. The 4 sketched cells are `rac_basic`'s run 665560, on each save from 2024 to 2027, the only sketched run outside the office. So the sketched style rests on one building with a Revit export, and the 2027 model's runs' cells are not read.

#2110's Revit 2027 rule (`category_map::UNNAMED_FLIGHT_TYPE_USERDEFINED_FROM`) is taken only for a flight type all of whose flights hold a sketched cell; a winder run, which rvt-rs leaves `NOTDEFINED` on every release and Revit names `WINDER`, and a run whose record is not read are left out.

To reproduce the table at the change itself (both the probe and the scorer land with it):

```bash
gh workflow run measure.yml --ref main -f ref=9ce968404afc1a962b7e52b5bec95e88b5136470 -f base=none -f nordic=true -f r2025=true \
  -f models="core-interior einhoven re1-* nordic-* r2025-*" \
  -f probe=probe_2110_run_types -f probe_scorer=run_cells_vs_ifc -f scorers=none
```


## 15. Addendum (2026-12-06): the stair's type, by its runs and landings (#2110)

`tools/re/stair_shapes_vs_ifc.py` takes `probe_2110_run_types`'s output and Revit's export, and reads rvt-rs's export of the same model from beside the probe output (Measure's `keep_ifc`). For every `IfcStair` of Revit's export it counts Revit's stair type, rvt-rs's, the cells of the runs rvt-rs reads under it and the slabs Revit aggregates under it.

On the 15 models with a Revit export that hold stairs ([run 47662618181](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47662618181), the ten BIM4LCA files with stairs and R2025's models 13 to 17), rvt-rs's stair type equals Revit's on every one of the 91 stairs whose runs it reads:

| Revit's and rvt-rs's type | stairs | runs | slabs |
|---|---:|---|---:|
| `DOUBLE_RETURN_STAIR` | 36 | three straight | 2 |
| `STRAIGHT_RUN_STAIR` | 26 | one straight | 0 or 1 |
| `HALF_TURN_STAIR` | 14 | two straight | 1 |
| `SPIRAL_STAIR` | 5 | one spiral | 0 or 1 |
| `NOTDEFINED` | 6 | two straight (the BIM4LCA timber housing, as built and at permit) | 0 |
| `NOTDEFINED` | 4 | one sketched (the BIM4LCA timber office, as built and at permit) | 0 |

The `IfcStair`s under which rvt-rs reads no run are not stairs: on the concrete housing as built, 29 floors and 2 ladders (`Talotikkaat`), and on the office as built 2 ladders (`Seinätikas`), whose export path isn't read; the other three housing files with stairs have 31 such `IfcStair`s too, and the other three office files 2, not read further.

revit-ifc's `StairsExporter.GetValidatedStairType` (at `IFC_v27.3.0.12`, CLEANROOM.md source 5) counts a straight run as a straight flight unless its path holds more than one line, a sketched run as a straight flight where its path is one line and as a curved one where it is one curve, the stair's landings, and its winder runs, and names the stair from those counts and the flights' directions. Two straight runs with no landing and no winder are `NOTDEFINED` whatever their directions, as on the timber housing.

**Negative, for a Revit 2027 rule.** From 27.3 the exporter writes a stair type it leaves `NOTDEFINED` as `USERDEFINED` (#2110), as it does a flight type (§14). A rule that follows it cannot be keyed on rvt-rs writing `NOTDEFINED`:

- a stair with one sketched run is `STRAIGHT_RUN_STAIR` or `CURVED_RUN_STAIR` to the exporter when the run's path is one line or one curve; the run's record holds its path (below), but rvt-rs's reader doesn't use it to name a flight, so it leaves such a stair `NOTDEFINED` (§16 reads the path's segment count, for the narrower rule a stair with no flight takes);
- rvt-rs counts a stair's landings from the landing records it decodes, so a landing it does not decode reads as none.

On Autodesk's 2027 samples (Snowdon left out; [run 47664419924](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47664419924)), of the stairs whose runs rvt-rs reads, the only one it writes `NOTDEFINED` is `rac_basic`'s 665557, with one sketched run, whose path §16 reads; two other `rac_basic` stairs carry no type at all (#2309). The two held-out Revit 2027 exports, taken to be by 27.3 or later (#1692), hold one stair between them, `STRAIGHT_RUN_STAIR` on both sides, so no 27.3 export Measure reads holds a stair the exporter leaves unnamed. On CHL (#2110), by HWT-25's count, Revit's export types seven of the eight stairs `USERDEFINED` where rvt-rs writes `NOTDEFINED`; their runs' cells and landings are not measured.

**The sketched path is in the record** (`probe_2110_run_types`, which now prints a sketched run's graph and its cell's fields; [run 47668368297](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47668368297)). A `StairsSketchedRunCell` holds `m_oPathSegments`, pointers to the path's segments, and `m_sketchId`, its sketch. Each of the eight sketched runs §14 counts has three: the timber office's two (3558983 and 3561904) on both its files, and `rac_basic`'s 665560 on its four saves ([run 47671547346](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47671547346) for the timber office at permit and `rac_basic` 2024 to 2026). On the timber office (Revit 2024) the pointers' class tag, 1836, is `GLine` by `docs/data/tag-drift-2016-2026.csv`; the 2027 tag, 1973, has no column there, and `GLine` is the only curve class in any of these runs' graphs, so those are taken to be lines too. Three segments fit Revit leaving the timber office's two stairs `NOTDEFINED`, since a sketched run with more than one segment is neither a straight nor a curved flight to the exporter. No sketched run read has a path of one segment, so nothing yet shows that `m_oPathSegments` is the path the exporter tests.

To reproduce the sketched-path read (the probe as extended, at the commit named):

```bash
gh workflow run measure.yml --ref main -f ref=627f91d3df14fb029c8f32a520e5468b283205f4 -f base=none -f nordic=true -f samples=true -f sample_years="2027 2027" \
  -f models="nordic-office-timber-as-built sample-2027-racbasicsampleproject" \
  -f probe=probe_2110_run_types -f probe_scorer=- -f scorers=none
```

To reproduce the table (the scorer is at the commit named):

```bash
gh workflow run measure.yml --ref main -f ref=ec00b2d1276d129b3ab9bd7545c6db2e2c71b4d0 -f base=none -f nordic=true -f r2025=true \
  -f models="nordic-* r2025-* core-interior einhoven re1-*" \
  -f probe=probe_2110_run_types -f probe_scorer=stair_shapes_vs_ifc -f keep_ifc=true -f scorers=none
```

## 16. Addendum (2026-12-06): a stair with no flight, on Revit 2027 saves (#2110)

**Status: positive, narrow.** revit-ifc's `StairsExporter.GetValidatedStairType` (at `IFC_v27.3.0.12`, CLEANROOM.md source 5) names a stair from the flights it counts among the runs `Stairs.GetStairsRuns` lists. A sketched run counts only where its path is one line or one curve, and a straight run only where its path is not several lines. A stair none of whose runs counts, and none spiral, matches none of its cases and stays `NOTDEFINED`, whatever its landings and winders, and `StairsExporter` hands that to the same `IFCExportInfoPair` step that writes it `USERDEFINED` from 27.3 (§14). rvt-rs now writes a stair type `USERDEFINED`, with `NOTDEFINED` as its `ElementType`, on a Revit 2027 save where every stair it types has runs that are all sketched on paths of two or more segments, and no export parameter of the stair or its type sets its type.

Three reads stand behind it:

- **The stored path is the run's centre line.** Each of the eight sketched runs §14 counts holds three lines in `m_oPathSegments` that join end to end into an open chain ([run 47677788692](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47677788692)). Against Revit's own flight body for the BIM4LCA timber office's two runs (`tools/re/sketched_paths_vs_ifc.py`, [run 47679156011](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47679156011)), each line sits 0.670 m, half the run's 1.34 m, inside one of three sides of the body's box, both ends lie on the fourth side, and the inside of the turn is empty. Revit 24.0.5 writes those two stairs `NOTDEFINED`, as a three-segment path gives. On `rac_basic`'s run 665560 the same holds against the body rvt-rs writes (0.598 m from three sides, the turn empty); no Revit export of that file is held.
- **Every run of a stair is read.** The runs whose records name a stair (`m_stairsId`) are exactly the flights Revit's export aggregates under it on all 91 stairs with flights of the 15 models with a Revit export that hold stairs, with none differing (`tools/re/stair_runs_vs_ifc.py`, [run 47678154339](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47678154339)). A stair's own record does not list its runs (`m_runsAndLandings` is empty on all 103 read), so the rule requires those runs to be exactly the stair's run parts rvt-rs decodes.
- **Floors and ladders are never taken.** They are written as `IfcStair` but have no runs (§15).

What exercises it: on the models Measure reads, one stair, `rac_basic`'s 665557 on its 2027 save, which no Revit export checks. Its type, 141734, types it alone, and its one run is the sketched 665560. No Revit 2027 export of a stair with a sketched run is held. On #2046's reporter's Revit 2027 model (confidential and not read here), the export they reported on 2026-11-20 writes 7 of its 8 stairs `USERDEFINED` where rvt-rs writes `NOTDEFINED`; their runs' cells are not read, so whether this rule reaches them is not known. A run record whose graph is not decoded, or that names no stair, is counted for no stair, so a stair holding one would look complete to the rule; none of the 91 stairs measured above has one.

To reproduce the two reads (the probe and scorers at the commits named):

```bash
gh workflow run measure.yml --ref main -f ref=82a809598b2617e01ec3a6c66dbaafa2dbd341ea -f base=none -f nordic=true \
  -f models="nordic-office-timber-as-built" \
  -f probe=probe_2110_run_types -f probe_scorer=sketched_paths_vs_ifc -f scorers=none
gh workflow run measure.yml --ref main -f ref=480d75ce9ea0a0c724d2b26ddbbeb0fc3983e5bb -f base=none -f nordic=true -f r2025=true \
  -f models="nordic-* r2025-* core-interior einhoven re1-*" \
  -f probe=probe_2110_run_types -f probe_scorer=stair_runs_vs_ifc -f scorers=none
```

## 17. Addendum (2026-12-30): straight runs whose landings do not fit, on Revit 2027 saves (#2110)

**Status: positive on Revit 2024 for which stairs, unmeasured on Revit 2027.** For a stair of straight runs and no other, revit-ifc's `StairsExporter.GetValidatedStairType` (at `IFC_v27.3.0.12`, CLEANROOM.md source 5) names one run whatever its landings, and two, three or four runs only with one landing fewer than runs. Any other number of landings, and any stair of more than four runs, stays `NOTDEFINED` whichever way the runs climb. The exporter then writes it `USERDEFINED` from 27.3, as in §16. rvt-rs now does so on a Revit 2027 save, for a stair type all of whose stairs are left unnamed by this rule or §16's.

The rule counts landings, so §15's caution applies: a landing that is not decoded reads as none. It is taken only where

- the runs whose records name the stair (`m_stairsId`) are its run parts, each with one `StairsStraightRunCell` and treads that all give `m_runType` 0;
- the landings whose records name it are its landing parts;
- every run and landing record of the file is decoded and names a stair, and every partition is read.

Two to four runs with the fitting number of landings, which the exporter names or not by the runs' directions, are left as they were.

**Measured** with `probe_2110_run_types`, whose `stair-type` lines give each stair's runs, landings and whether the rule takes it, by Tag against Revit 24.0.5's own exports of five BIM4LCA files (the timber housing and the concrete office, as built and at permit, and the terrain housing in concrete at permit):

| Revit's type | runs | landings | stairs | rule takes |
|---|---|---:|---:|---:|
| `NOTDEFINED` | two straight | 0 | 6 | 6 |
| `HALF_TURN_STAIR` | two straight | 1 | 4 | 0 |
| `DOUBLE_RETURN_STAIR` | three straight | 2 | 20 | 0 |
| `STRAIGHT_RUN_STAIR` | one straight | 0 or 1 | 11 | 0 |
| `SPIRAL_STAIR` | one spiral | 1 | 2 | 0 |

The six are three stairs of the timber housing, on both its files. Every stair with a run is there. On Autodesk's `rac_basic` and `rac_advanced` 2027 saves the rule takes no stair.

**Not covered.** No Revit 2027 file read here holds such a stair, so no output changes on them, and the `USERDEFINED` rests on §14's exporter step. On #2046's reporter's 2027 model, the counts posted there leave four stairs of two straight runs that Revit writes `USERDEFINED`; their landings are not read, so whether this rule reaches them is not known.
