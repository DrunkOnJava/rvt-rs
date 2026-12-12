# Contribution Map

This map points contributors to work that helps rvt-rs become useful to BIM and
AEC users without overstating current capability.

## Best First Contributions

| Area | Good work | Start here |
|---|---|---|
| Documentation | Clarify support boundaries, add screenshots, improve non-technical wording | [`docs/status.md`](status.md), [`README.md`](../README.md) |
| Corpus | Submit redistributable files and expected counts | [`docs/corpus.md`](corpus.md), [`docs/corpus-intake.md`](corpus-intake.md), corpus issue form |
| Decoder research | Add a byte probe and evidence table for one class or partition pattern | decoder issue form, [`docs/format-reconnaissance.md`](format-reconnaissance.md) |
| Tests | Add fixture assertions that prevent false-positive decode claims | `tests/project_corpus_smoke.rs`, `tests/walker_to_ifc_integration.rs` |
| Viewer UX | Make unsupported-file states clearer and accessible | `viewer/`, [`docs/viewer-privacy-posture.md`](viewer-privacy-posture.md) |

## Open Remainders (as of 2026-12-09)

The issue tracker is the source of truth; this is its state today, by
milestone, with each issue's own title. Pick one rather than re-opening a
solved carrier: the reports under `reports/element-framing/` say what each
negative result ruled out, and [`ROADMAP.md`](../ROADMAP.md) says what each
milestone is for.

### 0.30.0: IFC geometry and element data

