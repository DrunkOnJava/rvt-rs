# IFC Export Diagnostics

`rvt-ifc --diagnostics path.json` writes a JSON sidecar to the path it
names. The same payload is available to Python via
`RevitFile.export_diagnostics_json()` / `rvt_to_ifc_diagnostics(path)` and to
WASM via `openRvtBytesWithDiagnosticsMode(bytes, mode)`.

The sidecar is meant for non-technical support, bug reports, and automated
export-readiness checks. It does not contain raw model bytes.

Terminology used by this file, `rvt-inspect`, Python, and the browser viewer is
defined in [Diagnostic Semantics](diagnostic-semantics.md).

## CLI

```bash
rvt-ifc model.rvt -o model.ifc --diagnostics model.diagnostics.json
```

Use `--mode` when automation needs to reject incomplete output instead of
accepting a scaffold IFC:

```bash
rvt-ifc model.rvt -o model.ifc --mode strict --diagnostics model.diagnostics.json
```

Supported quality gates are `scaffold`, `typed-no-geometry`, `geometry`, and
`strict`. These modes also shape *content*:

| Mode | Emission |
|---|---|
| `scaffold` | Framework + production elements; geometry when recovered. No HostObjAttr proxies. |
| `typed-no-geometry` | Mapped/typed elements only; geometry fields stripped. |
| `geometry` / `strict` | Mapped/typed elements; curves, loops, hosts and elevations when present. |

`strict` fails before writing IFC when required model data is missing;
when `--diagnostics` is present, the sidecar is still written for triage.
`scaffold` is an inspection/export-envelope success, not proof that Revit model
elements were converted.

Diagnostic proxy mode can also write the sidecar:

```bash
rvt-ifc model.rvt -o diagnostic.ifc --diagnostic-proxies \
  --diagnostics diagnostic.json
```