| Issue | Remainder |
|---|---|
| [#2339](https://github.com/DrunkOnJava/rvt-rs/issues/2339) | System family names in files saved outside ENU and PTB: rvt-rs writes the English family where Revit's export gives another |
| [#2331](https://github.com/DrunkOnJava/rvt-rs/issues/2331) | Views reader: which fields move out of research into the stable API (#2289's stable-field list) |
| [#2330](https://github.com/DrunkOnJava/rvt-rs/issues/2330) | symbol_graphics: 43 faces left untessellated and 8 HermiteSurf faces, from #2324's comparison with rvt-prt |
| [#2311](https://github.com/DrunkOnJava/rvt-rs/issues/2311) | Stairs holding a sketched run get no stair type, where Revit's exporter names some from the run's path |
| [#2308](https://github.com/DrunkOnJava/rvt-rs/issues/2308) | Measure: a family's host refused one side's download (HTTP 403), leaving the only 2014 file unmeasured at the head |
| [#2299](https://github.com/DrunkOnJava/rvt-rs/issues/2299) | Type objects: 44 elements on the BIM4LCA concrete housing have a type GlobalId other than Revit's; one type is written once per ladder |
| [#2290](https://github.com/DrunkOnJava/rvt-rs/issues/2290) | Linked models: follow a host's links and write one IFC with each link placed |
| [#2282](https://github.com/DrunkOnJava/rvt-rs/issues/2282) | A beam along its line whose saved graphics are refused keeps its rectangle and says nothing |
| [#2281](https://github.com/DrunkOnJava/rvt-rs/issues/2281) | IFC class: Structural Foundations family instances are written as IfcFooting where Revit's exports write IfcSlab BASESLAB, and wall foundations lack STRIP_FOOTING |
| [#2257](https://github.com/DrunkOnJava/rvt-rs/issues/2257) | Two public MEP curtain panel bodies have self-crossing Saved planar caps |
| [#2218](https://github.com/DrunkOnJava/rvt-rs/issues/2218) | Georeferencing: read a model's site location and shared coordinates, and write them as Revit's export does |
| [#2213](https://github.com/DrunkOnJava/rvt-rs/issues/2213) | Triangulated bodies: 19,824 use an edge twice the same way, and 8,492 are open within the census's 1e-5 |
| [#2168](https://github.com/DrunkOnJava/rvt-rs/issues/2168) | Blends: 6 whose corners miss the saved mesh, 15 with another volume and 10 with no volume to compare (RE-490 follow-up) |
| [#2158](https://github.com/DrunkOnJava/rvt-rs/issues/2158) | Bug: Revit 2024: beams drawn along their axis get section 0.2 × 8.3 m (the record box height) whatever their type |
| [#2112](https://github.com/DrunkOnJava/rvt-rs/issues/2112) | glTF: an element with a glass part is drawn in one alpha, as which part of a saved mesh is the glass is not read (#2109) |
| [#2111](https://github.com/DrunkOnJava/rvt-rs/issues/2111) | Saved meshes: with the shared points between two cylinders (#2107), 45 of 62 moved bodies fit Revit's export worse on Snowdon Towers Architectural, and one toilet on RE1 |
| [#2110](https://github.com/DrunkOnJava/rvt-rs/issues/2110) | Revit 2027: stair and flight types are written NOTDEFINED where Revit's export writes USERDEFINED (CHL, one export) |
| [#2104](https://github.com/DrunkOnJava/rvt-rs/issues/2104) | Saved-graphics bodies part by up to 0.0024 ft where two curved faces share an edge, and at one ruled face |
| [#2096](https://github.com/DrunkOnJava/rvt-rs/issues/2096) | Columns turned off the model's axes are drawn unturned: at their section's size, or too big where only the record box is known (read from the code, unmeasured) |
| [#2085](https://github.com/DrunkOnJava/rvt-rs/issues/2085) | Family instances that stay boxes: expose symbol geometry and instance placement |
| [#2082](https://github.com/DrunkOnJava/rvt-rs/issues/2082) | Report: Revit 2024 MEP model, 2,120 bodies stay record boxes (GHermiteSpline profiles, edge sample mismatches, no saved mesh) |
| [#1987](https://github.com/DrunkOnJava/rvt-rs/issues/1987) | Opening Reference, sloped floor PitchAngle and door FireRating write values Revit leaves out on the BIM4LCA housing (RE-381, RE-384, RE-354) |
| [#1977](https://github.com/DrunkOnJava/rvt-rs/issues/1977) | Multistory stairs: Revit writes the stair once per storey (a ":2" copy with its flights, stringers, landing and railings), rvt-rs writes it once |
| [#1973](https://github.com/DrunkOnJava/rvt-rs/issues/1973) | View graphic overrides: the classes are in the file's schema, no instance is located, and Revit's IFC export gives no oracle |
| [#1962](https://github.com/DrunkOnJava/rvt-rs/issues/1962) | Saved parameters: built-in parameters' names and a family's built-in slots (#35 follow-up, RE-207) |
| [#1870](https://github.com/DrunkOnJava/rvt-rs/issues/1870) | BIM4LCA office: wall 1348326's GLB layers start 0.49 ft from Revit's end, held there by a short-edge corner |
| [#1864](https://github.com/DrunkOnJava/rvt-rs/issues/1864) | Autodesk samples, 2025 against 2026 saves: 6 bodies, 1 profile and 12 level binds differ with no known cause |
| [#1856](https://github.com/DrunkOnJava/rvt-rs/issues/1856) | Stair runs drawn from their sketch keep it where Revit's saved mesh exists: same box, 2.55% more volume on rac_advanced 2024 |
| [#1842](https://github.com/DrunkOnJava/rvt-rs/issues/1842) | Revit 2027 structural model: 104 columns, beams, slabs, flights and footings on no storey (#1829) |
| [#1839](https://github.com/DrunkOnJava/rvt-rs/issues/1839) | Beams run to the ends of their location line, where Revit's export cuts them back at the columns they frame into (#1829) |
| [#1829](https://github.com/DrunkOnJava/rvt-rs/issues/1829) | Report: Revit 2027 structural model (CHL), compared element by element with Revit's IFC4 export and run through a clash engine |
| [#1824](https://github.com/DrunkOnJava/rvt-rs/issues/1824) | Revit 2015 to 2023 exports read every wall record twice for its top join, and GStyleElem twice for category materials |
| [#1814](https://github.com/DrunkOnJava/rvt-rs/issues/1814) | Concrete housing at permit: wall ends 1.28 to 1.38 ft short where the box's join trim meets a partner whose join decides no reach; an end whose join step names an omitted target stops flat at the partner's near face (RE-488), and the issue's own six ends stay open |
| [#1798](https://github.com/DrunkOnJava/rvt-rs/issues/1798) | Mullion NetSurfaceArea: 120 mullions of the concrete office and 127 of the timber office, as built, are still without a value after RE-441 |
| [#1712](https://github.com/DrunkOnJava/rvt-rs/issues/1712) | volume_readings: a round bar cut at a slant has elliptical end faces, which the shell reading leaves as another reason |
| [#1706](https://github.com/DrunkOnJava/rvt-rs/issues/1706) | Snowdon Towers Architectural: roofs 1916596 and 964559 stay level blocks (a plane edge across a curved face that is not isoparametric; a cylinder face with several trim loops) |
| [#1698](https://github.com/DrunkOnJava/rvt-rs/issues/1698) | Beams: a body that is not Revit's solid (the concrete housing's 20 of 22 beams and the timber housing's 10 of 41; the office's 8 hollow tubes are Revit's since RE-470) |
| [#1635](https://github.com/DrunkOnJava/rvt-rs/issues/1635) | Railings are written as record boxes, about a thousand times Revit's volume, and now sit inside their stairs |
| [#1589](https://github.com/DrunkOnJava/rvt-rs/issues/1589) | research(rooms): read the height a room's area is taken at, so stepped rooms get their section's outline (follow-up of #90, RE-374) |
| [#1495](https://github.com/DrunkOnJava/rvt-rs/issues/1495) | Snowdon wall 1996083 ends 1.03 ft short of Revit's export, and nothing marks it |
| [#1478](https://github.com/DrunkOnJava/rvt-rs/issues/1478) | Walls under a read roof: cut along its sloped underside, as Revit does (RE-351 follow-up) |
| [#1474](https://github.com/DrunkOnJava/rvt-rs/issues/1474) | Walls 2056705 and 2056770: Revit cuts their ends back above 182.087 ft and steps them, and neither office file draws that |
| [#1427](https://github.com/DrunkOnJava/rvt-rs/issues/1427) | Semantic check: recalibrate on real pull requests, and settle fails that noise can cross (#1334 follow-up) |
| [#1261](https://github.com/DrunkOnJava/rvt-rs/issues/1261) | Revit 2018 and 2021 projects decode with no rooms (Revit's IFC has 73 and 8) |
| [#1247](https://github.com/DrunkOnJava/rvt-rs/issues/1247) | v0.12.0 vs v0.6.1: some meshes export as bounding boxes; some doors as IfcOpeningElement |
| [#1197](https://github.com/DrunkOnJava/rvt-rs/issues/1197) | Help wanted: outputs only Revit can produce (a DWG export for the second witness edge, API fixtures for extensible storage) |
| [#1195](https://github.com/DrunkOnJava/rvt-rs/issues/1195) | Viewer: show real decode progress, and say clearly when a model is too large for the browser |
| [#1194](https://github.com/DrunkOnJava/rvt-rs/issues/1194) | Geometry remainders on Revit 2024 and 2025: wall corner ends, monolithic landing undersides, column sections |
| [#1165](https://github.com/DrunkOnJava/rvt-rs/issues/1165) | Unfilled openings Revit's export writes and rvt-rs does not: a door's further cuts, curtain-wall cuts and fire hose cabinets (591 values on the office) |
| [#1117](https://github.com/DrunkOnJava/rvt-rs/issues/1117) | Feature: extract viewports and viewport centers placed on sheets. |
| [#1067](https://github.com/DrunkOnJava/rvt-rs/issues/1067) | Walls drawn taller than Revit's body on 78 of the BIM4LCA office's walls (RE-257) |
| [#885](https://github.com/DrunkOnJava/rvt-rs/issues/885) | Roof cases with no oracle: 2024 gables and hips, a square two-cut with a fascia, a slope arrow stopping short (RE-199 follow-up) |
| [#884](https://github.com/DrunkOnJava/rvt-rs/issues/884) | Hip roofs over T and U footprints stay level blocks: straight-skeleton split events (RE-199 follow-up) |
| [#869](https://github.com/DrunkOnJava/rvt-rs/issues/869) | MEP ports and pipe cylinders on Revit 2027: no 2027 MEP model has a Revit export to measure against |
| [#834](https://github.com/DrunkOnJava/rvt-rs/issues/834) | A port's SystemType (its connector's system classification) and an electrical port's Flow=Source/Sink description are not written (RE-212 follow-up) |
| [#358](https://github.com/DrunkOnJava/rvt-rs/issues/358) | Wall bodies thicker or thinner than their type's layers: 165 Snowdon walls drawn whole (RE-53) |
| [#357](https://github.com/DrunkOnJava/rvt-rs/issues/357) | Stair flights not yet drawn: monolithic spiral runs, riserless runs with a nosing, and nosing profiles |
| [#323](https://github.com/DrunkOnJava/rvt-rs/issues/323) | Roofs Revit's export decomposes into IfcSlab .ROOF. parts (7 of Snowdon's 20) are written whole |
| [#227](https://github.com/DrunkOnJava/rvt-rs/issues/227) | Opening geometry from the symbol's cut loop on releases other than 2024 and 2025: no Revit export of another release's openings is in CI |
| [#223](https://github.com/DrunkOnJava/rvt-rs/issues/223) | Element record +0x46: the flag word's bits no Revit export has tested (RE-261) |
| [#156](https://github.com/DrunkOnJava/rvt-rs/issues/156) | RE: Reproduce sketch-to-solid geometry reconstruction pipeline |
| [#155](https://github.com/DrunkOnJava/rvt-rs/issues/155) | RE: Decode parameter-store wire formats and exact Revit unit encodings |
| [#96](https://github.com/DrunkOnJava/rvt-rs/issues/96) | CLASS-16: MEP: the duct family, sloped runs, fittings and route geometry left after pipes and ducts |
| [#94](https://github.com/DrunkOnJava/rvt-rs/issues/94) | CLASS-14: structural framing sections still not drawn: 6 channels, 25 angles, one HSS column, 17 I beams |

### 1.0.0: first-class utility

The requirements these serve, each with its bar, status and evidence, are in
[`release-1.0-criteria.md`](release-1.0-criteria.md).

| Issue | Remainder |
|---|---|
| [#1636](https://github.com/DrunkOnJava/rvt-rs/issues/1636) | List the shipped rules that rest on one project, and the second model that could test each |
| [#1565](https://github.com/DrunkOnJava/rvt-rs/issues/1565) | W5: a sealed registry for fresh held-out pairs, read only by the final 1.0 check |
| [#1444](https://github.com/DrunkOnJava/rvt-rs/issues/1444) | rvt-rs reads no reinforcing bars or element assemblies |
| [#1209](https://github.com/DrunkOnJava/rvt-rs/issues/1209) | W7: coverings' GrossArea on ceilings in pieces (RE-297, RE-465); a cut ceiling whose saved face is one piece takes that face's area (RE-480), as does a family instance Revit writes as a covering whose saved mesh is one part (RE-484), and a ceiling in pieces, cut or not, takes the part of its saved mesh's top face that holds the face's first triangle (RE-486); a covering of several parts is left out |
| [#1208](https://github.com/DrunkOnJava/rvt-rs/issues/1208) | W7: single-layer slabs' Width and Length, sloped floors' Depth and the stair landings' volume (RE-295, RE-298) |
| [#1207](https://github.com/DrunkOnJava/rvt-rs/issues/1207) | W7: spaces' GrossVolume, stepped rooms' NetVolume and Revit 25's area quantities (RE-296) |
| [#1193](https://github.com/DrunkOnJava/rvt-rs/issues/1193) | W7: the BIM4LCA office's remaining property values without a rule (column Slope, opening Reference, mullion Span, sloped slab PitchAngle) |
| [#1191](https://github.com/DrunkOnJava/rvt-rs/issues/1191) | W6: draw family instances from their saved meshes by default (decode the remaining saved-graphics faces) |
| [#1190](https://github.com/DrunkOnJava/rvt-rs/issues/1190) | W2, W6, W7: geometry and properties on Revit 2015 to 2023, 2026 and 2027 projects, beyond each element's box |
| [#1189](https://github.com/DrunkOnJava/rvt-rs/issues/1189) | W3: read family (.rfa) and template (.rte, .rft) files like projects: types, parameters and geometry |
| [#1075](https://github.com/DrunkOnJava/rvt-rs/issues/1075) | Large models: the 438 MB model's export peaks at 10.3 GiB, and the 1.13 GB model is killed at 16 GB |
| [#1046](https://github.com/DrunkOnJava/rvt-rs/issues/1046) | W7: base quantities Revit computes from its joined geometry (wall areas and volumes, mullion surfaces) |
| [#1016](https://github.com/DrunkOnJava/rvt-rs/issues/1016) | W7: Revit's base quantities: the census runs, and what is left is on #1046, #1165, #1203, #1207, #1208 and #1209 |
| [#792](https://github.com/DrunkOnJava/rvt-rs/issues/792) | BIM4LCA office: fixture 3095244 is IfcSanitaryTerminal where Revit writes IfcFlowTerminal, and the permit model writes a column Revit's export leaves out |
| [#421](https://github.com/DrunkOnJava/rvt-rs/issues/421) | Element records beyond 2024/2025: derive the marker from the schema and measure the older envelope (RE-80 follow-up) |
| [#408](https://github.com/DrunkOnJava/rvt-rs/issues/408) | Held-out validation: measure on licensed models not used to develop the decoder |

### 1.x: Revit 2015 to 2023, one release at a time

Work that serves only Revit 2015 to 2023. 1.0 covers Revit 2024 to 2027 at the full bar
([`release-1.0-criteria.md`](release-1.0-criteria.md)); each 1.x release then adds one
earlier year as a supported release.

| Issue | Remainder |
|---|---|
| [#2053](https://github.com/DrunkOnJava/rvt-rs/issues/2053) | Door and window Reference is written where Revit's export has none: 11 doors and 6 windows on BIM Whale's Revit 2021 project (IFC2X3; RE-477) |
| [#2044](https://github.com/DrunkOnJava/rvt-rs/issues/2044) | Revit 2023: 8 beams cut by columns hold a location line the 2015-2023 reader does not take (modelo_bim, counts only) |
| [#1985](https://github.com/DrunkOnJava/rvt-rs/issues/1985) | The export phase on Revit 2015 rests on one file (RE-372) |
| [#1984](https://github.com/DrunkOnJava/rvt-rs/issues/1984) | Stored storey GlobalIds on Revit 2015 to 2023 rest on one file (RE-220) |
| [#1983](https://github.com/DrunkOnJava/rvt-rs/issues/1983) | Room outlines from their stored solid on Revit 2023 rest on one file (RE-102) |
| [#1982](https://github.com/DrunkOnJava/rvt-rs/issues/1982) | A 2015 to 2023 wall's IsExternal from its type's Function, and parameters named for a property, each rest on one file (RE-283) |
| [#1981](https://github.com/DrunkOnJava/rvt-rs/issues/1981) | Beams cut at the column their list names, on Revit 2023, rest on one file (RE-122) |
| [#1980](https://github.com/DrunkOnJava/rvt-rs/issues/1980) | A framing element's top Level on Revit 2015 to 2023 rests on eight beams of one file (RE-119, RE-461) |
| [#1695](https://github.com/DrunkOnJava/rvt-rs/issues/1695) | Revit 2022 and earlier: the export parameters are not read, so a furniture element carries no PredefinedType where Revit's export writes NOTDEFINED; none of the corpus's 45 files of 2015 to 2023 sets one, so where those releases keep them is not decided (RE-472) |
| [#1603](https://github.com/DrunkOnJava/rvt-rs/issues/1603) | Revit 2015 to 2023: family instances' materials: 70 windows and 14 railings lack Revit's, the default material is written on 72 elements Revit gives none (Vitoria); the type material map is on every 2015 to 2023 save in the older id shape, and the 70 windows and 14 railings name no type for it to be read from (RE-473); the windows' native records name Revit's own type, its name and its family, which the scan's reference-list join cannot see (RE-475); the doors and windows the join leaves untyped are typed from them (RE-477); the symbol whose type material map equals Revit's materials for them is the one the record draws, and the map alone is wrong on 387 of the 846 doors and windows of Revit 2015 to 2023 (the unset material, hidden forms and one more material: RE-478); the family forms decode on every release from 2015 with the material in the older id shape before 2024, for 367 of 429 families (the others give no decode, the same on both sides of 2024: RE-479); the rules RE-204 to RE-206 read from them bring 1 of those 387 to Revit's set and take 37 of the 459 that agree away from it, so they are not applied before 2024 (RE-481); none of the facts read of the host family's forms decides `<Unnamed>` before 2024, a `Visible` bound to a family parameter read from the parameter's value included (RE-482, RE-483); on the one project where any family writes it (the spent Revit 2018 project) it is constant within each of its 7 window families (RE-485), and neither the type map's total geometry tags nor the maps of the types its nested instances draw say which (RE-487); which families, and the railings, are what is left |
| [#1584](https://github.com/DrunkOnJava/rvt-rs/issues/1584) | Revit 2015 to 2023 walls: the control joins are read (RE-364 section 11) and Length is written for curtain walls and where a wall's curve is not cut back (section 12); side areas, footprint, volumes and angled walls' line bodies stay out |
| [#1158](https://github.com/DrunkOnJava/rvt-rs/issues/1158) | Native records on Revit 2015 to 2022: types, materials, stairs, cut loops, mullion hosts, connectors, family forms and saved meshes are read only from 2023 |
| [#879](https://github.com/DrunkOnJava/rvt-rs/issues/879) | Revit 2015 BIMcollab example: 16 footings on no storey |

### Unscheduled

None: every open issue has a milestone.

### Good first issues

None is open now: #1198, the last, was fixed in a first contribution (#1214). The `good first issue` label marks the next ones. Issues labelled `help wanted` are where outside help counts most: openly licensed models with Revit's own export ([#408](https://github.com/DrunkOnJava/rvt-rs/issues/408), [#421](https://github.com/DrunkOnJava/rvt-rs/issues/421)), templates and families ([#1189](https://github.com/DrunkOnJava/rvt-rs/issues/1189)), outputs only Revit can produce ([#1197](https://github.com/DrunkOnJava/rvt-rs/issues/1197)) and practitioners' reports ([#874](https://github.com/DrunkOnJava/rvt-rs/issues/874)).

## Work That Needs Design Discussion

Open or comment on an issue before starting:

- Partition-stream record framing or `ElemTable` linkage.
- Changes to the IFC semantic mapping.
- Field-level Revit write APIs.
- Any change that broadens public "supported" claims.
- Any contribution using sample files with unclear redistribution rights.

## Evidence Expectations

Decoder and corpus contributions should include:

- The Revit release and file type.
- The smallest redistributable fixture or a private reproducer note.
- A command that reproduces the observation.
- Expected counts when known, such as walls, floors, doors, windows, levels, or
  `ElemTable` record count.
- A statement of what would falsify the hypothesis.

## Closing Criteria

An issue is ready to close when:

- The implementation is present on `main`.
- The capability is covered by tests or a documented manual verification path.
- README, roadmap, and compatibility claims remain honest.
- `tools/quality.sh` passes locally, with optional audit/deny checks noted if
  the tools are not installed.