Where each element was read from is a list of the file's keyed elements,
up to the 250,000 the table lists, so it is off unless asked for (#1325):

```bash
rvt-ifc model.rvt -o model.ifc --diagnostics model.diagnostics.json --element-provenance
```

adds `decoded.element_provenance` to the sidecar. It is large: how large is in
[Provenance table size](#provenance-table-size). Without the flag the sidecar has no such field and is the bytes it
was before the flag existed. `ExportOptions::with_element_provenance(true)`
and Python's `export_diagnostics(element_provenance=True)` (and
`rvt_to_ifc_diagnostics(..., element_provenance=True)`) do the same, and the MCP
server turns it on for the models it opens. The IFC is the same file either way.

What an element's `offset` is, and what has been measured:

- `offset` is the frame the exporter selected for the element's record. Among an
  element's frames, both take the newest, the highest-numbered partition; Revit
  2024 and later (`select_instance_records`, RE-444) then the one with the
  greatest vertical extent within that partition and, on a tie, the later
  offset; Revit 2008 to 2023 (`select_newest_instance_records`, RE-107) the
  latest offset, with no extent test. Before RE-444 Revit 2024 and later took the
  greatest vertical extent first, which kept the older frame of an element made
  shorter after an earlier save. A
  body reader may take another copy: the sketch-line readers take the current
  one (`current_partitions`, RE-216), which is also the copy `native.stream`
  names. So `offset` and `native.stream` can name different partitions, and the
  copy a reader took a value from is in `value_sources`, below.
- `tests/element_provenance_offsets.rs` reads the bytes at every reported
  offset on Core Interior, the RE1 models, Einhoven and the BIM4LCA as-built
  office. Einhoven (Revit 2023) confirmed 13 of 13 first-prologue frames and 71
  of 71 native records. Not measured: Revit 2008 to 2022, and the
  second-prologue path of 2023.
- The schema-walk carrier (`global_latest_schema_walk`) has no element on any of
  those seven models, so its offset check has not run on any. Its offsets index
  `Global/Latest` as the walk inflates it (`inflate_stream_auto`); `rvt-dump`
  inflates that stream with its own routine, and the two are not compared.
- `native` and `by_carrier` count every element with an ElementId, the
  omitted ones included.

#### Value sources

`value_sources` (#1360) says which copy a body was drawn from, where it is not
the frame `offset` names. Each entry is one reader's: `reader` (what was read),
`rule` (how the copy was chosen), `copies` (in how many partitions the
element's data named it; two headers in one partition count once), `stream` and
`offset` (where the copy starts), `partitions` (for `agreeing`, the partitions
that hold a copy) and `differs_from_frame` (the value is held in another
partition than the frame; for `agreeing`, in none of the partitions that hold a
copy, so the lowest-numbered partition's being named does not make it differ;
for a source made of `parts`, none of them in the frame's partition, and for a
profile's sketch lines also not the Sketch's curve list, which names them: the
lines are in the partitions of the lines, so the profile is held in the frame's
partition too when the list has a copy there). A value made of several records,
or of another element's, lists them in `parts` (`element_id`, `stream`,
`offset`), at most 64; `parts_left_out` counts the rest (#1368). A source with
`parts` has no `stream` or `offset` of its own. A profile's `copies` is the
number of sketch lines it is made of; a source of one record (a type symbol, a
run type) counts the partitions that held that record. Its `rule` is how that
record's copy was chosen: `agreeing` (every copy gives the same value),
`current` (the copies disagreed and the current partition's was taken) or
`frame` (one frame or partition of the record, without its other copies being
compared: the last frame of a type symbol whose frames differ, a room's solids
read in the room's own partition).
A reader notes its choice where it makes it, only while the export builds this
table, and the entry is listed only where the element's final `BodySource` is
drawn from that reader, or one of its other `*Source` property values
(`BodyHeightSource`, `BodyBaseSource`, `BodyEndSource`, `BodyEndsSource`, `BodyCutSource`,
`LayerJoinHeightSource`, `PlacementAxesSource`,
`ThicknessSource`, `SpaceOutlineSource`, `ProfileStubSource`, `ProfileTopSource`,
`ProfileCutSource`, `PlacementOriginSource`) is (#1498).

| `BodySource` | Reader | Rule | What `offset` is |
|---|---|---|---|
| `partition_element_record_bbox`, `partition_element_record_join_trimmed`, `partition_element_record_join_cut`, `partition_element_record_column_cut` | `selected_frame` | `selected` | The frame itself (a trim or cut also reads the joined elements' frames, which are not named). |
| The same bodies where the profile is read from a record that none of the profile readers below notes: a `profile_source` that is not the `body_source`, and no source from `sketch_lines`, `type_section`, `room_solid_faces`, `type_hollow_section`, `type_i_section`, `pipe_connectors`, `family_forms` or `saved_graphics` | `selected_frame_box` | `selected` | The frame, for the box and the placement only. It is what an element gets when its profile has no source, so that the frame is not claimed to be the profile's. A profile read from sketch lines, a type symbol or a room's solid has its readers in the rows below, and the value-source test fails one of those that has none. No element has `selected_frame_box` on any of 92 models: Measure run 42111951132 (main at d2439b09, `--element-provenance`) on Core Interior, Einhoven, the four RE1 models, the four BIM4LCA office files, the 24 Revit 2025 models of puzzbobb's three pinned archives (`research/r2025-models.tsv`) and Autodesk's 58 samples (the held-out models, BIMcollab's example and the `racadv` models were not fetched by this run). |
| The same bodies where the profile is solved from sketch lines (`profile_source` `partition_element_record_sketch_lines`: floors, slabs and ceilings, and roofs whose body is the record's box; a roof drawn from its slope or extrusion has the `roof_*` rows below) | `sketch_lines` | `agreeing` or `current` | `parts`: the frame of each sketch line the solve was given, the first of its frames by frame order (`agreeing`), or the current partition's where its frames disagree (`current`, RE-216). The element's `selected_frame` names the frame for the box. |
| The same | `sketch_list` | `agreeing` or `current` | The element-data header of the Sketch's curve list that names the lines (RE-97), the lowest-numbered partition's or the current one. Where the element has one. |
| The same, where the outline is read from the lines' own ends rather than their boxes | `sketch_line_data` | `agreeing` or `current` | `parts`: the element-data header of each line's copy (as `bounded_line`). |
| The same bodies where the profile is the outline of the shape Revit saved for the element (`profile_source` `saved_graphics_mesh`: floors and ceilings that aren't their sketch and are level slabs with upright sides, RE-609) | `saved_graphics` | `native` | The header of the element's current graphics record. |
| The same bodies where the section is the type symbol's box (`profile_source` `family_type_symbol_envelope`: columns) | `type_section` | `agreeing` or `frame` | `parts`: the type symbol's frame, the last of its frames the column scan kept; `agreeing` (with `partitions`) where every frame of the symbol gives the same box, `frame` where they do not. |
| The same bodies where the profile is a room's outline read from its stored solid (`profile_source` `partition_room_solid_faces`, `partition_room_solid_faces_resolved`, `partition_room_solid_faces_approximate` or `partition_room_solid_edges`, RE-101, RE-316, RE-374) | `room_solid_faces` | `frame` | `parts`: the header of each stored solid of the room that gave the outline (the ElementId, then the solid's tag), in the room's own partition; where more than one solid gave one, every one gave the same. Only that partition is read: the room's solids in other partitions are not compared, so the rule is not `agreeing`. One model of the CI gate has a `partition_room_solid_edges` room (RE-374: two rooms, the BIM4LCA office's room 3095831 at building permit and Snowdon Towers' room 830902, only the first in the gate), so the test reads it. |
| `family_type_hollow_section` | `type_hollow_section` | `agreeing` | `parts`: the entries of the column type's parameters `b`, `Ht`, `t` and `kr` (`f64`, `ff` x 8, `i64` parameter id), in the type's value block; the first copy of each, every copy holding the same value. A parameter whose value block holds two different values, or whose copies in two partitions differ, is skipped (the type then has no section): that is not counted as a disagreement among copies. The element's `selected_frame` names the frame whose box the section is held to. |
| `family_type_i_section` | `type_i_section` | `agreeing` | `parts`: the six entries of the type's I section (width, height, web and flange thickness, the centroid both ways) and, where the section has fillets, their radius (RE-519), as for the hollow section. `instance_transform` (as below) gives the plan angle of the column's X axis. On Core Interior, the BIM4LCA office and the RE1 models no element has this body (Measure run 41887789579), so no model of the CI gate reads it; Measure run 42118489328 read it on 557 elements of 5 Autodesk models. |
| Any body drawn as its type's I section: a beam along its line (`partition_beam_axis`) or a column (`SectionShape` `I` is written exactly then) | `type_i_section` | `agreeing` | As for the column above: `parts`: the entries of the type's I section. A beam of an I-section type whose body along its line does not hold the section has no `SectionShape` and no such source. No model of the CI gate has one (Measure run 42118489328 at ee449c3b: 557 elements on 5 models, Autodesk's `rstbasicsampleproject` of 2024 to 2027 with 35 each and the Snowdon Towers structural sample with 417), so the test reads none of them. |
| A beam drawn as its type's rectangular tube (`SectionShape` `RectangleHollow`, `partition_beam_axis`; #1698, RE-470) | `type_tube_section` | `agreeing` | `parts`: the six entries of the beam type's parameters `bf`, `d`, `tf`, `tw`, `ri` and `ra` (`f64`, `ff` x 8, `i64` parameter id), in the type's value block, as for the hollow section above; the wall is the same on both sides (`tf` = `tw`) and the outside radius is the inside radius plus the wall (`ri` = `ra` + `tf`), or the type has no section. Revit 2024 only (`TUBE_BEAM_REVIT_VERSIONS`). The BIM4LCA office's 8 beams of both files are the only elements that have it (Measure run 43667655898: no other export moves), so the test reads them on the office files. |
| `partition_pipe_axis` | `pipe_connectors` | `agreeing` | `parts`: the two connector entries (`u64` element, `u32` index, `u32` 1, the point) whose points are the pipe's ends, in the partition of its record. An entry is found by where its point falls, never by whose it is (RE-131): at a connected end it is keyed by the element connected there, so a part's `element_id` may be a neighbour of the pipe (a fitting), not the pipe. The radius is the record box's, held in the element's `selected_frame`. Where the pipe's body came from two partitions they agree. |
| `native_duct_line` | `native_duct` | `native` | The header of the duct's current native record, which gives its line, section and the direction its height lies along (RE-371). |
| `native_duct_line` | `native_duct_type` | `native` | `parts`: the header of the duct type's current native record, whose sweep profile gives the section's shape, read once for the type and noted for each duct of it. |
| `partition_roof_slope` | `roof_slope_edges` | `agreeing` | `parts`: the element-data header of the slope block of each sketch line the slope was made from: the defining edges of a roof with some (its flat edges are not listed), the slope arrow's line alone for a roof with one arrow, and for a roof with several arrows (RE-307) the arrows and the boundary lines they rise from. The first copy of each; every copy decodes to the same slope (the reader compares the decoded values, not the bytes) (RE-56, RE-199, RE-307). |
| `partition_roof_slope`, `partition_roof_extrusion` | `roof_line_data` | `agreeing` or `current` | `parts`: the element-data header of the copy of each of those sketch lines (a roof by extrusion: all of its lines) the line or spline was read from, as `sketch_line_data` (RE-211). |
| `partition_roof_slope` | `roof_fascia_depth` | `agreeing` | The element-data header of the roof's own data that gave its fascia depth, where it was read (RE-199). |
| `partition_roof_slope` | `roof_rafter_cut` | `native` | The header of the roof's current native record, which gives its rafter cut, where it was read (RE-199). |
| `partition_roof_slope`, `partition_roof_extrusion` | `roof_type_layers` | `agreeing` or `current` | `parts`: the element-data header of the roof type's layers, whose widths sum to the roof's thickness, read once for the type and noted for each roof of it: the first copy where every copy of the type gives the same layers (`agreeing`), the current partition's where the copies disagree (`current`, Revit 2024 and later and Revit 2020, RE-446, RE-466). |
| `partition_roof_slope`, `partition_roof_extrusion` | `sketch_lines`, `sketch_list` | as above | The roof's outline (a sloped roof) as for a floor; for a roof by extrusion `sketch_lines` lists the first frame of each of its sketch lines, rule `frame` (the other frames are not compared), and `sketch_list` is listed only when the roof's Sketch lists its curves (RE-97): `11_RoofByExtrusion` has none, its lines are found by their owner reference. The element's `selected_frame` names the frame whose box the section is held to. |
| `family_extrusions` | `family_forms` | `frame` | Only with `--element-provenance` and `--family-extrusions` both on. `parts`: the records of the family's own embedded document that the instance's extrusions were rebuilt from: each visible extrusion (`ExtrusionElem`), its sketch plane (`SketchPlane`) and the curves of its sketch (`CurveElem`), at the place the document's group puts the record in its partition (the record's id, then its length and body). The ids are the family document's, not the model's, so a part's `element_id` can equal another element's. The document is read once, as it is embedded. A record the file holds in several partitions is named at its copy in the highest partition (partitions taken in number order), the copy the rebuild reads; the other copies are not compared. An instance one of whose records has no place (its group's bytes are not the partition's own consecutive members) gets no `family_forms` source, because a part list that left a record out would not be the records the body was rebuilt from; it keeps its other sources. The instance's own `selected_frame` and `instance_transform` are listed beside it: the transform places the extrusions, and the frame is the location and rotation they are drawn at. The saved mesh the extrusions are checked against is not a source of the body. |
| `partition_wall_centreline`, `partition_wall_centreline_layer_joins`, `partition_wall_tapered_section`, `partition_beam_axis`, `partition_beam_box_along_axis` | `bounded_line` | `agreeing` | The element-data header of the lowest-numbered partition's copy of its location line. Every copy holds the same line; a beam whose copies differ is drawn as its box instead, and a wall takes its line from the row below. |
| `partition_wall_centreline`, `partition_wall_centreline_layer_joins`, `partition_wall_tapered_section` | `native_wall_line` | `native` | The header of the wall's current native record, as for `native_wall`, where the wall's line was taken from it because the copies in the partition data differ or none gives one (RE-556). Such a wall has no `bounded_line`. |
| `partition_wall_arc` | `bounded_arc` | `agreeing` | As `bounded_line`, for a curved wall's arc. |
| `partition_wall_centreline`, `partition_wall_centreline_layer_joins`, `partition_wall_tapered_section`, `partition_wall_arc` | `wall_type_layers` | `agreeing` or `current` | `parts`: the element-data header of the wall type's layers, which give the thickness the body is drawn at and the layers a layer-joined wall's staircase is drawn in; read once for the type and noted for each wall of it (as `roof_type_layers`, `current` included: a type edited since an earlier save takes its current partition's copy, RE-446). A wall's other inputs have the rows below (#1498). |
| `partition_wall_centreline`, `partition_wall_centreline_layer_joins`, `partition_wall_tapered_section`, `partition_wall_arc` | `wall_orientation` | `agreeing` | The element-data header of the lowest-numbered partition's copy of the wall's data that gave its location-line setting, its cross-section word and its flip (RE-54, RE-86); `partitions` lists the copies that did. A wall whose copies differ has none, and neither has one whose native record says something else (RE-566). Those take the word and the flip from that record, which is `native_wall`. |
| The same four bodies | `native_wall` | `native` | The header of the wall's current native record (`SWall` or `ArcWall`), read in the pass that gives the walls' joins, cut pairs, top joins, curve and flip: the joins and cut pairs that decide whether the wall is cut at its top, base or ends, `m_realJoined` (the walls Revit joins at each end), the straight level curve a door's placement is taken along, and the flip and cross-section word. Listed for every wall whose body is one of these four and for every wall with a `BodyHeightSource`, `BodyBaseSource` or `BodyEndSource` below. The record is read for all of those values together; the row says which record, not which of its fields a given wall used. |
| `partition_wall_tapered_section` | `wall_type_face_angle` | `agreeing` | The element-data header of the wall type's data that holds the face-angle frame (RE-86), the lowest-numbered partition's copy; every copy gives the same three angles or the type is left out. Revit 2024 and 2025 only. |
| `BodyHeightSource` `wall_top_cut_at_covering_floor`, `wall_top_stepped_at_covering_floor` or `wall_top_cut_along_sloped_roof` | `native_wall`, `wall_top_covers` | `native`, `frame` | `native_wall` as above: its top join and cut pairs name the covers (RE-267, RE-320). `wall_top_covers`: `parts`, the frame of each element the wall's `TopCoverElementId`(s) name, the frame the export selected for it (`frame`: its other frames are not compared, and the cover's outline and shape are its own rows, not repeated). Listed where every cover has a frame in the table. A wall cut whole by a floor that leaves a stub of its plan inside another wall also carries `TopCoverStub` (`inside_another_wall`, RE-375), counted in `exported.wall_top_stubs_cut`. |
| `BodyHeightSource` `saved_graphics_mesh` | `saved_graphics` | `native` | A wall of several layers whose top is cut along the one plane its saved mesh ends on (RE-585): the mesh itself, as for a body drawn from it. |
| `BodyCutSource` `saved_graphics_mesh` | `saved_graphics` | `native` | A wall of several layers that is what its layers and its saved mesh have in common (RE-588): the mesh itself, as for a body drawn from it. |
| `BodyBaseSource` `wall_base_cut_at_covering_floor`, `wall_base_sloped_at_covering_floor` and the two `..._in_part` values | `native_wall`, `wall_base_cover` | `native`, `frame` | As the top: the base join names the cover (`BaseCoverElementId`, RE-336, RE-349); `parts` is that element's frame. |
| `BodyEndSource` `wall_end_stepped_to_joined_walls` | `native_wall`, `native_wall_joined` | `native` | `native_wall` holds the `m_realJoined` lists (RE-337, RE-348). `native_wall_joined`: `parts`, the current native record of each wall the lists name, listed only where every one of them was read in the same pass. The layers and the frames of the joined walls are those walls' own `wall_type_layers` and `selected_frame` rows. |
| `LayerJoinHeightSource` `wall_corner_shared_height`, `wall_layer_extensions`, `wall_end_at_opening`, `wall_end_at_floor` | `native_wall` | `native` | The wall's current native record, whose join lists name the walls at each end in the order that decides which runs through (RE-521). With `wall_layer_extensions` it also says how far the layers its type unlocks go below or above it, or stop short (RE-564). `wall_end_at_opening` and `wall_end_at_floor`: an opening, or a floor the wall's top is stepped under, takes its whole end, and the layers with it (RE-521, RE-565). |
| `PlacementAxesSource` `stored_axes_reversed_by_flips` (a door or window set in a plain wall on any release, or a curtain-wall door on Revit 2015 to 2022 where the stored X axis is written unreversed, RE-347, RE-616) | `instance_transform` (2024+), `native_opening`, `opening_host_wall` | `agreeing` or `current`, `native` | `instance_transform`: on Revit 2024 and later, the stored X axis, as for an oriented box (the door's `BodySource` is its saved mesh or its record box, so the transform is listed from this property). `native_opening`: the header of the door's or window's current native record (`FamilyInstance`), which gives the hand flip and the facing flip, and on Revit 2015 to 2023 the stored transform (`InstanceInfo.m_Trf`) too. `opening_host_wall`: `parts`, the host wall's current native record, whose curve the axis runs along (the record is the host's, so it is its `native_wall` copied to the door). |
| `PlacementAxesSource` `stored_axes_reversed_by_flips_and_host_wall_flip` (a door or window rvt-rs binds to no plain wall on Revit 2023 and later, placed by the curtain wall its own native record's `m_hostId` names, in which Revit's export cuts no opening: the stored X axis reversed when exactly one of the two flips differing and that curtain wall's `m_isFlipped` is set, RE-474, RE-616) | `instance_transform` (2024+), `native_opening`, `opening_host_wall` | `agreeing` or `current`, `native` | As `stored_axes_reversed_by_flips`, with `opening_host_wall` the native record of the curtain wall `m_hostId` names, whose curve the axis runs along and whose flip the rule reads. |
| `partition_family_instance_turned_box`, `partition_family_instance_oriented_box` | `instance_transform` | `agreeing` or `current` | The element-data header of the copy: the lowest-numbered partition's where the copies agree, the current partition's where they differ (RE-216). |
| `saved_graphics_mesh` | `saved_graphics` | `native` | The header of the element's current graphics record. |
| `native_spiral_run_treads` | `native_run` | `native` | The header of the run's current native record. |
| `native_spiral_run_treads` | `native_run_type` | `native` | `parts`: the header of the run type's current native record, which gives the tread thickness, the nosing and the type's name. |
| `native_landing_tread` | `native_landing` | `native` | The header of the landing's current native record, which gives its outline and top. |
| `native_landing_tread` | `native_landing_type` | `native` | `parts`: the header of the landing type's current native record, whose flags (not monolithic, a tread, the run's own tread) say the landing is drawn as its runs' tread. |
| `native_landing_tread` | `native_run_type` | `native` | `parts`: the header of the current native record of each distinct run type of the runs of the landing's stair, which give the tread thickness; every run gives the same thickness within a tolerance, or the landing is left out. |
| `partition_stair_run_sketch` | `stair_run_lines`, `stair_run_ends` | `agreeing` | The element-data header of the first copy of the run's data that gave the sketch lines, or the ends; `partitions` lists the copies that did. |
| `partition_stair_run_sketch` | `stair_run_type` | `agreeing` | `parts`: the run type's id object (where its id is stored), read once for the type and noted for each run of it; `copies` is the partitions that held the id object, `partitions` those that gave a run type. |
| `partition_stair_run_sketch` | `native_run` | `native` | A Revit 2025, 2026 or 2027 run: the header of the run's current native record, which gives its sketch, riser height and ends (RE-217, RE-341). |
| `partition_stair_run_sketch` | `native_run_type` | `native` | A Revit 2025, 2026 or 2027 run: `parts`: the header of the run type's current native record, which gives the type's construction and name. |
| `partition_stair_run_sketch` | `stair_run_base_cuts` | `native` | The header of the run's current native record, which gives where its underside is cut; listed only for a run whose record gave a cut. |
| `partition_landing_slab`, `native_landing_soffit_join` | `landing_lines` | `agreeing` | The element-data header of the first copy of the landing's data that gave its outline lines. |
| `partition_landing_slab`, `native_landing_soffit_join` | `native_landing` | `native` | The header of the landing's current native record, which gives its top. |
| `partition_landing_slab`, `native_landing_soffit_join` | `native_landing_type` | `native` | `parts`: the header of the landing type's current native record, which gives the thickness (monolithic types only). The soffit planes of a `native_landing_soffit_join` are the two flights' own, whose sources are on their entries. |
| `partition_area_boundary_lines` | `area_boundary_lines` | `agreeing` | `parts`: the frame of each area boundary line that bounds the Area's region, its holes' too (RE-317, RE-330), the first placed copy by frame order; every copy of a line that is placed gives the same line, its references included, or its group of lines is not read and no Area of it is drawn from the lines (where the copies differ only in box or in the lines they name, each naming the group's Level and scheme at its height, the Area may still be drawn from the plan topology, #1434, and then has `area_plan_topology` instead). The other lines of the scheme on the Level, which bound other regions, are not listed. Listed only for an Area drawn from the arrangement of its lines (`SpaceOutlineSource` `area_boundary` or `area_boundary_joined`): an Area drawn from Revit's plan topology was not drawn from these frames and has `area_plan_topology` instead. |
| `partition_area_boundary_lines` | `area_point` | `frame` | The element data that gave the Area's point, which picks its region among the lines: on Revit 2024 the header of its data object, on 2015 to 2023 its `01 00 00 00 · ElementId` element-data header (RE-324). Every copy in the Area record's partition gives the same point; copies in other partitions are not compared. The base and height come from the Levels' blocks (RE-317), listed as `area_levels`. Listed only for an Area drawn from the arrangement of its lines, as `area_boundary_lines`: the point of an Area drawn from the plan topology is the one its own native record saves (`area_plan_topology`). |
| `partition_area_boundary_lines`, `native_area_plan_topology` | `area_levels` | `frame` | `parts`: the block of every Level the Area's base and height compare (RE-317): its own Level's elevation and Building Story setting, and each other Level's, since its height is the distance to the next building story and is drawn only where no other Level lies at either elevation or between them. A block is the name and elevation of the Level in its newest partition, at the Level's id (`level_block`, which `copies` counts the partitions of). The Level's blocks in older partitions are not compared with it, so the rule is `frame`, not `agreeing`: RE-107 documents a real file whose Level's elevation differs between partitions, and on the BIM4LCA office at building permit Level 1338637 is named `02a_P-talo 2` in Partitions/340 and `Level_02a_Parking` in Partitions/405. |
| `native_area_plan_topology` | `area_plan_topology` | `native` | An Area drawn from the loop of Revit's own plan topology (`SpaceOutlineSource` `area_plan_topology`, or `area_plan_topology_unchecked` on Revit 2025 to 2027 and on an Area drawn from lines whose partition copies disagree, RE-333, #1434; the reader and its parts are the same). `parts`: the current native record of the Area itself (its `RoomElem`: the circuit it names and its point), of the `LevelRoomPlan` that holds the circuit (the circuit's sides, its holes and its saved area) and of each area boundary line that bounds the region, its holes' too (its `CurveElem`: the curve and the area rule's offsets), each at the place its group puts it in its partition (the record's ElementId, then its length and body). The region is rebuilt from these records alone, so the partition frames of the lines are not listed. An Area one of whose records has no place (its group's bytes are not the partition's own consecutive bytes) has no `area_plan_topology` source. The reader's name is the `SpaceOutlineSource` value `area_plan_topology` on purpose; the Area's `BodySource` and `ProfileSource` are `native_area_plan_topology`, so that one value says which readers sourced it. |
| `native_slab_shape_edit` | `native_slab_shape` | `native` | The header of the floor's current native record, whose `SlabShapeEditGStep` gives the plane of its top (#1384, RE-336). The element's `selected_frame` names the frame whose box gives its base and placement, and `sketch_lines` and `sketch_list` its outline, as for a floor (`selected_frame_box` where no reader noted the outline's lines). |

Every `BodySource` above has a reader that notes its copy; `none_railing_record_box_withheld` (#1635) and `none_toposolid_record_box_withheld` (RE-524) draw no body and have none. One value a body's
box quantities read has none: the two sides of a rectangular column's section,
the type's `b` and `h` entries. They are compared with the body's box and decide
only whether the column's box quantities are written (`CrossSectionArea`,
`OuterSurfaceArea`, `GrossVolume`, `NetVolume`, and `Length` where a clean pair
joins it, RE-291); no number of the type's reaches the export, and the quantities
are of the box. The written entities carry no mark of which columns passed the
check, so a source for the sides would be listed for columns that did not use
them; marking them is a property the export does not write.
#### Written `*Source` values

Every `*Source` text property the export writes on an element's own property
set has a row in `SOURCE_VALUES` of `tests/value_sources_offsets.rs`, and the
test fails on a written value that has none (#1498): a reader cannot land a
value with neither a source nor a stated gap. A row is one of

- `Sourced`: every element that carries the value has a value source from each
  reader of the row (and from one of its alternatives): `BodyHeightSource`,
  `BodyBaseSource`, `BodyEndSource`, `PlacementAxesSource`, `ThicknessSource`,
  `SpaceOutlineSource`, `ProfileStubSource`, `ProfileTopSource`,
  `ProfileCutSource` and `PlacementOriginSource`, whose readers the table above
  names and which the export lists from the property's value (`property_readers`),
  not only from the body's;
- `Checked`: another check covers it, `BodySource` by `COVERAGE` and
  `ProfileSource` by the profile check;
- `Unread`: the value says nothing was read (`SpaceOutlineSource` `none`);
- `Gap`: the bytes the value was drawn from are not noted by any reader. The
  reason is in the row.

The declared gaps are 23 values in four kinds, the `Gap` rows of `SOURCE_VALUES` in `tests/value_sources_offsets.rs`. Only one is a value of a body: a
column's height. The elements are those of the 92 models of Measure run
42136996423 (the probe at 92a7e926: Core Interior, Einhoven, the four RE1
models, the four BIM4LCA office files, the 24 Revit 2025 models of puzzbobb's
archives and Autodesk's 58 samples):

| Kind | Values | Elements | Why there is no source |
|---|---|---|---|
| A binding to a Level or a storey | `LevelBindSource`: `partition_element_record_reference_list`, `..._base_constraint`, `..._reference_level`, `..._host`, `..._level_object`, `..._plumbing_level_object`, `..._base_at_level`, `..._same_class_host`, `..._base_elevation`, `..._column_base_level`, `partition_room_parameter_block`, `structural_framing_top_level`, `native_beam_system_base_level`, `native_truss_reference_level`, `native_associated_level`, `native_work_plane_level`, `native_owner_level` and, on Revit 2015 to 2023, `native_record_level`, `native_sketch_plane_level` and `native_own_plane_first_level` (20); `StoreyBindSource`: `record_base_elevation`, `record_top_elevation`, `record_level_reference`, `aggregate_whole` (4) | 211,687 and 207,049 | The Level is read from the reference list of the element's own record and the elevations it is compared with from the Levels' blocks, and no reader notes either for the element. A binding is not a value of the body or the placement, which `value_sources` is about. |
| A name chosen by a table | `FamilyNameSource`: `system_family_by_category`, `system_family_by_type_kind` (2) | 19,449 | The family name is chosen from the element's category or the kind of its type record; no bytes of the file hold it. |
| A column's height after its joins | `BodyHeightSource` `partition_geometry_node_after_joins` (1) | 85 | The height is the box at id-48 of the column's geometry node (RE-178), a record beside its frame that `element_record_column_cuts` reads and does not note. |
| Schema-walker values | `LocationCurveSource` `ArcWallPartition` and `SchemaEndpoints`, `BoundarySource` `SchemaSketch` and `PartitionPlanLoop` (4) | 0 | The schema-driven wall and floor paths, which no element of those 92 models takes: the walker notes no value source. |

The test reads the models of the CI gate (Core Interior, the RE1 models,
Einhoven, the BIM4LCA office as built and at building permit, and puzzbobb's
Revit 2025 models); a value that only another model writes is not caught until
a model that writes it is in the gate. Every value the 92 models write has a
row: three of them (`StoreyBindSource` `record_level_reference`,
`LevelBindSource` `structural_framing_top_level` and `ProfileSource`
`partition_element_record_join_cut`) had none until the probe found them.

Three inputs the issue listed reach the export with no `*Source` property to
key a row on, and a property is what the export would have to write to give
them one, so each has a stated reason and no source:

- A door's or window's cut-loop size sizes the opening its host is cut to, and,
  where its symbol's size equals its type's, its `Qto_DoorBaseQuantities` or
  `Qto_WindowBaseQuantities` Width and Height. Which of the readers (the
  symbol's cut loop, its cut solid, the type's size, the instance's box) gave a
  given door's size is not recorded on the element, so a source for the loop
  would be listed for doors that did not use it, as for a rectangular column's
  sides above.
- A beam's rotation, as its body is drawn, is the direction of its location
  line, the `bounded_line` row (`partition_beam_axis`,
  `partition_beam_box_along_axis`). Its Cross-Section Rotation (`m_rotation` of
  the beam's `FamilyInstance` record, W7) is a property no `*Source` marks.
- The numbers of a section's dimensions (an Autodesk I section's among them, and
  the hollow sections' `b`, `Ht`, `t` and `kr` and the tube beams' `bf`, `d`, `tf`, `tw`, `ri` and `ra`, whose captions the test checks)
  are not compared with the export, as below.

An element whose box is the body but whose profile has no source has
`selected_frame_box` and nothing for the profile. That is not a claim that it
read the frame.
`value_source_counts` counts, by reader, the elements with a source, those whose
value is held in another partition than their frame, and those whose copy was
chosen as the current partition's (`current`), so a run on any model shows
whether it exercises that rule. Measure run 42111951132 (main at d2439b09,
`--element-provenance`, 92 models: Core Interior, Einhoven, the four RE1 models,
the four BIM4LCA office files, the 24 Revit 2025 models of puzzbobb's archives and Autodesk's 58
samples) has the rule `current` on one model: the BIM4LCA office at building
permit, in the sketch lines of 3 of its floors (`sketch_lines`) and the Sketch
curve list of one (`sketch_list`). No source of `instance_transform`,
`sketch_line_data` or `roof_line_data`, the other readers that can take it, has
it on any of the 92, and the office as built has none (Measure run
41890994176). The same 92 models on the head of #1481 after #1450 (Measure run
42118489328, ee449c3b) give the same counts: the 2021 save of `rac_advanced`,
whose conflicted Area lines #1450 reads, has no `current` source, since its
Areas are drawn from the plan topology and read their records as `native`. The
value-source test reads the permit office, so a reader that stops taking the
rule there fails it. That does not say every copy set agreed:
a set that disagreed and could not be resolved is dropped by its reader and
leaves no source and no count.

`tests/value_sources_offsets.rs` reads the bytes at each recorded offset on Core
Interior, the RE1 models, Einhoven and the BIM4LCA office as built and at building
permit, and, where
`RVT_R2025_DIR` names puzzbobb's Revit 2025 models (CI's Corpus health fetches
them), on those: the only models of the gate whose roofs are drawn from their
slopes or from an extrusion. For the element-data readers it finds the element-data header, then the element's own
id, then a record that decodes to the value the reader returns when asked again;
for a native record it finds the ElementId at the offset; for each record in
`parts` it reads what that record is: a sketch line's or a type symbol's frame
has the element's id at its first bytes, or, on a second-prologue frame, the id
of the record that encloses it (found from the bytes); a sketch line's data is
an element-data header and then the line's own id; a room's solid is the room's
id and the solid's tag, and read again (`room_outline_at`, or
`resolved_outline_of_solids` for a resolved outline) it gives an outline with
the vertex count the room holds; a type's parameter entry is `f64`, `ff` x 8 and
an `i64`, in the value block whose owner (declared, as the reader's blocks
are) is the type, and a section's parts are distinct entries of the expected
parameters (an I section's six; a hollow section's four, whose captions the
`ParamElemFamily` elements name `b`, `Ht`, `t` and `kr`; a tube beam's six, `bf`, `d`, `tf`, `tw`, `ri` and `ra`); a roof's slope block
decodes to a slope or a slope arrow, and its sketch line to a line, an arc or a
spline; a pipe's connector
entry is the keyed element's `u64`, an index of at most 255, the `u32` 1 and a
point, and the two parts' points make a cylinder (`pipe_body`) with the pipe's
record box; a form record of a family's document is the record's id, a length, a
body of that length that opens with the tag of an extrusion, a curve or a sketch
plane, and the length again; a run type or a native type record starts with its
id; and a
Sketch's curve list is a header followed by the sketched element's id. A frame of a 32-bit release with no id at its first
bytes is counted as not read. Two parts are compared with a number the export
writes, not only found: a Level's block (`area_levels`), decoded again at its
offset, gives the elevation of a storey the export writes where it is a building
story, and a wall type's layers (`wall_type_layers`), read again, add up to the
thickness of a layer set the export writes. The numbers of the other parts (a
section's dimensions, an Autodesk I section's among them, which no gate model
has) are not compared. It does not say the
copy taken is the right one: `agreeing` copies are equal, `frame` is one
partition's copy with the others not compared, and `current` is
`current_partitions`, which it does not measure.

#### Provenance table size

The only place the table's measured size is stated. Every other document, doc
comment and schema description gives no measurement of its own, only the cap of
250,000 listed entries, so a change to the table (a new reader, say) updates
this table and its run, and nothing else (a changelog fragment of unreleased
work may state its own figure). Measured by
Measure runs 41890994176 (the head of #1373; the first four rows) and
41902619175 (the head of #1379; the Revit 2025 rows), with
`-f ifc_flags=--element-provenance` against the same models without it.
"Compact" is the JSON the library and Python write; "pretty" is the CLI's
sidecar.

| Model | Diagnostics without the table (compact) | Table (compact) | Table over diagnostics | Sidecar without the flag (pretty) | Sidecar with the flag (pretty) | Sidecar over sidecar |
|---|---|---|---|---|---|---|
| BIM4LCA office as built | 38,640 | 6,202,130 | 160.5 | 52,677 | 11,098,081 | 210.7 |
| Core Interior | 20,563 | 733,326 | 35.7 | 27,588 | 1,549,080 | 56.2 |
| RE1 Mechanical | 11,809 | 43,745 | 3.7 | 13,935 | 91,938 | 6.6 |
| RE1 Plumbing | 11,568 | 71,361 | 6.2 | 13,583 | 147,585 | 10.9 |
| R2025 02_1Slope (a shed roof) | 7,899 | 11,131 | 1.4 | 9,549 | 30,336 | 3.2 |
| R2025 11_RoofByExtrusion | 7,983 | 11,214 | 1.4 | 9,663 | 30,149 | 3.1 |
| R2025 20_T_U_Roof (T and U hip roofs) | 7,835 | 18,855 | 2.4 | 9,445 | 45,915 | 4.9 |

The table has an entry for every element, so it grows with the model, and it is
off unless asked for. The Area and shape-edited floor sources of #1368 add 0.9%
to the office's compact diagnostics with the table (6,236,391 to 6,291,246
bytes; CI's Corpus health on `main` at 77d71cbb, run 41944703690, against the
change at 779ee16c). The value sources of #1368 added 3.6% to the office's
compact table (5,987,841 bytes after #1360) and 66% to Core Interior's
(440,909 bytes), where the sketch-line profiles are listed line by line.
The roof sources of #1368 (run 41902619175) added 16% to the shed roof's
compact table (9,614 bytes), 6% to the roof by extrusion's (10,541) and 21% to
the T and U roofs' (15,602), and nothing to the office's or Core Interior's,
which have no roof drawn from its slopes or an extrusion.
With `--family-extrusions` as well, the sources of the family instances drawn
from their families' extrusions (run 41907345226, against main with the same
flags) added 1.1% to the office's compact table (6,187,946 to 6,255,099 bytes),
10% to Core Interior's (729,071 to 802,767), 17% to RE1 Architecture's (56,627
to 66,305), 15% to RE1 Electrical's (31,875 to 36,614) and 13% to each terrain
file's (41,891 to 47,354 for the concrete one).
RE1 Architecture's sidecar grew from 13,956 to 85,470 bytes before the value
sources and has not been measured since.

### Export decisions

The `skipped` section counts what the exporter left out by reason and class,
with sample names. It cannot say why one door has no opening or one room is a
box. `--export-decisions` (#1326) adds `export_decisions`, one entry per element
for each fail-closed decision:

```bash
rvt-ifc model.rvt -o model.ifc --diagnostics model.diagnostics.json --export-decisions
```

An entry has the ElementId (`element_id`, absent for a frame that carries none),
a `stage`, a `reason` code, the `class` the aggregate counts it under, the
`stream` and byte `offset` its record was read from where known (the bytes
`rvt-dump` writes as `Partitions_NN.decomp`), and a `detail`. The `reasons`
object gives each reason's `stage`, its `total` and how many were `recorded` and
`dropped`; the log keeps at most 5,000 entries a reason, in ElementId order
(then partition number, so `Partitions/99` comes before `Partitions/100`), and
counts the rest. `ExportOptions::with_export_decisions(true)` and Python's
`export_diagnostics(export_decisions=True)` do the same, and the MCP server turns
it on for the models it opens and returns an element's entries from
`explain_element`. Without the flag the field is absent and the sidecar is the
bytes it was. The IFC is the same file either way. `--anonymize` scrubs the log
as it scrubs `skipped`: the phase named in a left-out room's `detail` becomes
`<redacted>`, as `skipped[].phase` does, and any `detail` that is not a code
rvt-rs writes is replaced; reason codes, classes, streams, offsets and
ElementIds, which are the file's structure, stay.

The `skipped` items are counted from the same decisions, so the two agree: for
every reason of `skipped` the log's `total` is the sum of the items' counts and,
for a reason that dropped none, the entries by class are the item's `classes`.
`tests/export_decisions_counts.rs` checks this on Core Interior, the RE1 models
(the default export, and the first phase, which leaves the 11 rooms out),
Einhoven and the BIM4LCA as-built office. The items it leaves out are
`stream_not_read_resource_limit`, which counts streams, and
`work_budget_reached`, which counts readers' stops, not elements. Core
Interior has nothing left out (its `skipped` section is empty and the three
`exported` counts are 0), so its log is empty and the test checks that; for the
other models it names the reasons their diagnostics count and requires entries
for each, so an empty log cannot pass.

| Stage | Reason | What was decided | Counted in |
|---|---|---|---|
| `element_skipped` | `below_min_element_confidence`, `low_confidence_schema_scan_candidate`, `element_record_without_element_id`, `element_record_frame_stopped` (`class`: the stage), `element_record_without_volume`, `element_draws_nothing`, `element_nested_graphics_not_read`, `element_record_in_non_primary_design_option`, `element_record_not_in_export_phase`, `room_not_in_export_phase`, `element_record_empty_curtain_panel`, `element_record_curtain_host_panel`, `element_record_family_space_without_body`, `element_record_family_type_draws_nothing`, `element_record_insulation_without_host`, `element_record_family_instance_in_terrain`, `element_record_space_bounded_by_link`, `element_record_rebar_without_centre_line`, `element_record_reinforcement_off`, `element_record_steel_connection`, `element_record_category_not_read`, `ground_surface_not_read`, `grid_line_not_straight`, `grid_arc_without_line_through_centre`, `grid_line_alone_in_its_direction`, `grid_line_crosses_no_storey`, `grid_line_beyond_limit`, `area_without_proven_body`, `shaft_opening_not_cut` (`class`: `ShaftOpening`) | The element is not in the export. A shaft opening is no element of the IFC: it is counted because its cut from the floors, ceilings and roofs it passes through is read on Revit 2024 only (RE-345), so on a 2025 to 2027 file they stay whole. | the `skipped` item of the same reason |
| `body_not_drawn` | `unsupported_geometry_curve`, `unsupported_geometry_profile`, `unsupported_geometry_missing_dimensions` | The element is written with no body. | the `skipped` item |
| `opening_not_cut` | `unsupported_geometry_unresolved_host` | A door or window has no host to cut. | the `skipped` item |
| `storey_not_bound` | `unsupported_geometry_missing_level` | The element is written outside any storey. A part of an aggregate (a stair's flights and landings) reaches its storey through its whole, so it is counted only where its whole is not in one. | the `skipped` item |
| `outline_not_read` | `floor_boundary_annotation_only` | A floor keeps its boundary annotation alone. | the `skipped` item |
| `outline_not_read` | `space_outline_is_record_box` | A room or space is its record's box. | `exported.bounding_box_spaces` |
| `outline_not_read` | `area_body_refused` (`detail`: why) | An exported Area has no body. | `exported.area_body_refusals` |
| `body_left_as_box` | `body_is_record_box` (`detail`: the `BodySource`) | The body is only the record's bounding box. | `exported.bounding_box_bodies` |
| `body_left_as_box` | `slab_shape_refused` (`detail`: why) | A floor, roof or ceiling whose corner vertices are shape-edited keeps its record's box (RE-336). | `exported.slab_shape_refusals` |
| `body_left_as_box` | `wall_base_cut_refused` (`detail`: why) | A wall whose base join names such an element keeps its base (RE-336). | `exported.wall_base_refusals` |
| `body_left_as_box` | `wall_end_extension_refused` (`detail`: why) | A wall with an edited elevation profile whose end stops short of the walls its record joins there keeps the end its record gives (RE-337, RE-348). | `exported.wall_end_refusals` |
| `body_left_as_box` | `wall_profile_extension_refused` (`detail`: why) | A wall with an edited elevation profile that goes on past it keeps, past it at an end, what the profile's opening gives it where that end of the opening is not read or the stretch is longer than the wall is thick (RE-358). | `exported.wall_profile_refusals` |
| `body_left_as_box` | `saved_mesh_not_used` (`detail`: why) | An element is still its record's box after the pass that draws a box from the mesh Revit saved for it, or a room whose ceiling steps or slopes still the straight block of its outline (RE-529), and why that mesh was not used (#1645). | `exported.saved_mesh_refusals` |
| `value_left_out_exporters_disagree` | none | Not recorded: such a value is left out by a rule for a whole class of element, in the reader that would write it, and nothing counts them; there is no per-element decision to log until a reader does. | |

A piece the writer folds into another element's body (`exported.body_pieces_folded`,
#1424) has no entry: it clones its owner's properties and storey, and neither the
`exported` counts the body and outline decisions are totalled against nor the
`skipped` items made from geometry gaps count it.

A frame with no ElementId (`element_record_without_element_id`) has an entry with
its stream and offset and no ElementId. An entry about a geometry gap or a body
or outline decision takes its stream and offset from the element's provenance
(see `--element-provenance`), when the walk decoded the element.

What an entry's `offset` is, and what has been measured:

- For the reasons made from the element-record frames
  (`element_record_without_element_id`, `element_record_without_volume`,
  `element_record_in_non_primary_design_option`,
  `element_record_not_in_export_phase`, `room_not_in_export_phase`,
  `element_record_empty_curtain_panel`, `element_record_category_not_read`) it is
  the frame the scan read. A scan that
  finds an element framed in several partitions keeps the last frame in scan
  order, partition number and then offset, with no test of vertical extent. The
  frame `decoded.element_provenance` names for an exported element is the one
  the exporter selected (`select_instance_records`: the newest partition and,
  within it, on Revit 2024 and later the greatest vertical extent), so the two
  can name different frames of the same element.
- On Revit 2008 to 2023 files `element_record_frame_stopped` is made from the
  frames of the marker scan that did not become an element (see
  [Element record stages](#element-record-stages)): its `class` is the stage the
  frame stopped at (a stage code, not a Revit class), and its `offset` is where
  the frame's ElementId is stored, 52 bytes before the marker (48 on Revit 2008).
  A frame stopped before its record has no ElementId; a frame with no volume has
  its record's.
  `tests/element_record_stages.rs` re-reads the bytes at those entries on
  Revit_IFC5_Einhoven (Revit 2023): a marker 52 bytes on and, where the entry
  has an ElementId, that id at the offset.
- `tests/export_decisions_counts.rs` re-reads the bytes at the entries of those
  sixteen frame reasons (the six above, `element_record_family_space_without_body`, `element_record_family_type_draws_nothing`, `element_record_curtain_host_panel`, `element_record_insulation_without_host`, `element_record_family_instance_in_terrain`, `element_record_space_bounded_by_link`, `element_record_rebar_without_centre_line`, `element_record_steel_connection`, `element_record_category_not_read` and `ground_surface_not_read`)
  on Revit 2024 and later, and finds the element's id there or a second-prologue
  frame inside its record. It does not read the offsets of Revit 2015 to 2023
  files or of `Global/Latest`, and it checks the entries placed from the
  provenance table only against that table. Those are not verified.

Why a switch of its own, not `--element-provenance`: the log is bounded (at most
5,000 entries a reason, whatever the model; 1,000 of each stage for
`element_record_frame_stopped`, whose counts in `skipped` are complete) where the provenance table lists
every keyed element, up to the 250,000 it holds
([Provenance table size](#provenance-table-size)), and it needs no table in the
sidecar. Where an entry's
evidence is an element the walk decoded, its stream and offset are read from a
table built for the purpose and dropped. Someone asking why an element was left
out should not have to pay for the table, and someone checking offsets should not
get the log.

### Element record stages

A Revit 2008 to 2023 file takes another element-record layout than 2024 and
later: an ElementId 52 bytes before the record marker (48 on Revit 2008), not the
frame's first bytes. The rejected-frame reasons above (`element_record_without_element_id`,
`element_record_without_volume`) read the 2024 layout and count nothing on these
files, so a file that exported no element showed only
`low_confidence_schema_scan_candidate` and nobody could tell which stage lost
its elements (#1389, from the files reported on #421). `decoded.element_record_stages`
counts what became of the frames at the file's markers, per partition stream
(`streams`) and in total (`total`), where the scan and the recovery already decide:
no further pass over the file. It is present for any export of a file that takes
that layout, which includes a file saved by Revit 2024 or later whose schema is an
older release's, even when each count is zero (that is what says where the records
stopped), and absent otherwise and for a placeholder export, which writes none of
what was decoded. A family file (`.rfa`, `.rft`) reads its elements from
`Global/Latest`, so its project records are none and mean nothing: its report is
there, and `rvt-ifc` prints no line for it. The file name decides that, not the
file's streams: the synthetic project fixtures carry a `PartAtom` stream, as a
family does. It is in the diagnostics only; the IFC is not changed.

The counts are integers added where the scan already decides, whatever the export
asks for: the default export lists no frame and allocates no name for one. Only
`--export-decisions` lists the frames that stopped (below), by asking the
recovery for them before the walk is made.

| Count | What it is |
|---|---|
| `markers` | Places that hold the file's marker: the tags of `Outline`, four `ff` bytes and `ElementParents`. |
| `stream_not_read` | Partition streams that did not inflate, so that their markers are not counted: 1 on the entry of such a stream. It enters no step; when it is all a file has, `stopped_at` is `stream_not_read`, not `no_markers`. |
| `declared_id` | Of the markers, those with a `u32` ElementId that `Global/ElemTable` declares 52 bytes before them and the tag of `ElementHeader` 8 bytes after it. Counted beside the steps: a placed instance whose frame lies inside its element's record gets that record's id (`id_from_enclosing_record`, RE-315). |
| `frame_outside_stream`, `category_out_of_range`, `box_not_valid`, `no_declared_id` | Markers that gave no record, by where they stopped: a field of the frame lies outside the stream; the `BuiltInCategory` is out of range; the bounding box is not finite or ends before it starts; the frame has no declared id of its own and none from a record around it (this one can include frames inside the documents of loaded families, RE-135, whose ids no ElemTable record declares: it is not a count of lost elements). |
| `records` | Markers that gave a record. |
| `not_placed_instances`, `placed_instances` | Records that are container members or type symbols, and those that pass the RE-21 instance rule. |
| `without_volume`, `with_volume` | Placed instances whose box has no volume (Revit's export leaves them out, #309), and those whose box has. These are frames of every category, and an element can have a frame of each. |
| `superseded`, `nested_components`, `selected` | Of the frames with volume, those a newer frame of the same ElementId replaces, and the newest frame of each ElementId. `nested_components` is 0 since 0.32.0: a nested device goes on to the export, which leaves it out if it draws nothing (RE-557). |
| `in_non_primary_design_option`, `not_in_export_phase`, `nested_in_door_or_window`, `category_not_exported`, `empty_curtain_panel`, `handed_to_export` | Of the selected frames, those left out for their design option, their phase, a category no class of the export has, or being a curtain panel that fills its grid cell with nothing (RE-580), and those that became elements handed to the export. `nested_in_door_or_window` is 0 since 0.32.0, for the same reason as `nested_components`. |

A frame is counted once, at the first check it fails, and the checks run in the
order of the scan: a field outside the stream stops it at the first one read; the
category is checked before the container, the placement kind, the class tag and
the box are read; the box is checked before the ElementId is settled. A frame with
an out-of-range category and no declared id is therefore a `category_out_of_range`
stop, not a `no_declared_id` one, and a frame with a bad box and no declared id is
a `box_not_valid` stop.

Each step counts exactly what the one before it passed on and left, so the
counts add up, per stream and in total: `markers` is the four stops plus
`records`, `records` is `not_placed_instances` plus `placed_instances`, and so on
down to `selected`, which is the four ways it is left out plus `handed_to_export`.
The elements handed to the export then add up to what became of them:
`written_to_model` counts, in the IFC model, the elements the model holds, one for
each ElementId, and the rest were set aside after the recovery, each for one
cause. `id_already_held` counts those the walk dropped because an element of an
earlier reader (an ArcWall, a `Global/Latest` instance) already held the
ElementId; `below_min_confidence` those below the minimum confidence, which the
default export hides; `not_written_by_class` the others, by the Revit class they
were handed as, which are elements the exporter writes nothing for. That last
bucket is counted by class and not attributed to a cause beyond it.
`handed_to_export` is `written_to_model` plus `id_already_held` plus
`below_min_confidence` plus the sum of `not_written_by_class`.
`exported.building_elements` also holds the elements other readers write (Areas,
ArcWalls, the parts of stairs and curtain walls), so `written_to_model` is checked
to be no more than it, not equal to it. When `written_to_model` is 0,
`stopped_at` names the stage the file's records stopped at:
`elem_table_not_read` or `schema_has_no_element_marker` (the scan could not
start), `stream_not_read`, `no_markers`, the stop that took most of the markers,
`no_placed_instances`, `without_volume`, `nested_components`, the way that left
out most of the selected frames, or, of the elements handed to the export, the
cause that set aside most (`id_already_held`, `below_min_confidence`,
`class_not_exported`). `rvt-ifc` prints a line of its own with it on stderr.

The frames that stopped before they were records, and the placed instances with
no volume, are also in `skipped` as `element_record_frame_stopped`: `count` is
their number, counted from the integers above, and `classes` counts them by stage
(`frame_outside_stream`, `category_out_of_range`, `box_not_valid`,
`no_declared_id`, `without_volume`). They are frames, not elements: they are of
every category, an element with a frame of no volume and a newer one with volume
is written, and a count such as 1,837 is not 1,837 lost elements (the MCP server's
`diagnostics_summary` says the same of its `count`). The item does not feed
`unexported_element_records` or the warning of `element_record_without_element_id`.
With `--export-decisions` the log of decisions has an entry for each frame, with
the stream and the offset of the place where the frame's ElementId is stored. The
counts are complete and the log is capped: it keeps at most 5,000 entries of a
reason, and of this reason 1,000 of each stage, in ElementId order with the frames
that have no ElementId first, so that a stage with many frames does not leave the
others out; `export_decisions.reasons` gives the total, the number recorded and the
number dropped.

Measured on Autodesk's 33 sample projects of 2015 to 2023 by Measure run
41932213967 (head f44b028d), before the set-aside causes above were added: every
count added up, per stream and in total (`element_stage_counts.txt` ended `ok` on
all 33), and the IFC was byte-identical to main's. Together the 33 projects (41
partition streams) have 197,463 markers, 196,482 of them with a declared
ElementId; 4,477 stopped at the category and 175 at the id, none at the box or
outside the stream, and 192,811 gave a record; 167,702 records are placed
instances, 66,250 of them with no volume, and 101,452 with; 98,119 frames were
selected (3,333 superseded, on one project saved with two partitions, and none
nested), and 87,366 were handed to the export, of which the models hold 87,315.
The 51 not written (1 to 6 on each of 22 projects) were not attributed to a cause
in that run; the causes above count them, and are not yet measured on this head.

`tests/element_record_stages.rs` checks it on Revit_IFC5_Einhoven (Revit 2023):
the markers, and the markers with a declared id, are counted again from the
partitions' bytes, stream by stream; every step adds up; the elements handed to
the export are the elements written and those set aside; the item and the log
have the stages' counts, and the default export has the same counts and item; each
log entry points at a marker 52 bytes on. On the committed synthetic
`corpus/tier1/structural-2023` project, whose partitions hold no record, nothing
is written, `stopped_at` names a stage before any marker and `rvt-ifc` prints it;
on the committed family `tests/fixtures/families/empty.rfa` `rvt-ifc` prints no
line. `tools/re/element_stage_counts.py` makes the same checks on a
`diagnostics.json`; Measure runs it on each of Autodesk's sample projects
(`-f samples=true`, `element_stage_counts.txt`).

## Schema

`schema_version` is currently `1`. Additive fields may appear in a future
minor release; incompatible changes must increment this number.

| Field | Type | Meaning |
|---|---:|---|
| `schema_version` | integer | Diagnostics schema version. |
| `mode` | string | `placeholder`, `default`, or `diagnostic_proxies`. |
| `input` | object | Revit version and build, the file name of the path Revit last saved the file at (`original_path`, without its folders), the export's project name, which required streams are present, and `release_support`: how the release's element records are read, as the `status` (`verified`, `partial`, `experimental`, or `unsupported` where none are read) of the `docs/support-matrix.json` row named in `capability` (#871). An `experimental` release also adds a warning. |
| `decoded` | object | Counts recovered by reader-side scanners before IFC emission. |
| `exported` | object | IFC model entity counts, geometry count, materials, units, storeys. |
| `skipped` | array | Suppressed items, grouped by reason and class. |
| `unsupported_features` | array | Known exporter gaps that affected this output. |
| `warnings` | array | User-facing caveats for this specific export. On a Revit 2024 or later file that holds an Area or an area boundary line, one says how many declared chain records have an entry block that does not read (it does not fit the record, or an entry's second word is not -1): the Area reader does not see them, an Area among them with it (RE-333). It is absent from a file with neither. |
| `confidence` | object | Coarse export-readiness level and booleans for metadata/elements/geometry. |
| `source_coverage` | object (optional) | Measured coverage from export/decode counts. `status` is `measured` when at least one fraction has a trustworthy denominator; otherwise `unset` with null fractions. Never invents ratios. |
| `formats_latest_integrity` | object (optional) | `Formats/Latest` page-boundary integrity under the narrow gate of #151 (the 353-byte layout-gap strip after every 64,896 bytes via `rvt::stream_layout::strip_layout_gaps`, RE-518 — the key name `checksum_tail_stripping` is kept for schema v1 compatibility and is `enabled`, #410; every gzip member carries its CRC32 and ISIZE trailer). Multipage streams report `integrity_status: uncertain` and `diagnostic_code: RVT_FORMATS_MULTIPAGE_UNVERIFIED` without claiming completeness. `schema_scan_truncated` / `schema_scanned_bytes` are kept from before #410, when schema parsing stopped at the 65536-byte scan limit: parsing now reads the whole stream, so the first is always `false` and the second the whole inflated length (`null` where inflate failed). |
`skipped.reason` is stable enough for automation. Geometry-related reasons use
the `unsupported_geometry_*` prefix and currently include
`unsupported_geometry_curve`, `unsupported_geometry_profile`,
`unsupported_geometry_unresolved_host`, `unsupported_geometry_missing_level`,
and `unsupported_geometry_missing_dimensions`. A single element can appear in
more than one geometry bucket because these are condition counts, not a
deduplicated element total. A whole whose aggregated parts carry its body, a
stair or curtain wall as Revit's export draws them, is in neither
`unsupported_geometry_profile` nor `unsupported_geometry_missing_dimensions`:
it is counted in `exported.building_elements_carried_by_parts` (RE-440).

`stream_not_read_resource_limit` lists the streams a resource limit kept from
being read whole (#1075), and those the file itself cuts short (`stream_cut_short`,
`Error::StreamCutShort`, opened with `cfb 0.17`), damaged or not
copied whole: `classes` maps each stream's name (`Partitions/189`)
to how many limits stopped it, `count` is the number of streams, and one
warning per stream, beginning `Not read whole:`, gives its stored size, the
limit and which one it was (the stream limit, one inflated member, or the
stream's inflated total), or how many of its bytes the file holds. Every reader went on without those streams, so the
export is missing what they hold. `rvt-ifc` and `rvt-gltf` write no model and
exit with status 3 when this item is present, unless `--allow-partial`.

`work_budget_reached` lists the readers that stopped at a work budget
(#1833, #1845): `classes` maps each reader (`pipe_connector_tests`,
`room_solid_headers`, `sketch_loop_solve`, ...) to how many times it stopped
since the file was opened, `count` is their sum, and one warning per reader
begins `Work budget reached:`. Each reader counts its work against a budget
no real model is known to reach, so that a file built to make it work
without end cannot hang the export; past it the reader leaves out what it
would have read (a pipe's ports, a room's outline, a slab's sketch profile),
as an unread stream leaves out what it holds. The export's own geometry has
budgets too: a wall's top left uncut (`wall_top_pieces`,
`wall_top_covered_parts`) or not cleared as embedded
(`wall_top_embedded_pieces`), a roof or slab envelope not drawn
(`envelope_pieces`), the mullion ends in a crowded grid cell counted as
continued by none (`mullion_end_cells`), and no element contained in a space
(`space_containment`). No option raises a work budget. Unlike an unread
stream, a stop does not make the export partial: `rvt-ifc` and `rvt-gltf`
write the model and print a warning naming each reader, Python's
`write_ifc` returns the IFC with a `RuntimeWarning`, and the MCP server's
exports write the file with the stops in their notes (Griffin, 2026-11-12:
"Write it, with a warning"). The stops are kept with the
open file: a second export of it, which reads back what the first read,
reports them too. A reader that export runs again adds its stops again, so a
count is how often the reader stopped on the open file; which readers stopped
is exact for each export.

`element_record_without_element_id` counts the element records of every
recovered category whose frame is in place (the `BuiltInCategory` at `+0x12`
and the bounding-box marker at `+0x50`) but whose `+0x00` holds no ElementId,
keyed by class in `classes`. The recovered categories include walls, doors,
windows, columns, floors, building pads and rooms, plus the RE-33 product
categories: furniture, casework, plumbing fixtures, specialty equipment,
ceilings, curtain-wall mullions and panels, railings, wall sweeps, ducts,
duct fittings, pipes and pipe fittings, and the RE-36 structural categories:
structural framing, structural columns, structural foundations and generic
models, and the RE-37 categories: lighting fixtures, air terminals,
food-service equipment, planting, parking, entourage, hardscape, vertical
circulation and ramps. Only placed instances count (no
container reference, placement kind `0xffffef7f`), so container members and
type symbols do not inflate it. Only frames inside the partition's leading
record chain count: records after it belong to loaded families' own documents,
whose frames are not model elements. A second-prologue frame whose enclosing
record carries a declared ElementId is exported under it and not counted
(RE-35). The frames that remain sit in records whose ElementId the element
table does not declare, so none is exported. More than one cause is known and
one has been measured: on the one Revit 2027 model compared with Revit's export
of the same save, all 84 were deleted elements, which a file saved in place
keeps and which Revit's export does not write (between its two saves the record
chain was the same and the table declared 143 fewer of its records, #1838). An
element table read short leaves real elements out instead, as it did on
Autodesk's Snowdon Towers 2024 architectural sample (below), and other causes
are not ruled out. A matching warning states what was measured on that one
model and that the model is likely incomplete if nothing was deleted. It is
absent on `2024_Core_Interior.rvt`, on the RE1 models, on every
project-count fixture and, since RE-41 declares the ElemTable's second id,
on Autodesk's Snowdon Towers 2024 architectural sample, where it was 37
(16 walls, 4 columns and 17 generic models, all in Revit's own export) (see
`reports/element-framing/RE-30-snowdon-generalisation.md`,
`reports/element-framing/RE-33-product-categories.md` and
`reports/element-framing/RE-35-partition-record-wrapper.md` and
`reports/element-framing/RE-36-structural-categories.md`).

`element_record_without_volume` counts placed instances of a recovered
category whose record bounding box is flat on some axis. These are 2D symbol
families (a floor drain drawn in plan, a wheelchair turning circle, an
accessible clearance zone) with no 3D body. Revit's own IFC export leaves them
out, and so does rvt-rs. A flat surface of the ground is another matter: it is
written (RE-643) and not counted here. They are omitted by design, not missing, so they do
not count toward `unexported_element_records`. On Snowdon Towers all 60 of
them (45 specialty equipment, 15 plumbing fixtures) are absent from Revit's
export, and no element Revit does export lacks volume (#309).

`shaft_opening_not_cut` counts the shaft openings (`OST_ShaftOpening`) of a
Revit 2025, 2026 or 2027 file, one per ElementId, each with the last frame the
scan read, under the class `ShaftOpening`. Revit's export cuts a shaft from the
floors, ceilings and roofs it passes through; rvt-rs reads that cut on Revit 2024
only, because the only shafts measured on 2025 (two in Autodesk's `rac_advanced`)
cut nothing, so the check against the same project's 2024 save could not catch a
bad cut (RE-345). On a later release those floors, ceilings and roofs stay whole.
A shaft is no element of the IFC, so it does not count toward
`unexported_element_records`. The item is absent on Revit 2024 and earlier.

`element_record_in_non_primary_design_option` counts placed instances of a
recovered category that belong to a design option other than their set's
primary one. Revit's own IFC export writes the main model and each option
set's primary option by default, and leaves the other options out; rvt-rs
reads the primary from the set's name entry and does the same. These are
omitted by design too, and do not count toward `unexported_element_records`.
A set whose primary cannot be read keeps all its options. On Snowdon Towers
the count is 27 (9 floors, 9 slab edges, 8 walls, one generic model), none of
which Revit's export holds (RE-40). On Revit 2016 to 2023 the item is
reported too (RE-315): Autodesk's `rst_basic_sample_project` of each of those
releases counts one `Mass`, which Revit does not export, so its `Mass` leaves
the production class counts and the exported IFC does not change.

`element_record_not_in_export_phase` counts placed instances of a recovered
category that do not exist in the export phase: created after it, or
demolished in it or before it. With no phase chosen, Revit's own IFC export
shows the project's last phase and leaves these out; rvt-rs does the same,
and they do not count toward `unexported_element_records`. `rvt-ifc --phase`
names another export phase, by its name or ElementId. A room is not counted
here: Revit's exporter skips it by its own phase, not by its status. On
Snowdon Towers Architectural (2024) the count is 6 (Floor), the slabs of #328,
which are created and demolished in the Legends phase (RE-184). On Revit 2015
to 2023 the same filter applies (RE-315, RE-372); no Autodesk sample has an element
outside its last phase, and the counts of the held-out Vitoria Project (Revit 2018)
and of BIMcollab's Revit 2015 example are the only evidence that it is right on a
32-bit file. A read of the phases that fails on
a Revit 2015 to 2027 file is reported in `warnings` ("The project's phases
could not be read"), and the export then writes every element.

`room_not_in_export_phase` counts placed rooms whose own phase
(`RoomElem.m_phaseId`, Revit's `ROOM_PHASE`) is a phase of the project other
than the one rooms are judged against, as Revit's exporter leaves out a room
whose phase is not the export phase (RE-326). That phase is the export phase,
the project's last unless `rvt-ifc --phase` names another, except where no
phase is named and the last holds no room: then it is the latest phase that
holds any (`room_phase_fallback`, below), and that Revit's exporter leaves out
the rooms of the other phases at that phase is not known, because no Revit
export made at the last phase of such a project exists. There is one item for each phase the rooms sit
in: `count` and `classes.Room` are the rooms, and `phase` is that phase's name
(`ElementId <n>` where the file names none; `--anonymize` replaces it). A room
whose phase is unset or unread is written and not counted, and so is an Area or
an MEP space, which Revit's exporter does not check against a phase. Autodesk's
`rac_basic_sample_project` has 14 rooms in Working Drawings, the second of
three phases, and none in its last, Learning Content: its default export is
`room_phase_fallback` (`Working Drawings`, 14) with none counted, and
`--phase "Learning Content"` counts the 14 and holds no `room_phase_fallback`
(Measure runs 42035308270 and 42035311977 at `ea0c7449`, each save of 2018 to
2027; RE-326 §9.4). Revit 2016 to 2023 apply it as they apply the
element filter; Revit 2015 and earlier write every room, as every element
(#1332).

`room_phase_fallback` (#1359) is present only where no phase was named and the
project's last phase holds no room, so the export writes the rooms of the
latest phase that holds any. `phase` is that phase's name (`ElementId <n>` where
the file names none; `--anonymize` replaces it) and `rooms` the placed rooms of
it, each counted once: the rooms the phase rule would otherwise have left out,
each then written or left out for its own reasons, such as having no body. Only placed rooms
count, both for the last phase holding a room and for the latest phase that
holds any: an Area and an unplaced record (RE-326 §2) hold no room, so an
unplaced record in the last phase does not stop the fallback and one in a later
phase than the placed rooms does not move it. A placed room whose phase is
unset, unread or not one of the project's is written as before and does not
count either. Where a release's records cannot be scanned for placement there
is no fallback. Every other element still follows the last phase (RE-184), the
rooms of the other phases are left out and counted in `room_not_in_export_phase`
as before, and a phase named (`rvt-ifc --phase`, Python's `phase=`, the MCP
server's `phase`) is exact: naming the last phase writes none of these rooms.
`rvt-ifc` prints a line saying so, the Python bindings raise a
`RuntimeWarning`, and the field is absent from every other export. It is a
choice by Griffin (2026-11-05), not a measurement of Revit's default: no Revit
export made at the last phase of such a project exists, and rooms all in one
phase cannot overlap. A project with no room in its last phase gets earlier
rooms that Revit's default might leave out.

On Revit 2024 to 2027, a door or window is written as its opening alone,
with no door or window, only where its type's native record was read with
an empty geometry map (RE-84, RE-299). Where the type's parameter block
holds no map and its native record was not read (a large file over its
limits, #1247), the element is written as a door or window drawn as its
record box, and `warnings` gives their number ("door(s) and window(s) are
written as doors and windows though nothing read tells whether their type
draws geometry"). One that is a cased opening in Revit is its opening alone
in Revit's export.

`element_record_empty_curtain_panel` counts placed curtain panels of an empty
type, which fills a grid cell with nothing. In English its family is "Empty
System Panel". Revit's own IFC export leaves every one of them out, and so does
rvt-rs: all 24 on Snowdon Towers. The type's own record says it in any language
(`SysPanelFamSym.m_empty`, RE-580). On Revit 2015 to 2023 they're counted in
`element_record_stages`, as `empty_curtain_panel`. As a cross-check, an empty panel type stores no material (the
`u64` after its type-object tag is unset), where Snowdon's glazed and solid
panel types name "Glass" and "Default". An empty-family type that carries a
material is reported in `warnings`. The material alone isn't used, because a
panel set to "By Category" may store no material either (#309).

`area_without_proven_body` counts the Areas of a Revit 2015 to 2023 file that are not written, because neither Revit's plan topology (RE-333) nor the lines of their area scheme prove a region around their point, or no body is proven (RE-324). `classes` gives the count by the reason their body has none, the reasons of `exported.area_body_refusals` (RE-317), with the seven of Revit's plan topology (RE-333: `area_not_in_one_plan_topology`, `area_circuit_not_found`, `area_circuit_side_not_read`, `area_circuit_area_differs`, `area_arc_not_finite`, `area_point_outside_circuit`, `area_circuit_too_large`; the plan topology's reason is the Area's where the lines' arrangement gives none either) and `area_regions_disagree` (both give a region and it is not the same one): `boundary_lines_not_readable` (the group's lines cannot be read as a whole, or a line off the plan axes lies where the Area's region does, RE-330), `point_in_no_single_region`, `named_lines_not_in_scheme_and_level`, `two_areas_one_region`, `next_storey_not_proven`, `point_not_read`, `level_or_scheme_not_named`, `boundary_line_not_read`, `no_boundary_lines`, `levels_not_recovered` and `named_lines_not_on_region`. It does not say that Revit's export leaves them out: writing every placed Area wrote spaces Revit's export lacks on a held-out project (RE-324), and Revit's exporter makes no space for an Area with no enclosed boundary, which rvt-rs does not read. Revit 2024 to 2027 write an Area without a body and counts it in `exported.area_body_refusals` instead.

`element_record_curtain_host_panel` counts the curtain panels left out because each is the host panel of another curtain wall's grid: a curtain wall whose element record keeps the panel category and whose wall record holds a `HostPanelInfo` naming the owner's placeholder panel (#1975, RE-462). Revit's own IFC export folds such a panel into its owner and writes no element for it: the 23 of Snowdon Towers Architectural (local only). Revit 2024 only, the one release a file holding them is measured on. A check that could not run is reported in `warnings`, and every panel is then written.

`element_record_rebar_without_centre_line` counts the reinforcing bar elements left out because the line their bars run along isn't in the file, or isn't read (RE-543). Files from before Revit 2023 save none, and a set whose bars have different lengths saves one for each bar, which isn't read. The element's box holds all the bars of the set, so it isn't drawn in their place.

`element_record_reinforcement_off` counts the reinforcing bar elements left out because `rvt-ifc --no-reinforcement`, or `ExportOptions::with_no_reinforcement`, asked for it (#1829). It counts Revit's elements, where a set of bars is one. Up to Revit 2024 a full export writes each bar of a set, so there it's fewer than the `IfcReinforcingBar`: the 346 elements of `rst_basic` 2023 are 3,680 bars. From 2025 on a set is one `IfcReinforcingBar`, and the two are the same but for bars whose centre line isn't read. Nothing else is left out, and an export without the switch has no such item.

`element_record_insulation_without_host` counts the pipe and duct insulation left out because what it covers, its owner in the file's element table, is not in the export as a pipe or duct, or as a fitting or accessory of one (#2392). An `IfcCovering` that covers nothing would say less than none.

`element_record_family_instance_in_terrain` counts the family instances of the Toposolid category, which are not written (RE-524): the terrain and its sub-divisions are of the class `Toposolid`. One file is known to have such an instance, a Revit 2026 house, and Revit's own IFC export leaves it out.

`grid_line_not_straight` counts the grid lines that are neither level lines nor level arcs, which are in no `IfcGrid` (RE-539). A line saved in several copies that don't say the same is counted here too. `grid_arc_without_line_through_centre` counts the arcs whose centre no straight grid line runs through on any storey. Revit's own exports leave these out as well: an `IfcGrid` needs a second set of axes. For the same reason `grid_line_alone_in_its_direction` counts the straight lines that are in no grid on any storey they cross, since no line of another direction is left to go with them, and the decision log says which way each runs, in full, and which of the other directions is nearest to it. `grid_line_crosses_no_storey` counts the lines and arcs that don't reach the elevation of any storey. `grid_line_beyond_limit` counts them all where a file has more than any building could: over 1,048,576 axes in all its storeys together, or lines in over 1,024 directions or round over 1,024 centres. Such a file is damaged, and has no grid.

`element_record_space_bounded_by_link` counts the MEP spaces that walls, floors or ceilings of a linked model bound, which are not written (RE-528). Revit's own IFC exports of six MEP files leave out all 215 of them, and write the 174 that the file's own walls bound in two others.

`element_record_steel_connection` counts the connections placed with Revit's own steel tools, and any whose class isn't read, which are not written (RE-560). They share the Structural Connections category with bolts and embeds that are families, and those are written. No Revit export at hand shows what Revit writes for one, so unlike the other reasons here this one doesn't say that Revit's export lacks them.

`element_record_category_not_read` counts the elements of kinds that rvt-rs doesn't read yet, though Revit's export writes them or may: flexible pipes, fascias and soffits of roofs, curtain systems, duct linings, MEP fabrication parts, placeholders of ducts and pipes, fabric reinforcement and rebar couplers (#2547). Only placed elements with a volume count. Its `classes` are Revit's names of the categories, and `rvt-ifc` prints them in a line of its own.

`ground_surface_not_read` counts the surfaces of a ground from before toposolids whose own record doesn't say whether they're the ground, a sub-region or the ground under a building pad, which are not written (RE-643). Revit's export names a surface after that, and says by it whether it belongs in the `IfcSite`. No file at hand has one.

`element_draws_nothing` counts the family instances left out because their saved graphics decode cleanly to no surface and hold no rendered content (RE-557): a connection node made of other families alone, a family of void forms that only cuts its hosts, an instance whose parameters hide everything. Revit's own IFC exports of four projects have none of the 152 there, and those of three others have all 181 of their rendered plants and people, which are written. The parts of a node are elements of their own and stay. A door, a window and an opening are written whatever they draw. It is counted where the saved graphics are read, by default from Revit 2015 on, and its `classes` are the IFC entities the elements would have been.

`element_nested_graphics_not_read` counts the switches, electrical fixtures and electrical equipment that are nested in another of their category (RE-79), where the export doesn't read the saved graphics: with `--no-saved-meshes`, or where reading them failed, which `warnings` says. Most of them draw nothing, and Revit's export has only those that do. With the saved graphics read, `element_draws_nothing` tells them apart.

`element_record_family_type_draws_nothing` counts the plumbing fixtures left out because their type's saved graphics, at Fine detail, decode cleanly to no surface with a branch left out as not visible (RE-363). Revit's own IFC export writes such an instance only when it has a body. Other categories are written whatever their type draws: the rule is measured only on this one. A check that could not run is reported in `warnings`, and every fixture is then written.

`element_record_family_space_without_body` counts the family instances written as `IfcSpace` through their "Export to IFC As" that are left out because their family draws no model form for their parameter values (every model form is a void, or hidden by its `Visible` or by the parameter it is bound to). Revit's own IFC export writes a family instance that is not a door or a window only when it has a 3D body, and leaves these out: the 89 bicycle bays of the BIM4LCA terrain office, whose "Stripe Y/N" is 0 (RE-312). An instance whose family document is not found, holds no form, nests a family instance, or has a form bound to a parameter whose value was not read is written. When the check cannot run (a Revit release outside 2023 to 2027, or a read that fails), `warnings` gives how many instances were not checked and why, and all of them are written.

`unsupported_features` carries exactly one geometry-coverage code:
`real_file_element_geometry` when **no** exported building element has a
recovered body, and `partial_element_geometry` when some do and some do not
(Core Interior after #204: 256 `IFCCOLUMN` with bodies, 82 slabs/spaces
without). Neither appears once every exported element carries geometry.

It also carries one parameter code (#35):
`revit_element_parameters_to_ifc_property_sets` when the export writes no value
into an IFC common property set (`Pset_*`), and
`partial_revit_element_parameters` when it writes some. Revit's exporter fills
those sets from element parameters, and rvt-rs writes the ones it reads, such as
`Reference`, `SerialNumber`, a door's `IsExternal` and a pipe's
`InvertElevation`. The rest of an element's saved parameters are read (RE-207) and listed by `rvt-elements`, Python and the viewer's info panel, but written to IFC only by `rvt-ifc --revit-property-sets` (RE-210).

It carries `revit_compound_assemblies_and_walltype_widths` only when a wall, a
slab other than a stair landing, a roof or a ceiling is written with no
`IfcMaterialLayerSetUsage`. Where one is written, its layers, materials and
widths are read from the host type's compound structure (RE-53, RE-112). RE-58
scored the sets against Revit's bodies: whole sets within 0.001 ft on 88 of 88
on Core Interior, 15 of 15 on RE1 Architecture and 1,196 of 1,207 on Snowdon
Towers.

Important nested fields:

| Field | Type | Meaning |
|---|---:|---|
| `decoded.production_walker_elements` | integer | Elements accepted by the conservative production walker path. |
| `decoded.diagnostic_proxy_candidates` | integer | Low-confidence candidates available to diagnostic export. |
| `decoded.arcwall_records` | integer | Version-gated ArcWall records exported as `IFCWALL`. |
| `decoded.parameter_value_count` | integer | Property values the export writes in `Pset_*` sets: each element's, and the storeys' and the building's. It equals the values of the IFC file's `Pset_` sets. A piece folded into another element's body (`exported.body_pieces_folded`) writes no set, so its clone of its owner's sets is not counted (it was, before #1424): on the BIM4LCA office the count goes from 54,952 to 54,764 as built and from 55,145 to 54,957 at permit, which the Pset_ values of the IFC file equal (Measure run 41989882391). |
| `decoded.mean_element_confidence` | number | Mean provenance confidence across the elements the production walk decoded (`iter_elements`): `null` where it decoded none. Always written. |
| `decoded.elements_below_min_confidence` | integer | How many of those elements scored below `decoded.min_element_confidence`: the rows the default export hides from the IFC, each one a `below_min_element_confidence` decision and the count of `skipped`'s item of that reason. Always written. |
| `decoded.min_element_confidence` | number | The confidence floor `elements_below_min_confidence` counts under and the default export hides rows at: always `DEFAULT_MIN_ELEMENT_CONFIDENCE`, which is 0.55. Always written. |
| `decoded.recovered_unit_identifiers` | array | The display units of length, area, volume, angle, mass (the structural spec) and time, as the project's Project Units set them: its `UnitsElem` record, or the format maps of its string records where they all agree and the record is not read (RE-445). They describe the source model; the IFC's values and unit assignment are SI. Empty for a Revit 2015 to 2020 file, whose units are saved without spec names. |
| `decoded.unknown_unit_identifiers` | array | Those of the six display units no IFC unit is known for. The export warns when there is one. |
| `decoded.project_display_units` | object | The display unit of every spec the project lists (133 to 150 on Autodesk's samples), by the spec's `ForgeTypeId` (RE-445). Absent where none was read. |
| `decoded.wall_curve_lengths_feet` | object | The length of each exported wall's native curve in feet, by ElementId (RE-252): one of the two lengths Revit's export may write as the wall's `Qto_WallBaseQuantities.Length`. `tools/re/qtos_vs_ifc.py` reads it to count apart a wall whose two lengths differ. It is not written in the IFC file, and is absent when no wall has one. |
| `decoded.walls_type_confirmed` | array | The ElementIds of the exported walls whose native `SWall` record names the type the export gives them (RE-253). Where Revit's export gives such a wall another type, `tools/re/qtos_vs_ifc.py` counts its differing `Width` apart. Not written in the IFC file; absent when there is none. |
| `room_phase_fallback` | object | Present only where no phase was named and the project's last phase holds no room, so the export writes the rooms of the latest phase that holds any (#1359, see `room_not_in_export_phase` above). `phase` (string) is that phase's name, or `ElementId <n>`; `--anonymize` replaces it. `rooms` (integer) counts its placed rooms, each once. Absent in every other export. |
| `revit_property_sets_local_only_values` | integer | Present only with `rvt-ifc --revit-property-sets`: how many of the properties written are built-in parameters whose name was matched on the Snowdon models alone (RE-515, the `local_only` rows of `builtin_parameter_names`), which CI does not fetch and so cannot check. Absent in every other export. |
| `revit_property_sets_systems` | object | Present only with `rvt-ifc --revit-property-sets`; its counts are zero when the file has no native MEP systems (RE-538). `properties_by_set` counts the derived `System Classification`, `System Name`, `System Type` and `System Abbreviation` properties added, by the property set each system writes to: `Mechanical` for duct systems (`RbsHvacSystem`, classifications 1-3) and hydronic supply/return pipe systems (classifications 7, 8); `Plumbing` for sanitary (16), vent (17), domestic hot water (19) and domestic cold water (20) pipe systems; `Fire Protection` for wet (23), dry (24), pre-action (25) and other (26) fire protection pipe systems; and `Electrical - Circuiting` for electrical circuits (their `m_number` written as `System Name`, never to `Mechanical` or `Plumbing`). The set names follow Revit's English parameter-group labels (`LabelUtils.GetLabelForGroup`, the convention of `GROUP_LABELS` and RE-210/RE-515), not IFC standard property sets; the classification-to-group mapping comes from RE-538, RE-530 and the type names read by `probe_system_type_fields`. Each member product receives derived system properties in every mapped non-electrical domain it belongs to, one set per domain; within a domain the lowest native system id supplying each non-empty value wins. `Electrical - Circuiting` is written only when the product belongs to no mapped non-electrical domain, so mechanical/plumbing/fire equipment on an electrical circuit keeps all its non-electrical sets and gets no duplicate `Electrical - Circuiting` set; a set with no actual derived property is not written. `systems` counts the native systems read; `systems_by_set` counts systems mapped to each set; `systems_unmapped` counts flow systems with no evidenced group (pipe classification 22 `Other`, missing, or unobserved), whose derived properties are skipped and which are counted by `systems_unmapped_by_classification`. `systems_by_classification` counts flow systems by `m_basicSystemType` (`"none"` where the type record has none); circuits have no classification and are not counted there. `products_with_multiple_domain_systems` counts distinct member products whose systems name more than one mapped set (for example mechanical equipment also on an electrical circuit, or equipment on both a plumbing and a fire protection system). `suppressed_products_by_set` counts distinct member products whose mapped set was suppressed because the product also belongs to a non-electrical domain, by suppressed set name; under this policy only `Electrical - Circuiting` is suppressed. It is a product-level upper bound on products actually losing attributes: a product counts once per suppressed set even when the suppressed systems' entries were all empty or collided with properties already written under the same name. `products_by_set` counts distinct member products for which the derivation has at least one non-empty candidate property in each named set, before merging with saved native parameters; a product whose candidate names all already exist in the destination set is still counted there, while `properties_by_set` records only properties actually added (so a product whose candidates all collide contributes to `products_by_set` but not to `properties_by_set`). A product may appear in several non-electrical sets, and never in both `Electrical - Circuiting` and a non-electrical set. `products_by_set_classification` counts distinct member products for which a system of each classification contributed at least one property to that written set, by set and contributing classification (`"none"` where none); a system that supplies only empty values or only property names already supplied by a lower native system id is not counted. A product may appear under several contributing classifications within one set and in several non-electrical sets. `derived_only_elements` counts elements that received derived properties although they have no saved native parameter record. `abbreviations_present` counts flow systems whose type abbreviation is non-empty, `abbreviations_absent` those whose type record was found (type name or classification) but whose `m_abbreviation` read absent or empty, and `type_records_missing` those with no type record at all. `classification_unknown_systems` and `classifications_unknown` (classification number to system count) record systems whose `m_basicSystemType` has no measured Revit label (only 1, 2, 3, 7, 8, 16, 19, 20 and 23 are named, from RE-538; 0 and unobserved classes such as 17, 24, 25 and 26 are counted here); for those the `System Classification` property is omitted and the other properties are kept. `error` is present when the native connector/system read failed: only the derived system properties are skipped (the error is recorded, the export's `RevitPropertySetsSystemsSkipped` note carries it, and `systems` and other counts are zero), while the native Revit parameter sets are still attached. A failure reading the saved native element parameters themselves still skips the whole pass with `RevitPropertySetsSkipped`. Absent in every other export. |
| `export_decisions` | object | Present only with `rvt-ifc --export-decisions` (see Export decisions above). Each fail-closed decision behind `skipped` and the `exported` body and outline counts, one entry per element, with a stage, a reason code and where the evidence was read; bounded at 5,000 entries a reason with the rest counted in `dropped`. The `skipped` counts are made from the same decisions. Not written in the IFC file. |
| `export_decisions.cap_per_reason` | integer | The most entries the log keeps of one reason, which is `MAX_DECISIONS_PER_REASON` (5,000) in every log the export writes; the `element_record_frame_stopped` reason shares its 5,000 among its five stages, 1,000 each (#1389). Present only with `rvt-ifc --export-decisions`. |
| `export_decisions.dropped` | integer | How many decisions the cap left out altogether, over every reason and every stage: the total of the `dropped` that `reasons` gives each reason, whose kept entries are in `entries`. Present only with `rvt-ifc --export-decisions`. |
| `decoded.element_provenance` | object | Present only with `rvt-ifc --element-provenance` (see [Provenance table size](#provenance-table-size)). Where each decoded element was read from, by ElementId (#1325): `elements` maps an ElementId to its `carrier` (`partition_element_record_first_prologue`, `partition_element_record_second_prologue`, `global_latest_schema_walk`, `partition_arc_wall`, `partition_area_record`, `partition_derived` or `other`), its `stream` (`Partitions/46`, `Global/Latest`), its `offset` in that stream inflated, the `record_offset` where its ElementId is stored (a partition record header; for a second-prologue frame the enclosing record's, whose id is `enclosing_record_id`, RE-35), its `class_tag` and the `class_name` that resolves to in the file's own schema, its `builtin_category`, and its `native` record (`copies`, which `copy` is named, `stream`, `offset`). An offset indexes the stream as `RevitFile::inflated_partition` returns it, which `rvt-dump` writes as `Partitions_NN.decomp` (#291); for the schema walk it indexes `Global/Latest` inflated as the walk inflates it. `by_carrier` counts every element with an ElementId by carrier, with how many have their offset given (`located`) and how many do not (`unlocated`), whatever the cap of 250,000 listed entries (`omitted_entries` counts the highest ElementIds left out); `unkeyed_elements` counts decoded elements with no ElementId, which have no entry; `native` counts the native records of every element with an ElementId the same way; `layout_release`, `partition_count` and `record_id_bytes` (8 from Revit 2024, 4 before) describe the file. When an element has several partition element record frames, `offset` is the one the exporter selected: on Revit 2024 and later (`select_instance_records`) the frame in the highest-numbered partition, then the one with the greatest vertical extent within it and, on a tie, the later offset (RE-444); on Revit 2008 to 2023 (`select_newest_instance_records`, RE-107) the newest, with no extent test. A native record in several partitions names the current copy (RE-145, RE-216). A body reader may take another copy (the sketch-line readers take the current one), so `offset` and `native.stream` can name different partitions: the copy a reader took is in `value_sources`. The schema-walk carrier is unmeasured: no model of the offsets test has such an element. Not written in the IFC file; absent for a placeholder export and unless asked for. Each element also lists its `value_sources` (#1360), the copy each reader took a value of its body from, and the table its `value_source_counts`. |
| `decoded.element_provenance.native_record_index` | boolean | Whether the export's native passes built the index of native records: `true` where they did, so the elements the index holds a record for are given their `native` record, and `false` where they did not, and then no element has one. Always written with the table (`rvt-ifc --element-provenance`). |
| `decoded.element_provenance.native.with_record` | integer | How many elements the index holds a native record for, counted up as each entry's `native` record is attached: over the elements that have an entry, so an element the walk scored below the confidence floor is not counted, and before the 250,000 cap leaves entries out, so an element the cap omits is counted. Always written with the table. |
| `decoded.element_provenance.native.several_copies` | integer | Of those, how many have their native record in more than one partition (RE-216), whether or not one of the copies could be named current. Always written with the table. |
| `decoded.element_provenance.native.copy_unresolved` | integer | Of those, how many have their native record in several partitions and no copy that could be named current, so their `native` entry gives `copy` `unresolved` and no `stream` or `offset`. Always written with the table. |
| `decoded.element_provenance.elements[].native.class_tag` | integer | The class tag the native record's body opens with, as the record index holds it for the copy the entry names. Written only with the table (`rvt-ifc --element-provenance`), and absent where that copy is unresolved or the index holds no tag for the record; it is a separate field from the entry's own `class_tag`, which the export takes from the element record or from the walk's class. |
| `decoded.element_provenance.elements[].native.class_name` | string | The class that tag names, as the file's schema lists it. Written only with `rvt-ifc --element-provenance`; absent where the copy is unresolved, the index holds no tag, or no class of the schema carries it. |
| `exported.building_elements` | integer | The building elements the IFC file holds as elements: not an `IFCOPENINGELEMENT` building element (RE-84), which `by_ifc_type` lists and this does not count, and not a piece the writer folds into another element's body (`body_pieces_folded`). Before #1424 it counted the folded pieces too. |
| `exported.by_ifc_type` | object | Count of the exported building elements grouped by STEP entity type, as the IFC file holds them: the entities of `building_elements` and the `IFCOPENINGELEMENT` building elements (RE-84). A piece folded into another element's body is not in it (`body_pieces_folded`). |
| `exported.body_pieces_folded` | object | The further pieces of an element of separate loops that the writer folds into the body of the element that owns them, as items of its representation, not as elements of their own (#823), by STEP entity type: a ceiling of several loops is one `IfcCovering` whose body holds every piece. The same entities as `placements` marks `Folded` and the MCP server's `elements.folded_into_bodies`. They are in none of `building_elements`, `by_ifc_type`, `building_elements_with_geometry`, `body_sources`, `bounding_box_bodies` and the other `exported` counts of elements, so each counts what the IFC file holds. Before #1424 `building_elements` and `by_ifc_type` counted them, so their figure from before is the written count plus these (per entity, for `by_ifc_type`); the other counts took a piece's properties, which clone its owner's, and are not recoverable from this field. On the BIM4LCA office they are 47 `IFCCOVERING`: Measure run 41977947391 (head 2fc83c47, before #1424) counted 158 as built and 122 at permit in `by_ifc_type`, where the IFC and Revit's export hold 111 and 75; run 41989882391 (head 0b1bc044) counts 111 and 75 there and `{"IFCCOVERING": 47}` here, and no other model of the 35 whose diagnostics it kept has a folded piece. Empty where the export folds none. |
| `exported.site_surfaces` | integer | The surfaces of the ground, of a project from before toposolids, that the writer makes the body of the `IfcSite` (RE-643). They're no elements of the file, so none of the counts of those has them |
| `exported.site_surfaces_without_body` | integer | Those of `site_surfaces` whose saved mesh couldn't be read. The site's body is without them |
| `exported.building_elements_with_geometry` | integer | Exported elements with enough placement/body data for geometry; not a folded piece. |
| `exported.building_elements_carried_by_parts` | integer | Exported elements with no body of their own because their aggregated parts carry it, as in Revit's export: stairs (RE-39) and curtain walls (RE-46). Not counted in `building_elements_with_geometry`. |
| `exported.storey_names` | array | Recovered building-storey display names, in emission order. |
| `exported.storey_elevations_feet` | array | Recovered storey elevations in feet, aligned with `storey_names`. |
| `exported.storey_bound_elements` | integer | Building elements contained in a specific storey. The rest are contained in the `IfcBuilding`, never in a named storey. |
| `exported.material_names_sample` | array | The display names of up to 12 of the materials the export recovered: a sample for File Status and inspect, not the whole set, which `exported.material_count` counts. Always written; empty where no material was recovered. |
| `exported.layered_element_count` | integer | Elements whose compound layers and layer colours were read (RE-53). The glTF export draws each in its layers where they add up to its body's thickness; the rest are drawn whole. |
| `exported.body_sources` | object | The exported building elements by how their body was derived: each one's `BodySource` property value, counted by value (#409), such as `partition_wall_centreline` or `partition_element_record_bbox`. `none_railing_record_box_withheld` is a railing written with no body: its saved mesh was not drawn, and its record box, which holds a median 0.1% of Revit's body, is not written in its place (#1635, RE-509). `none_toposolid_record_box_withheld` is a toposolid written with no body when its saved mesh does not decode whole (33 of 82 on the four BIM4LCA terrain files, RE-524). A piece the writer folds into another element's body (`body_pieces_folded`) and an `IFCOPENINGELEMENT` are not counted: the pass skips them before it reads a property. Always written; empty where no element carries the property. |
| `exported.approximate_bodies` | integer | Exported building elements whose body is synthesized from the element's own partition record (`BodySource` starting with `partition_*`, for example `partition_pipe_axis` or `partition_beam_axis`): approximate, not decoded saved geometry. Its meaning is unchanged from the `rvt-ifc --revit-property-sets` work: it counts only `partition_*` sources; see `synthesized_bodies` for all synthesized sources. |
| `exported.synthesized_bodies` | integer | Exported building elements whose body is synthesized rather than decoded from saved graphics: every `BodySource` value except `saved_graphics_mesh` and the `none_*` withheld-body markers. This includes `partition_*` records (for example `partition_pipe_axis`), `native_*` bodies (for example `native_duct_line`, `native_spiral_run_treads`), `family_type_*` profiles (for example `family_type_i_section`), `family_extracted` bodies decoded from saved family extrusions and revolutions (`family_extrusions`, `family_revolution`), and any other non-saved, non-`none_*` source. `approximate_bodies` alone counts only `partition_*` and misses `native_*`, `family_type_*` and `family_extracted` bodies. |
| `exported.synthesized_bodies_by_kind` | object | The `synthesized_bodies` count by source family: `partition` (`partition_*`), `native` (`native_*`), `family_type` (`family_type_*`), `family_extracted` (`family_extrusions` and `family_revolution`), or `other` for any other non-saved, non-`none_*` source, mapped to the number of elements. This partitions `synthesized_bodies`, not `approximate_bodies`. Empty where `synthesized_bodies` is zero. |
| `exported.rebar_sets_without_layout_rule` | integer | `RvtRebarParameters` sets (one per reinforcing bar with derived properties) that omit `Layout Rule` because the bar's saved layout rule was absent or outside the measured `RebarLayoutRule` mapping (`0` Single, `1` Fixed Number, `2` Maximum Spacing, `3` Number With Spacing, `4` Minimum Clear Spacing). Such a bar also omits `Spacing`. The omitted property is not guessed. Zero on the measured samples. |
| `exported.bounding_box_spaces` | integer | Exported `IfcSpace`s whose body is their record's bounding box (`RvtElementRecordGeometry.SpaceOutlineSource` is `record_box`): a room whose outline was not read from its stored solid, or a family instance written as a space and drawn as its box. The body's plan area is the box's, not the space's (RE-313, [rooms](rooms.md)). Each is also in `exported.bounding_box_bodies`, except a family instance turned or tilted off the model's axes. |
| `exported.area_body_refusals` | object | Of the exported Areas that have no body, why, by reason, counted from each Area's `RvtElementRecordGeometry.AreaBodyRefusal` (RE-317): `levels_not_recovered`, `boundary_line_not_read` (a declared area boundary line was not read or cannot be placed on a Level, so no Area of the file is drawn), `no_boundary_lines`, `point_not_read`, `level_or_scheme_not_named`, `named_lines_not_in_scheme_and_level` (a line the Area's record names is not a declared line of its scheme on its Level that was read: its copies disagree (an Area drawn from the plan topology may name a line whose copies disagree only in place, #1434), it has no Level or scheme, or it is in a non-primary design option), `next_storey_not_proven` (the Area's Level and the one above are not both building stories, or another Level lies between or at them), `boundary_lines_not_readable` (a line of the group overlaps another, may be missing or has a copy that names another Level or scheme or lies at another height, or is in a non-primary design option; or its copies disagree only in place and the plan topology gave the Area no region, #1434; or a line that is not straight along an axis, or whose record box is wider than the line, lies where the Area's region does or is joined to a line that bounds it, RE-330), `point_in_no_single_region`, `named_lines_not_on_region`, `area_not_in_one_plan_topology`, `area_circuit_not_found`, `area_circuit_side_not_read`, `area_circuit_area_differs`, `area_arc_not_finite`, `area_point_outside_circuit` and `area_circuit_too_large` (Revit's plan topology gives the Area no region that passes its checks, and the lines' arrangement gives none either, RE-333; a topology that was read and failed a check of its own, `area_circuit_area_differs`, `area_arc_not_finite`, `area_point_outside_circuit` or `area_circuit_too_large`, also stops the lines' region from being drawn in its place) and `area_regions_disagree` (both give a region and they are not the same one: not the same net area, or not the same corners) and `two_areas_one_region` (another placed Area of the same scheme and Level has the same region, whether or not that one is drawn). Empty when every Area is drawn or the export has no geometry. |
| `exported.slab_shape_refusals` | object | Of the exported floors, roofs and ceilings whose corner vertices are shape-edited (`SlabShapeEditGStep`) and that keep their record's box, why, by reason, counted from each element's `RvtElementRecordGeometry.SlabShapeRefusal` (#1384, RE-336): `interior_edge_vertices_or_creases`, `corners_not_in_one_plane`, `first_three_corners_collinear`, `fewer_than_three_corner_vertices`, `shape_edit_dormant_or_unmarked`, `shape_edit_steps_disagree`, `shape_edit_fields_not_read`, `corner_vertex_not_finite`, `record_copies_disagree`, `record_copy_not_read`, `roof_or_ceiling_edit_not_drawn`, `plan_outline_not_read`, `plan_outline_in_pieces`, `corners_not_the_outline_vertices`, `plane_does_not_reproduce_record_box`. Empty when no such element is kept as its box. |
| `exported.saved_mesh_refusals` | object | Of the exported bodies that are still their record's box after the pass that draws a box from the mesh Revit saved for it (every element drawn as a record box, a beam's box or a turned box, on every release), of the rooms whose ceiling steps or slopes, or whose outline is approximate, that are still the straight block of their outline (RE-529), of the beams drawn along their location line whose saved mesh is not used when the pass runs (#2282), and of the railings written with no body in place of that box (`BodySource` `none_railing_record_box_withheld`, #1635), why that mesh was not used, by reason, counted from each element's `RvtElementRecordGeometry.SavedMeshRefusal` (#1645): `no_saved_graphics` (the scene holds no saved graphics for the element), `no_saved_mesh` (they decode to no surface and report nothing they could not read), `no_triangles`, `not_a_closed_solid` (a room whose outline is approximate), `open_mesh_does_not_cover_the_beam` (a beam along its line whose saved mesh is open and lacks part of an end or a side, or has another section), `sloped_beam_with_a_curved_face_cut_at_a_slant` (each release saves such a cut with other points), `beam_not_compared_with_its_mesh` (an upright beam, or a mesh with no length along it), `element_id_shared` (several entities carry the element's ElementId: a slab's pieces), `partial: ` and the decoder diagnostics that left the mesh partial (RE-224), their digits written as `#` and joined by `; ` (`multiple cylinder trim loops unsupported`, `shared curved edge leaves adjacent plane`, `instance target restrictions are unsupported`), or `not_a_candidate: ` and why the pass did not look at the element's saved graphics: `whole_drawn_by_its_parts` (a stair or curtain wall whose parts draw it), `no_location`, `no_element_id`, `room_mesh_not_measured` (a room, area or MEP space of Revit 2015 to 2022) or `class_not_in_scope` (a caller asked for the doors and windows only), or `not_offered: ` and why no pass ran: `release_outside_2015_to_2027` (the release's saved graphics are not read, Revit 2008 to 2014; until 0.30.0 `release_outside_2023_to_2027`), `release_not_read` (the file's release could not be read), `saved_meshes_off` (the caller turned the pass off) or `pass_failed` (the pass stopped on an error, which the export notes name). So every element drawn as a record box, a beam's box, a turned box or an oriented box (`partition_family_instance_oriented_box`, a curtain mullion's or panel's, RE-106) that stays one has a reason, whatever the release. A roof that its "Export to IFC As" value writes as another entity than `IfcRoof` (the BIM4LCA timber office's 8 roofs, as `IfcSlab`) carries `RvtElementRecordGeometry.RedirectedRoof` (true), and is a roof for the choice of its body: the pass replaces its sketch outline with its saved mesh as it does a roof's written as `IfcRoof` (#1713). |
| `exported.wall_base_refusals` | object | Of the exported walls whose base join names a floor, roof or ceiling with shape-edited corners and that keep their base, why, by reason, counted from each wall's `RvtElementRecordGeometry.BaseCoverRefusal` (#1384, RE-336, RE-349): `slab_shape_not_read`, `wall_not_one_plain_extrusion`, `named_element_body_not_read`, `partly_covered_plan_not_read` (an element covers the wall in part and the covered part is not read: the wall is not made of convex pieces, a hole or opening of the element lies over it, the covered pieces overlap one another, nothing is inside, or there are more than 32 pieces), `base_cut_solid_not_made` (the cut resolved and its solid cannot be made: a piece of the wall's plan does not break into convex pieces, a part rises nowhere above the cut, or the sloped top crosses a piece), `no_element_covers_the_wall_plan`, `several_elements_cover_the_wall`, `top_crosses_the_wall_base_or_top`, `top_at_or_below_the_wall_base`, `top_at_or_above_the_wall_top`. A wall that names only unedited elements and is not cut carries none. |
| `exported.wall_end_refusals` | object | Of the exported walls with an edited elevation profile that stop short of the walls their record joins at an end and keep an end the rule would have read, why, by reason, counted from each wall's `RvtElementRecordGeometry.BodyEndRefusal` (#1396, RE-337; #1410, RE-348): `joined_wall_not_read` (a wall the record lists is not read. That covers four cases: a wall drawn as any other solid rather than as its plan's prism or as RE-320's stepped body, such as a tapered wall, a layered joint, a saved mesh, or a base or top cut that is not RE-320's; a wall whose base join names elements; a wall whose ElementId more than one entity holds; and a joined element that is not exported as a wall), `joined_wall_top_not_read` (a wall the record lists stands at a height the end is read over but its top is not known there: a floor cut it whole and its own top is not recorded, or no piece of its stepped top stands over the end below its own top), `joined_wall_does_not_meet_the_end` (a wall the record lists is not a perpendicular wall that spans the end's width at its face, the end's line does not end inside it, or the end would pass its far face), `joined_walls_do_not_reach_the_wall_height` (the walls the record lists do not stand over the whole of the wall's height), `joined_wall_face_inside_the_wall` (a joined wall's face is inside the end the record's box gives by more than the joined wall is thick; a face less deep inside pulls the end in over that stretch of height, #1474), `joined_wall_faces_overhang_the_lower_end` (the end would reach further at a greater height than below it), `base_solid_not_made_over_the_extended_plan` (the cut of the wall's base resolves over the longer plan and its solid cannot be made), `base_not_cut_over_the_extended_plan` (the wall's base join names elements and none covers any of the longer plan, so none cuts the base over it either, as before it; no measured file has an instance since RE-349), `base_cut_lost_on_extended_plan` (the cut of the wall's base resolves on the plan its record gives and would not on the longer plan) `wall_stands_in_the_added_end` (a wall the rule reads and the record does not join stands in the stretch the end would be drawn over, so the added end would lie inside it) and `unread_wall_stands_in_the_added_end` (the same for a wall the rule does not read, of the kinds `joined_wall_not_read` lists, found by the plan its drawn body covers and the heights it stands between; one whose body cannot be bounded, a representation map's or one no mesh is made of, is taken to stand there, #1583, RE-337 section 7). Measured on the BIM4LCA office (Measure 42101944733, `006f5f98`), before #2029: `joined_wall_face_inside_the_wall` on 2 walls at building permit (2056705 and 2056770, whose bodies Revit cuts back above 182.087 ft and which this rule then only added to) and none as built, and on the 111 exports of Measure 42567326561 (`83417fde`, RE-337 section 6) no wall carried another reason. #2029 cuts such an end back. Its scored run on the three files it changed (Measure 43665221220, `26b45a56`; the unfiltered 43663221437 changed no other export) has those 2 ends drawn, `joined_wall_face_inside_the_wall` on no wall, and the 5 walls on each timber office file that it had refused carrying `joined_wall_faces_overhang_the_lower_end` instead. The other reasons have no measured instance, `unread_wall_stands_in_the_added_end` among them, so nothing has exercised them against a Revit export. A wall carries one of these reasons only where the faces of the joined walls read before the refusal show its end short of or past them, since a refusal on a wall that already has Revit's end says the rule failed where nothing needed doing; any other end the rule could not read is counted in `exported.wall_end_reads_unmarked` and the wall carries nothing. A wall whose end is drawn carries `BodyEndSource` `wall_end_stepped_to_joined_walls` and `EndCoverElementId` (the least ElementId of the walls it follows where the end moves): at each height the end is the face of the first wall of `JoinEndGStep.m_realJoined` that stands there, and the wall is its plan to its top and a column from the base for each distance the end reaches beyond the next. A wall with one end drawn and the other kept carries `BodyEndSource` and `BodyEndRefusal` both; a wall with no join trim, or that is not profile-edited, or whose record lists no wall at an end, carries neither. `JoinTrimStart` and `JoinTrimEnd` stay the record's once `BodyEndSource` is set: the body's end is then the walls' faces, not the box's end less the trim. These markers are in `RvtElementRecordGeometry`, which `decoded.parameter_value_count` does not count (it counts the `Pset_` sets). |
| `exported.wall_end_sources` | object | Of the exported walls, how many have an end drawn to the walls their record joins there, by each wall's `RvtElementRecordGeometry.BodyEndSource` (RE-348): `wall_end_stepped_to_joined_walls`. A wall whose end is kept is not counted here but in `exported.wall_end_refusals`. |
| `exported.wall_top_stubs_cut` | object | Of the exported walls cut whole at the floor, roof or footing that covers all of their plan but a stub, how many, by where the stub lies, counted from each wall's `RvtElementRecordGeometry.TopCoverStub` (RE-375, #1067): `inside_another_wall`. What a floor leaves of such a wall is under 0.05 ft² and wholly inside the plans of other walls, and Revit cuts it with the rest of the wall, as it does the one wall measured (3004978 of the BIM4LCA office as built); the rule rests on that wall. Empty when no wall is. |
| `exported.wall_profile_top_sources` | object | Of the exported walls whose edited elevation profile closes below the top of their record box, how many have their top taken at the profile's highest point, counted from each wall's `RvtElementRecordGeometry.ProfileTopSource` (RE-378, #1600): `wall_top_at_profile_top`. Revit's body ends at that point and the wall's `Height` quantity is the profile's, where rvt-rs's openings (RE-151) are cut from the profile's own bounding rectangle and left the strip up to the box solid. The wall's record names nothing joined to or cutting it, its profile spans the whole of it within a thousandth of a foot and starts at its base; a wall of which any of this is not known keeps the box's top, uncounted. The rule rests on the one wall measured (1387731 of the BIM4LCA office's terrain files). Empty when no wall does. |
| `exported.wall_profile_cuts` | object | Of the exported walls whose edited elevation profile cuts the wall, how many have a cut made in the wall's body (the regions RE-151 reads that no pocket of the profile equals, as a boolean difference) and the openings Revit's export writes for the profile written beside it, the pockets of the profile against its convex hull, by the `RvtElementRecordGeometry.ProfileCutSource` property of each (#1607, RE-380): `wall_profile_cut_in_body`. A wall whose every region a pocket equals has no cut (its body is its box and its pockets are its openings), and a wall whose regions cannot be cut is voided by them, as before; neither is counted. Empty when no wall has a cut. |
| `exported.wall_base_sources` | object | Of the exported walls, how many have their base cut at an element their base join names, by each wall's `RvtElementRecordGeometry.BodyBaseSource` (RE-336, RE-349): `wall_base_sloped_at_covering_floor`, `wall_base_cut_at_covering_floor`, and `wall_base_sloped_at_floor_covering_in_part` and `wall_base_cut_at_floor_covering_in_part` for a base cut over the part of the wall's plan the element covers. |
| `exported.wall_end_reads_unmarked` | object | The ends of exported walls with an edited elevation profile whose record joins walls there and that the end rule did not read, by why, where the faces of the joined walls read do not show the end short of or past them (RE-348): the wall carries no marker, so the reason is counted here alone. The reasons are those of `exported.wall_end_refusals` that no face evidence backs, and `end_join_curve_not_at_the_box_end` (the record trimmed an end, or lists walls at a curve end, and no end of the location curve lies at the end of the record box, so the walls cannot be placed) and `end_join_list_not_read` (the record trimmed an end and gives no list of the walls joined there: no `JoinEndGStep` for it, several, or an entry that is not an ElementId), which are never marked. An end whose list is empty is not read and is not counted. The decisions log (`--export-decisions`) holds only the refusals a wall carries, so it does not include these. |
| `exported.wall_ends_order_dependent` | integer | The ends drawn by the rule of `exported.wall_end_sources` that depend on the order of the walls the record lists: at some height two of them stand with faces that differ (`RvtElementRecordGeometry.EndOrderDependent` of each wall, RE-348). The rest would be drawn the same in any order, so only these test the order rule. |
| `exported.wall_profile_sources` | object | Of the exported walls with an edited elevation profile that go on past it, how many have the profile's cut-out carried on to the wall's end, by each wall's `RvtElementRecordGeometry.ProfileStubSource` (RE-358): `wall_profile_<what>_past_<where>`, where `<what>` is `sloped` (the profile's last line carried along its own slope), `level` (the cut-out of a notch, its interior line carried straight out) or `sloped_and_level` for a wall with both, and `<where>` is `the_low_end`, `the_high_end` or `both_ends` of the profile along its own axis. A wall that goes on past its profile where no opening reaches that end, or where the cut-out stays outside the wall across the stretch, is not changed and not counted. A wall carried at one end and refused at the other is counted here and in `exported.wall_profile_refusals`. |
| `exported.wall_profile_refusals` | object | Of the exported walls with an edited elevation profile that go on past it and keep, past it, what the profile's opening gives them at an end, why, by each wall's `RvtElementRecordGeometry.ProfileStubRefusal` (RE-358), the first reason of the wall only: `profile_cut_not_read_at_the_wall_end` (the opening does not reach the end of the profile with one vertical edge whose ends each have a neighbour), `profile_level_cut_between_two_lines` and `profile_level_cut_spans_the_wall` (a level cut-out whose two lines are both interior to the wall's height, or both on its top or base), `profile_stub_longer_than_the_wall_is_thick` (a heuristic: the stretch is half the wall's thickness on 11 of the 12 walls RE-383 measured, and no wall has one longer than it is thick) and `profile_slope_leaves_the_cut` (the slope would carry the line to the wall's base or across the rectangle's edge before the wall's end). |
| `exported.wall_profile_height_checks` | object | A measurement of RE-358 that nothing is carried or kept by: the ends of exported walls with an edited elevation profile that go on past it, by `<carried\|kept>_sloped_<low\|high>_<rising\|falling\|level>_<equal\|below\|above>` for a sloped end (whether the end was carried, which end of the profile, whether the line rises or falls towards the wall's end, and how the line's height there stands against the top of the wall's record box: equal within 0.001 ft, the box above it, the box below it) and `carried_level_<low\|high>` for a level cut-out carried. The box holds the wall's highest point, so a line that rises towards the end it is carried to should stand `equal`; one that falls says nothing of the stretch. |
| `exported.port_joins_left_out` | object | The joins between two connectors that the export leaves out because a connector of either end is named with two partners that the two sides' lists do not settle (RE-371, [#1524](https://github.com/DrunkOnJava/rvt-rs/issues/1524)), by reason: `connector_named_with_conflicting_partners`. A duct's, pipe's or fitting's connector has one physical partner, so where the lists of the elements at the two ends name two for one connector one of them is not real (on the MEP samples of Revit 2015 and 2019, five chains of three joins, each with one join that the 2024 save does not have). The partner both sides name is kept where there is exactly one; otherwise none is, and a join is written only where each of its ends keeps the other. Empty where no connector is named with two. |
| `exported.resolved_outline_spaces` | integer | Exported rooms whose outline was read from the faces their stored solid lists, up to the solid's own end, where the walk of RE-101 did not close them (`RvtElementRecordGeometry.SpaceOutlineSource` is `stored_solid_faces`, RE-316, [rooms](rooms.md)). Equal to Revit's area on every such room measured, but bounded by the solid's list of objects and a gap of 1,024 bytes, so a closed loop of another element's faces inside the room's box would be read as the room's. |
| `exported.approximate_outline_spaces` | integer | Exported rooms whose resolved outline is the boundary of a region, a column that overlaps a wall having been taken off it or an end of one wall edge lying on another, or falls up to 0.02 ft short of their record box on a side (`SpaceOutlineSource` is `stored_solid_approximate`, RE-316, [rooms](rooms.md)). The area is approximate: up to 0.68% under Revit's floor area where Revit's export does not take that column off the room, and equal to it on 10 of the 15 BIM4LCA office room scores. |
| `exported.edge_outline_spaces` | integer | Exported rooms whose outline was read from the edges of their stored solid, where neither the walk of RE-101 nor the span of RE-316 reads one (`SpaceOutlineSource` is `stored_solid_edges`, #90, RE-374, [rooms](rooms.md)): the outline of the solid's floor, each edge drawn as the wall it meets. Read only on Revit 2024, and only where every face of the solid is vertical or horizontal, every edge's two planes give it the same ends, and the solid holds no point between its floor and 4 ft above it but on a vertical edge, so that up to that height the room is a prism of its floor. Revit's own area of Snowdon Towers' room 2181757 is the solid's section 4 ft above its floor, not its floor (RE-374), which is why a solid that is not such a prism is refused. |
| `exported.space_kinds` | object | The exported `IfcSpace`s by what they are, counted from each one's `RvtElementRecordGeometry.SpaceKind` (#1437, [rooms](rooms.md)): `room`, `area`, `mep_space` (a Revit Space) or `family_instance` (any other element, a family instance or a mass in the files measured, that its "Export to IFC As" writes as a space), from the Revit class of the record the space was read from, not from where its outline came from. With `exported.spaces_without_kind` it adds up to `exported.by_ifc_type.IFCSPACE`. Empty when the export has no space. |
| `exported.spaces_without_kind` | integer | The exported `IfcSpace`s that carry no `SpaceKind` (#1437): a space whose property set is not `RvtElementRecordGeometry` (in principle a wall or floor read through the schema walker, whose properties are in `RvtWallGeometry` or `RvtFloorGeometry`, with an "Export to IFC As" that names `IfcSpace`), which the export leaves without the property rather than guess. Zero on every model measured, and `rvt-ifc` says so in its summary when it is not. |
| `exported.wall_cut_openings_left_out` | object | The steps of the walls' native records that name a rectangular wall opening, a fire hose cabinet, a door or window in a second wall, a curtain wall or a wall embedded in a wall and write no opening for it, by reason (RE-321, RE-338, RE-572, RE-613), on Revit 2015 to 2027 (RE-456). A wall's record lists the elements that cut it; the step is written as an `IfcOpeningElement` that nothing fills where its box is proven, and counted here where it is not: `rectangular_opening_not_read` and `rectangular_opening_not_in_wall` (the opening's saved rectangle is missing or does not lie in its wall's plane; on Revit 2015 to 2018 the rectangle is saved only in the wall's face and is placed on the wall's location line, so it is counted where that line is not one level line, RE-456), `cabinet_cut_solid_not_read` and `cabinet_not_reaching_wall`, `door_cut_flag_not_read`, `door_opening_box_not_read` (the door or window has no own opening box of a read cut loop or solid), `door_wall_axis_not_read`, `door_second_wall_parallel_to_door_wall` (the second wall runs along the door's and the door's local Y runs along them too: Revit cuts such an opening ten feet across, centred on the face of the door's own opening on the side its Y points away from, RE-471, and with the Y along the walls that side is not known), `door_second_wall_spans_other_heights_than_door_wall` (a second wall along the door's whose base or top is not the door's own wall's, where the step doesn't say that it takes something out of the wall, `m_bCutSomething` 0: of the openings within their wall's height Revit's export writes those in walls of the door's wall's heights and not the one in a wall of other heights; it also writes most, not all, of the openings that stand above or below a wall of other heights, and nothing read tells which, RE-471) and `door_opening_not_in_second_wall`, `curtain_wall_box_not_read`, `curtain_wall_parts_not_read` and `curtain_wall_line_not_read` (its opening reaches as far as its line or as its panels and mullions, RE-554, and none of its parts has a body, or its location line is not one level line), `curtain_wall_outline_not_a_rectangle` (its own record joins it to a roof, cuts something out of it or holds an edited outline, and Revit's opening follows the outline it has), `embedded_wall_box_not_read`, `embedded_wall_line_not_read`, `embedded_wall_outline_not_a_rectangle` and `embedded_wall_joined_to_another_wall` (a wall embedded in a wall has no own record box, its location line is not one level line, its own outline is not a rectangle, as Revit's opening follows that outline, or it's in a join without the host, which moves an end off the line: a plain wall so embedded cuts an opening across its host and half a foot beyond each face, along the embedded wall's location line and up its box, as Revit 2020's and 2024's exports write it, RE-613; the embedded wall's own cutouts do not shorten it), `curtain_wall_in_a_wall_drawn_from_its_mesh` (another curtain wall of the same wall is left out, and a wall of one layer with nothing written in it is drawn from its saved mesh, which has every cut, on Revit 2023 to 2027), `opening_extent_not_positive`, and `wall_body_not_an_axis_aligned_prism` (the wall the step is in is not drawn as a prism along the model's axes: curved, turned, stepped otherwise than RE-320's, of several pieces, or one whose ElementId an earlier element holds, so no opening is written in it, but a curtain wall's own where the wall is only turned (RE-554); each step a framed wall would write or count is counted, a door's step that is the door's own opening excepted), `shadow_cutout_step_not_read` (a `WallShadowCutoutGStep` whose other wall holds no step of that cutter that its `m_ggId` names; none of the 124 on the BIM4LCA office, `rac_advanced` and Snowdon Towers Architectural is one, since RE-398 reads a shadow as the step it mirrors and counts it under that step's own reason) `window_cut_flag_not_set` (a window's step with `m_bCutSomething` 0 in a wall other than the one it stands in: Revit writes most of those openings, and all of them lie above or below the wall), `door_or_window_in_a_wall_drawn_from_its_mesh` (nothing but doors and windows of other walls cuts it, and a wall of one layer is then drawn from its saved mesh, which has every cut, on Revit 2023 to 2027), `cabinet_cut_flag_not_set` (a cabinet's step whose `m_bCutSomething` is not 1, the only value measured), `opening_outside_wall_height` (a cabinet's or door's box rises more than 0.05 ft above its wall's top or falls below its base, or, where a door's or window's step says that it takes something out of the wall, lies wholly above or below it) and `cutter_named_again_in_wall` (a wall's record names one cutter in two steps: its opening is written once, at the first). `cabinet_cut_solid_not_read` includes a symbol that cuts several solids whose boxes do not touch. A counted step is not a statement that Revit's export has no opening for it: it writes one for most of them. Empty when every step is written or the export has no geometry. |
| `confidence.level` | string | `scaffold`, `typed_no_geometry`, `geometry`, `diagnostic_partial`, or `proxy_only`. |
| `confidence.score` | number | Heuristic 0..1 readiness score for UI sorting and dashboards. Its element terms (elements, typed elements, geometry) are scaled by the exported share when `unexported_element_records` is non-zero. |
| `confidence.unexported_element_records` | integer | Element records of a recovered category (walls, doors, windows, columns, floors, rooms and the RE-33 product categories) the partition scan found but could not export because no ElementId is attributable (RE-30): they sit in records of ElementIds the element table does not declare. On the one model compared with Revit's export of the same save they were elements deleted since the file's last Save As, which a file saved in place keeps (#1838); if nothing was deleted the model is likely incomplete. Non-zero means the model may be incomplete. Zero is not a completeness claim. |

## Storey provenance

`storey_count` / `storey_names` / `storey_elevations_feet` describe storeys
whose elevation the file gives. A file where no Level's elevation is read
(family files, and projects of releases whose Level records are not read)
has no storeys: `storey_count` is 0 and its elements are contained in the
`IfcBuilding`. Level-like strings alone are not written as storeys. Until
0.4.0 they were, at elevation 0, and on a Revit 2026 house none of the three
(`Ground floor`, `Level 1`, `Roof`) was one of its Levels (RE-124).

- **Measured elevations.** Base elevations were recovered — from 2023 ArcWall
  trailers, or on Revit 2024 from the partition element-record bounding boxes
  (#213) — so `storey_elevations_feet` carries distinct values and
  `storey_bound_elements` counts the elements that matched one. Storeys whose
  elevation was measured but whose name was not are labelled
  `Elevation N ft`; a Level name is applied only when there is exactly one
  recovered name per measured elevation, because any other pairing would be a
  guess about which Level sits where. The unpaired names remain visible in
  `decoded.production_class_counts.Level`, and a warning states how many were
  left unplaced.

A third recovery sits in front of both and is the only one the file *states*
rather than infers. On Revit 2024 a partition element record's counted
reference list names the `Level` that hosts the element, and when it names
exactly one recovered Level the element is contained in that Level's storey
(#219, RE-27). Such an element carries `LevelBindResolved = true`,
`LevelElementId`, and `LevelBindSource =
partition_element_record_reference_list`. A record that names no Level, or two
— a column and a wall each carry a base *and* a top constraint, with nothing
in the bytes saying which slot is which — resolves to nothing and keeps the
elevation join.

Every element that reached a storey says how, in `StoreyBindSource`:

| value | join |
|---|---|
| `record_level_reference` | the Level ElementId the record names (#219) |
| `record_base_elevation` | the record's base face equals a storey elevation (#213) |
| `record_top_elevation` | the record's top face equals one — plates hang below their level (#212) |

The property's *absence* is the honest unbound state. An unbound element is
contained in the `IfcBuilding`, which says "in this building, storey unknown";
it is never written into the first storey, because that would state a
containment nothing measured.

Where the storeys' names come from Level records, a line of `warnings` counts
the exported elements by how they reached their storey: through the Level
ElementId, through a measured elevation match (either face), in a storey with
no `StoreyBindSource`, and in no storey. A part of an aggregate, such as a
curtain wall's panel, is placed through its whole and is not counted. Where the Level ElementId placed every element, the line says "all
N element(s)"; a join that placed none is not named.

`LevelBindResolved` still stays `false` for every element whose storey came
from an elevation match, and for the typed `Floor` / `Room` `m_level_id` join,
which remains unrecovered (#86 / RE-20).

## Geometry placement

`exported.building_elements_with_geometry` counts elements that carry a body.
Where that body sits is fixed by one rule: **the element translation is carried
exactly once**, by the element's own `IfcLocalPlacement`. The swept solid's
`Position` is the project-level identity placement, and the profile is authored
in the element-local frame.

That matters to anyone comparing a diagnostics count against what a viewer
draws. Until #232 the writer put the element's own `IfcAxis2Placement3D` in
both slots, so a consumer that composes `ObjectPlacement × Position` — which
IFC4 requires — placed every element at twice its translation, while viewers
that ignore `Position` drew it correctly. Two tools could therefore disagree
about the same file with neither of them wrong about what it read. A geometry
count that looks right is not evidence that the geometry is where it belongs;
compose the two and check, as `tools/ci/ifc_schema_arity.py` now does on every
export.

## Example

```json
{
  "schema_version": 1,
  "mode": "default",
  "input": {
    "revit_version": 2024,
    "build": "20230308_1635(x64)",
    "original_path": "model.rvt",
    "project_name": "Sample",
    "stream_count": 24,
    "has_basic_file_info": true,
    "has_part_atom": true,
    "has_formats_latest": true,
    "has_global_latest": true,
    "release_support": {
      "status": "partial",
      "capability": "typed-project-elements"
    }
  },
  "decoded": {
    "production_walker_elements": 0,
    "diagnostic_proxy_candidates": 9,
    "arcwall_records": 0,
    "class_counts": {
      "HostObjAttr": 9
    },
    "parameter_value_count": 0,
    "mean_element_confidence": null,
    "elements_below_min_confidence": 0,
    "min_element_confidence": 0.55,
    "recovered_unit_identifiers": [
      "autodesk.unit.unit:millimeters-1.0.1"
    ],
    "unknown_unit_identifiers": []
  },
  "exported": {
    "total_entities": 1,
    "building_elements": 0,
    "building_elements_with_geometry": 0,
    "by_ifc_type": {},
    "classification_count": 0,
    "unit_assignment_count": 1,
    "material_count": 0,
    "storey_count": 0,
    "storey_names": [],
    "storey_elevations_feet": [],
    "storey_bound_elements": 0,
    "material_names_sample": []
  },
  "skipped": [
    {
      "reason": "low_confidence_schema_scan_candidate",
      "count": 9,
      "classes": {
        "HostObjAttr": 9
      },
      "sample_names": ["HostObjAttr-12345"]
    }
  ],
  "unsupported_features": ["real_file_element_geometry"],
  "warnings": ["No building elements were exported; output is scaffold-only."],
  "confidence": {
    "level": "scaffold",
    "score": 0.35,
    "has_project_metadata": true,
    "has_typed_elements": false,
    "has_geometry": false,
    "has_diagnostic_proxies": false,
    "warning_count": 1,
    "unexported_element_records": 0
  },
  "source_coverage": {
    "status": "unset",
    "notes": "Export source-coverage fractions are unset: no trustworthy denominator was available; fields stay null."
  }
}
```

Important `source_coverage` fields:

| Field | Meaning when measured |
|---|---|
| `decoded_element_fraction` | `production_walker_elements /` the distinct ElementIds `Global/ElemTable` declares, when walker ≤ that count. (Before 2026-09-22 the denominator was the header's `element_count`, which is a per-release constant, not a count.) |
| `exported_element_fraction` | `building_elements / production_walker_elements` |
| `geometry_element_fraction` | `building_elements_with_geometry / building_elements` |

These are inspection ratios from counts already in the sidecar — not a claim that the file was fully converted.
