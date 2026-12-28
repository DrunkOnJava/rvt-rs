# Project Status

Last reviewed: 2026-10-30

This page is the public source of truth for what rvt-rs can do today. It is
intentionally blunt so users can decide quickly whether the tool fits their
workflow.

The current support boundary is tracked in the
[supported MVP input profile](supported-profile.md). The machine-readable
[executable support matrix](support-matrix.json) (schema:
[`support-matrix.schema.json`](schemas/support-matrix.schema.json)) is the
checked-in capability ceiling: `tests/support_matrix.rs` keeps its
statuses honest, and none may claim converter-grade typed recovery. Keep that matrix, this page, the README,
and the viewer support matrix aligned.

**Verification protocol:** what "verified" means here is defined in
[`docs/verification-protocol.md`](verification-protocol.md) — cross-witness
agreement across recorded format edges, tracked in
[`research/witness-registry.json`](../research/witness-registry.json) and
enforced by `tests/witness_registry.rs` plus the CI gates it names. Two
RVT → IFC edges via Revit's exporter are recorded and gated today — the 20 KB
element fixture and the full 19879-entity project export — each witnessed by
three independent implementation lineages: rvt-rs on the `.rvt`, IfcOpenShell
and IFClite on the `.ifc`. The full-project verdict's claimed surface is
fourteen fields wide, the first ten since #212 (`IFCWALL`, `IFCDOOR`,
`IFCWINDOW`, `IFCCOLUMN`, `IFCSLAB`, `IFCSHADINGDEVICE`, `IFCROOF`, `IFCBEAM`, `IFCFLOWTERMINAL`,
`IFCUNITASSIGNMENT`, `IFCSPACE`, `IFCBUILDINGSTOREY`, `relations.IFCRELFILLSELEMENT`, `storeys.IFCBUILDINGSTOREY`). The RVT → DWG
edge with dwg-rs is still pending a Revit session.

**OctetProof instance:** the citable protocol specification is
[`docs/octetproof-spec.md`](octetproof-spec.md) (1.1.1, 2026-08-30, CC-BY-4.0);
the draft it supersedes is kept verbatim at `docs/octetproof-spec-draft.md`,
and §19 of the spec lists every correction. Its observation / verdict / replay
shapes are implemented in-repo — `rvt-ifc --observation`,
`tools/ci/witness-verdict.py`, committed artifacts under `research/witness/` —
gated in CI, and published as JSON Schemas
([`witness-observation`](schemas/witness-observation.schema.json),
[`witness-verdict`](schemas/witness-verdict.schema.json)); see the "OctetProof
alignment" section of `docs/verification-protocol.md`. The umbrella repository
is [DrunkOnJava/octetproof](https://github.com/DrunkOnJava/octetproof); the
second (RVT → DWG) edge is still pending a Revit export session.

**Research program pointer:** the
[unified research report](research/unified-research-report.md) (rev 1.1)
sets out the research on remapping ES ElementIds, whose fixtures
need a Revit-hosted API oracle that CI does not have.
ES remapping is **not** a shipped capability; default IFC omits ES edges.
Coordination mirror: [Discussion #112 notes](disc-112-coordination.md).

## User-Facing Summary

rvt-rs opens every Revit file from 2016 to 2027 and reads its metadata,
previews and embedded schema. Revit 2015 files open too, measured on
Autodesk's six 2015 sample projects, where previews and PartAtom are not
measured. On Revit 2024 and 2025 project files it reads
the building: each element's ElementId, category, name, type (written as
an IFC type object of its Revit type, RE-110), storey, materials, layers,
GlobalId, `IsExternal` (RE-193), curtain mullions' `Span` (RE-226) and, where the boxes of their wall's mullions say which ends Revit's solid keeps, `NetSurfaceArea` (RE-268, RE-400, RE-403, RE-432, RE-433, RE-436, RE-438, RE-439, RE-441), walls'
`ExtendToStructure` (RE-228), railings' `Height` and `Reference` (RE-231, RE-431), stair flights' treads, nosing and run type
and landings' type (RE-92) and the parameters named for a standard property
set's property (RE-194), and a body that is exact where the element's
data is decoded and its bounding box where it is not. It writes that as IFC4,
glTF, plan SVG and CSV, from the CLIs and the zero-upload browser viewer, as
IFC4 and CSV from Python, and as IFC4 and glTF from a local, read-only MCP server (`rvt-rs-mcp`, [`docs/mcp.md`](mcp.md))
that answers an agent's questions from the model the IFC export writes. On Revit 2023 projects it reads each element's ElementId, category
and bounding box (RE-81), curtain walls with their parts under them on 2015 to 2023 (RE-366), those parts with their type and family, and the mullions and panels their material (RE-367, RE-377), straight walls along their lines, joined by their join lists and cut as the meshes saved for them are, on 2015 to 2023 (RE-364, RE-593), any other cut back at its joins (RE-120), with their `Height` where nothing is joined to them or cuts them, though not their areas or volumes (RE-364 section 9), beams at their columns
(RE-122) and elsewhere along their location lines on 2015 to 2023, read on Autodesk's samples only (RE-362: none of BIMcollab's 91 beams holds a line, #1514), steel beams as their type's I section on 2017 to 2023 (RE-365), door and
window hosts (RE-85), pipes' types, cylinders and ports on 2015 to 2027 (RE-370) and their `Constraints` elevations and slope (RE-610), ducts' types, lines, sections and ports and ports' systems on 2015 to 2027 (RE-371), each element's Phase Created on 2015 to 2023 (RE-368), each element's Level parameters on 2015 to 2023 (RE-369), room outlines
(RE-102) with their numbers and names (RE-117, which names every
release's rooms), Levels with the storey each element sits on (RE-107;
beams by their Reference Level, RE-544), and
family instances' family and type names, with their IFC type objects
(RE-109, RE-110), walls', floors' and roofs' types and layers
(RE-111, RE-112), family instances' materials (RE-113), and walls' and
floors' material layer sets (RE-114, RE-115), with each material's shading
colour (RE-116). On Revit 2026 projects, experimentally since 0.5.0, it reads
typed elements, storeys, rooms, doors and windows, type names and layer sets,
measured on one project against Revit's own export (RE-124), and on two held-out projects, counts only. On projects
saved by Revit 2015 to 2022 and by Revit 2027, experimentally since 0.6.0, it
exports their elements, measured against the same sample projects saved by
Revit 2019 (for 2015 to 2018, RE-181), 2023 (for 2019 to 2022, RE-180) and
2026 (for 2027, RE-179) rather than against a Revit export of them, except two
projects against Revit's own export of their release: BIMcollab's 2015
structural example (RE-198) and Vitoria's 2018 `ALD26 Before` (RE-315, RE-319);
2015's `rst_basic` is another model than its 2019 copy, so it is not measured.
On 2025, 2026 and 2027 (RE-341, RE-345) beams are drawn along their axes as on
2024, tread landings (not monolithic ones, which stay boxes) as on 2024, and the
sketch lines' exact ends, arcs and Sketch curve lists are read, so
sketch-driven floors, ceilings and slabs take their outline from their lines,
arcs included, as on 2024. Shaft openings are cut from floors, ceilings and
roofs on Revit 2024 only (RE-345, Griffin 2026-11-05): the only shafts measured
on 2025 cut nothing, so the check against the same project's 2024 save could not
catch a bad cut, and on 2025 to 2027 those stay whole and the export counts the
shafts it did not cut (`shaft_opening_not_cut`); RE-341 had turned the cut on
for 2026 and 2027, which this turns off again.
Stair runs on 2026 and 2027 are drawn as their steps and treads from their
native records as on 2025, with the stair property sets and quantities read
from them. A roof on 2023 to 2027 is drawn from its saved mesh where that
decodes whole (#1191, and #1612 for one drawn as the level block of its sketch
outline), and keeps the record-box solve alone where it does not
(RE-341 section 5): without its slope, so a sloped roof can still be drawn as its
outline at the box's full height, a level block. A roof by extrusion is drawn as its
sketch's section on 2024 to 2027 (RE-211; RE-458 for 2024, 2026 and 2027). A roof's saved mesh is scored
against Revit's export on 15 roofs that #1612 and RE-401 draw from it, each within 0.4% of
Revit's volume (Snowdon Towers Architectural's 14, local only, 4 of them Revit's to 1e-6 since a
`GGTag` is walked as a group, and the T/U roof of puzzbobb's Revit 2025 models, RE-389,
RE-401), where the level blocks of 8 of them were 40% or more too large. On Autodesk's samples, which have no Revit export, every roof of
the 2026 and 2027 saves is the 2025 save's body to the same-project gate's
tolerance, its list of roofs that may differ (`ROOFS_NOT_THE_2025_BODY`, Griffin
2026-11-05 and 2026-11-09) being empty since RE-458. A roof that is not a plate no
longer cuts the top of the walls under it unless its record box is exactly its type's layers and
its outline is read (RE-351): the walls of `rac_basic` that its 2024 (15),
2026 and 2027 (16) saves cut at roof 243274, up to 3.1865 m lower than its
2025 save draws them (Measure run [42106436497](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42106436497) (kept: each save's `probe.txt` in the [file list][kept-40], the difference of its walls' `height_feet`)), are drawn to their record
boxes as the 2025 save draws them (on the 2026 and 2027 saves all 16 are the
2025 save's bodies, Measure run [42554270370](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42554270370) (kept: [2026 save][kept-1], [2027 save][kept-2]), and on the held-out AA house, Revit
26.4's IFC4X3 export and the one Revit export the rule changes, the walls with
Revit's base and top go from 43 to 56 of 59, counts only, run [42556745265](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42556745265) (kept: [after][kept-35], [before][kept-36])), which is a
smaller error and not Revit's body: Revit's walls attach to the gable's sloped
underside. Only roof 243274 exercises the roof-cover path anywhere, and no
wall is cut by a plate roof, so the branch that keeps a plate roof as a cutter
is unmeasured. No beam, landing, stair run or
sketch outline there is scored against a Revit export: each is held to
the same Autodesk project's earlier save (`tools/re/bodies_across_saves.py`,
which Measure runs and fails on), and that cannot catch an error the earlier
save shares; it compares bodies, and since RE-346 the cuts, ports and the properties
and quantities that change adds, not the others. No 2026 or
2027 held-out model holds a beam, so the beam reader has run only on two
Autodesk samples saved from earlier releases, never on a natively authored
2026 beam. **On 2025 no Revit export checks a beam, tread landing or arc
either** (RE-345): the 28 Revit 2025 models read (puzzbobb's 24 and RE1's four)
hold 0 beams and 0 tread landings, and the 25 with Revit's own 2025 exports
(puzzbobb's 24 and RE1 Architecture) hold 0 shaft openings and 0 floors,
ceilings or roofs whose sketch holds an arc, and their exports are byte for
byte `main`'s. The 2025 saves of `rac_advanced` and
`rst_basic` are held to their 2024 saves: 391 beams and 5 tread landings equal,
and of the 7 elements whose sketch holds an arc, 2 (a floor and a roof of
rac_advanced) are compared as drawn outlines and equal, the ceiling and a
railing being record boxes in both saves and 3 more having no body. None of
the 19 held-out and spent models changes. That check cannot catch an error the
2024 saves share (Measure run [42091457764](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42091457764) (kept: [`rac_advanced`][kept-3], [`rst_basic`][kept-4], [`rac_basic`][kept-5]), head 830a4d94). The floor of
rac_advanced, drawn with chords on the 2025 save before (24 vertices), has the
170 vertices of the 2024, 2026 and 2027 saves. One stair flight is scored against Revit's own 2026 and 2027
exports. Since RE-346 a pipe there is placed by RE-131's connector entries
first, as on 2025 (RE-370 draws the rest from its record), family
instances' ports are placed, walls are cut to their doors' and windows'
outlines, and `IsExternal` (on walls and the curtain walls, members and plates
on them since #1860), railing heights and lengths, stair names, rooms'
height and net volume and the pipe and duct quantities are written, as on 2025,
except a door's or window's Area on 2027 and, on 2026 and 2027, the `ObjectType`
of every class, which Revit's own exports of those releases do not write (418
typed elements of nine classes on the five held-out pairs, counts only, and
Revit writes none on any of them; #1472; Griffin, 2026-11-09, chose to leave it out
from 2026 saves only). A save of an earlier release that Revit 2026 or later
exports has no `ObjectType` in Revit's export either, and rvt-rs writes it there:
nothing in the file says which exporter will read it. On 2027 the occurrence of
a stair, a flight, a slab, a member, furniture, a door, a window, a wall, a
railing and a roof is written without a `PredefinedType` as well: Revit's export
of the two held-out 2027 pairs writes none on 71 elements of those classes (counts
only), where its export of the same projects saved by 2024 to 2026 writes one;
its proxies (`NOTDEFINED`), openings, spaces and every type object keep theirs,
except a flight type rvt-rs leaves `NOTDEFINED` whose flights are all sketched
runs (RE-217 §14), which is written `USERDEFINED` with `NOTDEFINED` as its
`ElementType`, as three exports of a reporter's Revit 2027 model by Revit 27.3
and 27.4 write theirs (#2110), and likewise a stair type all of whose stairs
have runs that are all sketched on paths of several segments, which the exporter
counts as no flight (RE-217 §16; one stair type on the models Measure reads, on
a file no Revit export checks), and a class the pairs do not hold (columns, beams, coverings, curtain walls,
plates, MEP terminals ...) is not measured on 2027 (#1692). A typed beam, column,
plate and covering is left out as well, taken from the exporter's source and not
from a measured export: no Revit 2027 export holds one of them, and the 2027
samples hold beams, columns, plates and coverings that rvt-rs writes a value on
(#1716). A curtain wall, a footing, a ramp, a shading device and the MEP
terminals keep their value. The exporter's
public source writes an occurrence's `PredefinedType` only where the element has no type
object when it is created, and only from its tag `v27.3.0.12` (not in `v27.0.1.1` and
earlier), so what decides is the exporter's build and not the save's release: a Revit 2027
install with an older exporter still writes the values, and the file does not say which
exporter read it. The
viewer's element panel, the schedule CSV and the MCP server report what the export
writes, so they say none for those elements as well.
Each
is held to the same Autodesk project's 2025 save, on the MEP samples too
(`tools/re/bodies_across_saves.py`, which Measure fails on a difference), and
not to a Revit export: no held-out model holds a pipe, a duct or a port, and
that cannot catch an error the 2025 save shares. In Measure run [42545885153](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42545885153) (kept: [`rme_advanced` 2026][kept-6], [`rme_basic` 2026][kept-7], [on `main`][kept-8], and the 2027 saves' in the [file list][kept-9])
(against `main` at 1c088750, unfiltered, the same-project gates passing on 15
samples) no body of the MEP samples' 2026 and 2027 saves differs from the 2025
save's (36 walls on each did on `main`), and their placed ports are the 2025 save's
(6,967 and 7,054, against 1,944 and 1,956 on `main`), and since RE-373 (#1489) the
doors of `rac_basic` 2027 have their Width and Height too. Only 2026 and 2027 exports move, and on the held-out 2026
and 2027 pairs every value added is equal. Sloped
roofs, spiral runs, a wall's profile openings, IFC export
overrides and the opening index stay unread there.
Conduits, conduit fittings and gutters export on every release the exporter
reads and are measured against Revit's own export on `ALD26 Before` (all
178 it holds are Revit's elements, RE-319), and conduits, cable trays, their
fittings, flexible ducts, pipe accessories and plumbing equipment on Autodesk's
MEP samples and Snowdon Towers (local only, RE-526). On
projects saved by Revit 2011 to 2014, experimentally and outside the 1.0
range (2024 to 2027), it exports their elements too, measured on a local copy
of Autodesk's 2013 `rac_advanced` sample against its 2015 copy, and files of
Revit 2008 to 2013 now open (RE-259); on Revit 2008 to 2010 projects it
exports their elements, storeys and named materials, checked only for
consistency within each file (RE-260). Those files are closed source and
measured locally only. Every
other recovery claim is measured against the oracle its report names, Revit's
own IFC export of the same file wherever one exists; the measured tables are in the
[evidence page](evidence.md#what-rvt-rs-reads-from-real-projects) and the four
levels a file can reach (opened, elements identified, geometry, properties)
are in the [supported profile](supported-profile.md). On Revit 2023 to 2027
files, and experimentally on 2008 to 2022 ones (RE-281, RE-510, RE-511), `rvt-elements` and Python also list each element's saved parameters,
named where the file defines them (RE-207), the browser viewer's info panel lists them for a selected element, and `rvt-ifc --revit-property-sets`
writes the named ones in Revit's own property sets (RE-210). With
`--revit-set-placement` it also writes properties where Revit's own exporter
does and IFC4's definitions do not, such as a room's
`Pset_SpaceCommon.FloorCovering`; by default every property is in the set
IFC4 gives (RE-235). The flag also keeps the material Revit associates with
an `IfcSpace`, which IFC4's `IfcRelAssociatesMaterial.AllowedElements` does
not allow, so that output breaks the rule as Revit's own export does; the
default has no material on a space (#1430). It writes IFC4's base quantities by default, as Revit's
built-in IFC4 export setups do, and `--no-base-quantities` leaves them out,
as Revit's exporter does with "Export base quantities" off (RE-242).

It is not a converter for arbitrary models: most parameters, family
geometry (every family instance is drawn from the mesh Revit saved for its
display by default on Revit 2023 to 2027, where the whole mesh decodes, and so,
on Revit 2024 to 2027, are the walls that embed a curtain wall where Revit
raised their base, RE-340; a mesh with a face that does not decode keeps its
box, RE-224, which leaves 1 of Snowdon Towers Electrical's 2,428 elements a box, RE-385, an instance visible in the normal draw and forbidden the targets 10 is drawn, which draws the 16 art-glass pendants of that file, 332 bodies of Snowdon Towers Architectural, 301 of them within 0.01 ft and 2% of Revit's export (the 16 pendants read 1.04 to 1.10 of its volume, the 15 sinks sit 0.0106 ft from its surface), and 54 window trims and muntins of six Revit 2025 models, which match it at volume 1.0000, RE-408, and a mesh is not always Revit's whole body, RE-78), hip roofs over a T or U footprint, roofs sloped by several slope arrows of the configuration of puzzbobb's U, where Revit slopes the two long outer walls along the arms only (RE-307; no other roof of the configuration is measured), and roofs by extrusion outside Revit 2025, the top of
walls whose layers Revit ends at different heights or cuts at a height no join names (#1067), the boundaries of
the rooms whose stored solid still does not close (RE-316 §4) and opening
profiles are not decoded, and rvt-rs does not edit Revit model data.

**Rooms.** Each `IfcSpace` says in `RvtElementRecordGeometry.SpaceOutlineSource` whether its outline was read from the room's stored solid (`stored_solid`), is the record's bounding box (`record_box`), was drawn from a saved mesh or a family's body, is an Area's region among its boundary lines (`area_boundary`, RE-317; `area_boundary_joined` where its outline needed a boundary line carried on to the line it joins, or a connector, RE-330) or the loop of Revit's own plan topology for it (`area_plan_topology`, RE-333; `area_plan_topology_unchecked` on Revit 2025 to 2027 and on the Areas drawn from lines whose partition copies disagree, #1434, whose Areas nothing outside the file checks), or has no body (an Area whose boundary is not proven), and the diagnostics count the boxes (`exported.bounding_box_spaces`) and, by reason, the Areas that have no body (`exported.area_body_refusals`, RE-317; `area_regions_disagree` where the plan topology and the lines' arrangement give different regions, none on a public model in Measure run [42017400629](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42017400629) (kept: each model's `diagnostics.json`, none naming `area_regions_disagree`, in the [file list][kept-10]) on `5008247d`). Areas are read on Revit 2015 to 2027 (RE-324, RE-333), the region first the loop of Revit's own plan topology where that is read and passes its checks (RE-333: the 25 Areas of `rac_advanced`'s 2020 save are all within 0.1% in area and 0.01 ft in outline of the three.js IFC2X3 export, none extra and none missing, which nothing of the topology was read off; on `5008247d` the racadv pairs have 116 spaces in both files and none only in either, Measure run [42017400629](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42017400629) (kept: each pair's `counts.txt` in the [summaries file list][kept-45]); the 0.1% and 0.01 ft figures are from `e9124b3a`), else the lines' arrangement with its joins; an Area drawn from the topology says `area_plan_topology` (`area_plan_topology_unchecked` on Revit 2025 to 2027 and on `rac_advanced`'s 2021 save, whose lines have partition copies that disagree and whose 25 Areas are drawn from the topology alone, #1434), so `area_boundary` and `area_boundary_joined` are written only where the topology is not read; those of 2015 to 2023 are written only where their body is proven, counted otherwise in `skipped` as `area_without_proven_body`, and checked against the same project's 2024 save on Autodesk's samples and, for the 16 Areas of `rac_advanced` it draws, against an IFC2X3 export of that project from the three.js repository, by a build of Revit 2021's exporter whose string ends "IU alternativa 21.0.0.383" (publisher not established), showing the 2015 to 2020 state of the project (RE-330): the only export of a 2015 to 2023 Area there is, and not one of Revit's IFC4 exports. Measure scores every space's plan area and outline against Revit's export, and CI gates Core Interior (116 of 116 rooms) and RE1 Architecture (11 of 11). A room whose stored solid the exact walk did not close is read again from the faces its solid lists, up to the solid's own end, and says so: `stored_solid_faces` where the faces' edges close as the walk reads them (9 of the BIM4LCA office's 13 such rooms as built, all at Revit's area to 0.1%) or `stored_solid_approximate` where a column overlaps a wall, an end of one wall edge lies on another, or the outline falls up to 0.02 ft short of the box (4 as built and 11 of the 12 at building permit: 10 of the 15 at Revit's floor area to 0.1%, the 5 others, four rooms, 0.45% to 0.68% under it). On Revit 2024, a room neither reads is read from its solid's edges as the outline of its floor, `stored_solid_edges`, where the solid is a prism of that floor up to 4 ft above it (#90, RE-374: the BIM4LCA office's room 3095831 at building permit, 1864.737 ft² against the 1864.74 of Revit's IFC4 export, and Snowdon Towers' room 830902, within 0.001 ft² of Revit's area in the model's later VIM edition; Snowdon Towers' room 2181757, whose area Revit takes 4 ft up, keeps its box); the diagnostics count them (`exported.edge_outline_spaces`, `exported.resolved_outline_spaces`, `exported.approximate_outline_spaces`). The scorer's upward-face area reads one of them (1671995) as 323% over and RE-313's 66% room as 66% off; by Revit's floor both are within 0.5% and 0.1%. A room's outline takes off the round columns its stored solid holds (RE-334): all 91 rooms of `rac_advanced`'s 2015 to 2020 saves are within 0.1% in area and 0.01 ft in outline of the IFC2X3 export of that project (before, 42 of 85 were, and 6 kept their box); Revit's public IFC4 export of `rac_basic` draws the one column of its room 101 as a void too (the reader moves that room from 1.710% to 0.628% over Revit's area), and none of the 53 other models measured (the office, Core Interior, RE1, the R2025 models, the held-out files) has such a room. 49 rooms of each `rme` save and 4 of Snowdon Towers' 54, whose outlines RE-316 and RE-374 do not read, are drawn from the meshes Revit saved for them on the saves of 2023 to 2027 (`saved_mesh`, #1191) and keep their box on the `rme` saves of 2015 and 2019; no Revit export of those files checks them. Not measured against any Revit export (Griffin, 2026-11-05, "Ship, labelled", then "Same-project gate"): the Areas of Revit 2025 to 2027 and the 108 Area spaces of the recorded Autodesk 2024 Snowdon Towers samples (101 Architectural and 7 Structural written, 96 and 2 with a body; the bodies are from Measure run [42003913780](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42003913780) (kept: [Architectural][kept-11], [Structural][kept-12]) on `bcb02107`, Architectural's refusals from run [42017400629](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42017400629) (kept: [Architectural][kept-13]) on `5008247d`, Structural's total from `e9124b3a`). They are written by default. The Areas of Revit 2025 to 2027 say `SpaceOutlineSource` `area_plan_topology_unchecked`, so that the file shows that nothing outside it checks them (Griffin, 2026-11-05, "Mark 2025 to 2027 in the file"); the Snowdon Towers 2024 samples' Areas say `area_plan_topology`, because a 2024 file shares its release and code path with the office's, whose Areas Revit's IFC4 export checks, and that release is not split. The evidence is that the loop drawn for each equals the area Revit saves in the file for that loop (`PlanCircuit m_area`, to 1e-6) and holds the Area's point and, on 2025 to 2027, the same project's 2024 save gives the same Areas. They stay written only while the Areas of rac_advanced on its 2025, 2026 and 2027 saves equal its 2024 save's, Area by Area, in GlobalId, number, name, storey, outline source, body area, top surface, height and lowest vertex (Griffin, 2026-11-05, "Same-project gate"). Every Measure run of the samples that holds the four saves checks it with `tools/re/areas_across_saves.py` and fails on a difference, a missing or extra Area, other than 25 Areas or 25 bodies on a save, an Area with no storey, or a missing save; a run with fewer than the four saves (a narrower `sample_years`) checks nothing and prints a notice. Measure is not a required check: a failure blocks landing by the landing rule, read before merging. It compares rvt-rs with itself and cannot catch an error the 2024 read shares with the later reads. The seven held-out Revit 2025 to 2027 models write no Area and their exports are byte-identical to main's, so they test nothing here. [docs/rooms.md](rooms.md) says what to trust per release, and RE-313 has the runs.

**What a space is.** Each `IfcSpace` says what it is in `RvtElementRecordGeometry.SpaceKind` (#1437): `room`, `area` (a Revit Area), `mep_space` (a Revit Space) or `family_instance` (any other element, a family instance or a mass in the files measured, that its "Export to IFC As" writes as a space), taken from the Revit class of the record it was read from. It is the property to read to tell an Area from a room; `SpaceOutlineSource` says only where an outline came from, and its values change with the rules that read outlines, so an importer does not filter on them. The same value is `space_kind` in the MCP server's `list_rooms` and the room schedule's last column. A space whose property set is not `RvtElementRecordGeometry` (in principle a wall or floor read through the schema walker) has no `SpaceKind` and is counted (`exported.spaces_without_kind`, zero on every model measured); `tools/re/space_kinds_vs_ifc.py` checks every export Measure and CI make. On Measure run [42027776156](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42027776156) (kept: each public model's `space_kinds_vs_ifc.txt` in the [file list][kept-37] and each held-out model's `counts.txt` in the [held-out file list][kept-38], and the six `rac_advanced` pairs' `counts.txt` in the [summaries file list][kept-46]) (head 04d1b101) the 117 models and samples exported held 4,453 `IfcSpace`s, all with a `SpaceKind` (3,733 rooms, 628 Areas, 92 family instances, no `mep_space`), and the scorer passes on all 117: no space without a kind, no `area` outside the Area outline sources and no other kind inside them. See [rooms](rooms.md).

### Saved point/arc ruled surfaces (RE-443)

A zero ruled-profile pointer selects its separately saved point. The reader
admits point/arc patches with a unit envelope and rectangular trim; bodies
holding these patches qualify only by the source record's duct-fitting
category. On the public Autodesk Revit 2023 basic MEP sample, a local run
recovers 105 duct fittings within 0.697 mm and 0.179% volume of native IFC
in the default comparison. None meets the stricter 0.001 ft two-way
threshold with default reference tessellation; all 105 do with fine
reference tessellation. Two sanitary terminals still miss it with fine
tessellation and remain boxes with an explicit refusal. They are negative
controls, not exported saved meshes. Other combinations, envelopes, trims
and categories remain refused. [RE-443](../reports/element-framing/RE-443-collapsed-ruled-profiles.md)
has the bytes, category-override controls, reference hashes and local replay.
The native reference is not shared because redistribution terms are not
established; these accuracy figures are local measurements, separate from
the maintainer's Measure of the body-source changes.

A cylinder face bounded by two trim loops on part of a turn, a hole or two
separate regions, is drawn from the saved graphics too; a full turn and three
or more loops stay refused. The BIM4LCA housing's sauna doors and the
held-out house's doors are within 0.01 ft of Revit's export and 1 per cent
of its volume. Revit's export draws the round legs of the BIM4LCA office's 30
`Stay_Wall_Mounted_:VAR-1` grab bars a file as a square, so those bodies,
drawn round as the file saves them, are 1.11 of Revit's volume and miss the
0.01 ft bar. [RE-494](../reports/element-framing/RE-494-cylinder-two-trim-loops.md)
has the reads, and those of the 1,153 bodies on Autodesk's samples, which
have no Revit export in Measure.

## Finding history

The paragraphs below record, finding by finding, how that came to be. They
are history: where an early paragraph says something is not decoded and a
later one says it is, the later one holds.

rvt-rs is useful today for inspecting Revit files without Revit, extracting
metadata, reading the embedded schema, auditing stream contents, running a
zero-upload browser viewer, and producing valid IFC/glTF/SVG outputs from the
parts of the model that are actually decoded.

**Generic real-project typed model extraction is not solved yet.** rvt-rs is
not a production RVT-to-IFC converter for arbitrary architectural projects.
Production `walker::iter_elements` prefers typed MVP decoders on
`Global/Latest` (fail closed), merges version-gated 2023 ArcWall partition
recovers whose native record is a wall (none on any local file: Einhoven's
pattern matches are its curtain wall's parts, RE-440), and additionally merges fail-closed partition MVP recovers for
`Level` (elevation + name), `Material` (display-name candidates), and — on
Revit 2024 — `Wall`, `Door`, `Window`, `Column`, `Floor` and `BuildingPad`
instances from partition element records. The 2024 rows RE-15 read as an
`ArcWallRectOpening` index are no longer merged: every id they name is a
system element, not a wall opening (RE-376).
**Walls, doors, windows, columns and slabs now match Revit's own
exporter exactly on a real project**: the Revit 2024 partition element-record
header carries the element's `ElementId` and its `BuiltInCategory`,
followed by a container reference at `+0x32`, a placement-kind word at
`+0x42`, a fixed marker and the element's model bounding box. A record
that is declared in `Global/ElemTable`, carries **no container
reference** and is marked a **placed instance** (not a family/type
symbol envelope) is exactly what Revit's exporter emits: 360 of 360
`IfcWall`, 132 of 132 `IfcDoor`, 6 of 6 `IfcWindow` and 256 of 256
`IfcColumn` in the full Core Interior export — matching **ElementId
sets**, not just counts, with no false positives and no misses, gated
at tolerance 0 (#211, RE-21). The rule is a direct byte test; it
replaced the #204 column heuristic (family-local bbox proxy plus
highest-ElementId-per-footprint collapse) and reproduces the same 256
columns, which also settles #216 — the 136 omitted column ids are 17
type symbols plus 119 members of five container elements (nine such
containers exist on the file across all four categories). RE-19 is
untouched: this is a different carrier (the record's own
`BuiltInCategory`), not an opening-index discriminator and not a
schema-field wall, and both of those stay unsupported.
**`OST_Floors` follows the rule too** — RE-22 (#212) found its 99
selections are *all* exported, 79 as `IfcSlab` and 20 as
`IfcShadingDevice`, so there were never any false positives, and the
80th exported slab is a building pad (`Pad:Site Pad`, ElementId 21975)
carrying `OST_BuildingPad` (−2001263), not `OST_Floors`. The
`IfcSlab` / `IfcShadingDevice` split is a **per-instance** Revit
`IFC Export As` override — the export carries `IFCSLABTYPE` and
`IFCSHADINGDEVICETYPE` rows with the same `Tag` (4166, 71848), so the
same `FloorType` lands on both sides — and it is readable from the
bytes: the UTF-16LE value string sits in the element's parameter block
with the owning ElementId as a `u64` 220 bytes ahead of it and again
at 286, both required to agree and to be declared in
`Global/ElemTable`. Thirty-one entries pass that test on this file,
naming 21 ids, of which the 20 that are also placed instances are
exactly the export's `IFCSHADINGDEVICE` `Tag` set; only
`IfcShadingDevice` is honoured as an override target, an unrecognised
value leaves the element on its class mapping. Since RE-45 the override is
read as what it is, the `IFC_EXPORT_ELEMENT_AS` parameter entry of the
element's serialised data, on Revit 2024 and 2025, together with its IFC
predefined type and the pair a type sets for its elements: Core floors 20912
and 70325 carry `ifcSlab` with `ROOF` and are Revit's two `IFCSLAB … .ROOF.`
rows, and the three `teste_export_2025` walls whose type carries
`IfcCoveringType` with `CLADDING` are its three `IFCCOVERING … .CLADDING.`
rows (`reports/element-framing/RE-45-ifc-export-parameters.md`). A curtain wall
in a Revit 2024 file stays `IfcCurtainWall` whatever its value names, as
Revit 2024's exporter writes it: the 124 BIM4LCA office curtain walls set to
`IfcShadingDevice` are `IfcCurtainWall` in Revit's export (RE-188). Nor does a
wall sweep in a 2024 file: the office's 9 sweeps set to `IfcCovering` are
proxies in Revit's export, measured on that project only (RE-192). The office's
fixtures and appliances follow their types' values: 78 waste terminals, 51
electric appliances, 40 fire suppression terminals, 15 wash-hand basins and
an air terminal on the as-built file, each Revit's class and predefined type
(RE-190), and two generic models and a curtain panel follow their own
`IfcStair` and `IfcDoor` (#792). From Revit 2024 an entry belongs to the
data object that holds it
(RE-153), not to the last element-data header before it. Values the
export does not apply are counted in the diagnostics' warnings. Composed, the two rules
give **80 of 80 `IfcSlab` and 20 of 20 `IfcShadingDevice`, exact
ElementId sets at tolerance 0**, verified with IfcOpenShell 0.8.5 and
IFClite 7.1.1. The record's bounding-box `z` extent is the slab's real
extrusion thickness — it equals the export's
`IfcExtrudedAreaSolid.Depth` on 79 of 80 slabs and sums to it on the
80th (`Floor:Basement Slab`, exported as two stacked solids of
0.3333 ft and 1.1667 ft) — which closes
`floor_slab_extrusion_thickness` for record-backed slabs (#31); the
plan-loop boundary annotations that preceded them are gone (they matched
no slab in Revit's own exports), so exactly one `IFCSLAB` is emitted per
exported id.
**Every one of the 80 slabs also carries its real plan profile** (#31,
RE-25): each boundary line of a Revit sketch is its own partition
element record — `BuiltInCategory` `OST_SketchLines` (−2000045), the
same 88-byte prologue, its own bounding box — and the last slot of the
*second* counted reference list at `+0x88` names the sketched element.
On Core Interior 3688 such records name 126 owners, among them all 80
exported `IFCSLAB` and all 20 exported `IFCSHADINGDEVICE` ids; the join
is by ElementId alone, with no geometry in it. Segments are chained by
closure rather than fitted: a box degenerate on one axis contributes its
endpoints, every other box is placed only when exactly one pair of
still-open vertices fits it, and anything ambiguous rejects the whole
element. Measured against the reference export's swept areas, **80 of 80
slab profiles are exact** — 122 loops (80 outer plus 42 rectangular
voids), worst vertex deviation 1.563e-12 ft, tolerance 1e-3 ft — so 42
perimeter plates emit `IfcArbitraryProfileDefWithVoids` (a 26-vertex
outer ring around one rectangular courtyard void) and 38 emit
`IfcArbitraryClosedProfileDef`. The 20 shading devices are plates
whose sketch-line boxes are axis-aligned envelopes of diagonal
segments, which the box closure declines. Since RE-95 they close from
their lines' recorded ends (RE-50), once the one zero-length sketch
line each carries is left out, and all 20 equal Revit's outline
(`reports/element-framing/RE-95-zero-length-sketch-lines.md`). The pre-RE-25 plan-loop scan is
a measured dead end for this: 2317 closed plan-polyline candidates
across all eight inflated partitions, none with the plan bounds of any
recovered plate, and no ordered vertex run of the export's polygon
anywhere in the file at any stride.
IFC export maps recovered Levels → storeys (with their real Revit
names and elevations on Revit 2024, #218; since RE-118 only the Levels
that are building stories, as Revit's export does, which gives Snowdon
Towers' structural model its 12 storeys), Rooms → spaces, and
Walls / Doors / Windows / Columns / Floors / BuildingPads →
`IfcWall` / `IfcDoor` / `IfcWindow` / `IfcColumn` / `IfcSlab` (or
`IfcShadingDevice` when overridden) with placement and an extrusion.
The extrusion body is the record's bounding box except for the plan
profile of a slab whose sketch closes, which is the sketch itself, and
the plan run of a wall, which is the box cut back by its joins (base/top
Level ElementId binding still open), and
Material display names → `IfcMaterial`.
**Wall bodies now carry the length their joins leave them and the wall's
real thickness** (#215, RE-26). An element can be framed by more than one
partition record, and 171 of 360 walls carry two frames that disagree
about the plan box: Revit rewrites an edited element into a
higher-numbered `Partitions/*` stream and leaves the earlier copy in
place, so the **newest** frame is the current state. On that frame the
box's thin plan extent equals the nominal thickness of the `IfcWallType`
Revit's own export assigns on **360 of 360** walls (201 of 360 on the
oldest frame) and its type slot in the `+0x88` list equals that
`IfcWallType.Tag` on 356 of 360 (183 of 360 on the oldest);
`Global/ElemTable`'s `u32` at `+0x1c` is a monotone version counter that
ranks the same way. No frame on the file disagrees about the box's `z`,
so nothing moves between storeys. What is left after that is the run:
every non-zero delta between the box and Revit's own `Axis` polyline
across all 720 wall ends is exactly 0.25, 0.3333 or 0.75 ft — half of
the 6″, 8″ and 18″ wall thicknesses on the file — so an end is cut back
by half the thickness of the perpendicular recovered wall whose
centreline lands on it, and candidates that disagree decline the whole
element. Measured against Revit's export in world coordinates
(IfcOpenShell 0.8.5, axis-aligned bounding box, tolerance 1e-3 ft):
**336 of 360 walls exact, up from 27**, worst residual 0.75 → 0.3333 ft,
mean 0.2701 → 0.0220 ft, 309 improved and 16 regressed. The 31 wall ends
that rule got wrong were all over-trims, and RE-26 could not separate
them from the 125 and 22 real trims in the same feature classes. #274
(RE-29) found the byte that does — see below — and the residual is now
9 ends. The solver still models Revit's join cleanup rather than reading
the cleanup itself, which is why the capability stays `partial`.
**Every recovered column names its family type** (#215, RE-26): the last
slot before the record's own ElementId in the `+0x88` list that is
itself an `OST_Columns` type-symbol record is `5755`
(`Column_Sqaure:24" x 24"`) on **256 of 256**, which is the
`IfcColumnType.Tag` Revit's export writes for every one of them, and the
section that symbol carries is emitted as the profile. On this file it is
the same 2 ft square the instance envelope already had — the two agree to
8.0e-15 ft — so no vertex moves; what changes is that `ProfileResolved`
now means the type said so. The column residual is **unchanged and was
never what #236 reported**: measured as a world bounding box rather than
a vertex-mean centroid, all 256 columns match Revit's z extent exactly at
both ends, 176 of 256 matched on every corner at RE-26, and the 80 that
did not have a body Revit *cuts* inset from the full prism (62 exported
as `IfcPolygonalFaceSet`), which no section can produce. What does
produce it is #274 (RE-29), below: all **256 of 256** are exact now.
**Doors and windows are bound to their host wall** (#222, RE-23): the
element record's counted reference list at `+0x88` names the host in
the slot immediately before the record's own ElementId, accepted only
when that value is one of the 360 recovered wall instances. Each
recovered opening is emitted the way Revit's own exporter does — an
`IfcOpeningElement` bodied with the door/window bounding box, an
`IfcRelVoidsElement` from the wall and an `IfcRelFillsElement` into the
door or window — and the resulting `(host wall, filling element)` pair
set equals Revit's export exactly: **138 of 138**, no wrong host, no
missing pair, no extra pair, gated as `relations.IFCRELFILLSELEMENT`
inside the OctetProof claimed surface.
**A door's and a window's hand flip and facing flip are decoded** (#1357,
RE-343): the decoded Door and Window records carry `m_hand_flipped` and
`m_facing_flipped`, the `m_flippedX` and `m_flippedY` booleans of their
native record, on Revit 2024 to 2027 (1,820 of 1,820 doors and windows of
Autodesk's samples; on 2015 to 2023 the booleans now also appear on the
decoded Door and Window records, RE-616). No door or window is stored as
a reflection, so `m_opening_facing`, the stored transform's Y axis, holds
the hand flip only. For an element set in a plain wall rvt-rs binds, Revit's
own placement is the stored axes reversed where the two booleans differ:
exact on 653 of 653 doors and 626 of 626 windows of the open models and
Snowdon Towers (the two office files are one building, and the case where
the booleans differ is measured on three 2024 buildings, one 2025 door and
one 2026 house), and not on 49 of the 160 doors rvt-rs binds to no plain
wall, which disagree
(`reports/element-framing/RE-343-door-window-flips.md`).
**A door or window set in a plain wall is placed on Revit's axes** (#1447,
RE-347): its `IfcLocalPlacement` X is the stored X, reversed (with Y) where
the two flips differ, Z up, the origin unchanged; the box keeps its place in
the world (a quarter turn swaps its two sides) and the element says so in
`RvtElementRecordGeometry.PlacementAxesSource`. Before, rvt-rs wrote the
default axes on every door and window, which were Revit's on 115 of the 521
doors and 226 of the 540 windows it binds to a plain wall in the open models
(Measure run [42066757105](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42066757105) (kept: each model's `probe_score.txt` in the [file list][kept-14])). Now the rule is written for all 521 and 540, and
Revit's axes are the same on all of them, and on the 24 doors and windows of
the R2025 models (Measure run [42106711251](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42106711251) (kept: each R2025 model's `door_axes_vs_ifc.txt` in the [file list][kept-15]), head `c1a2a739`; the BIM4LCA office
files are one building). In the held-out models of 2024 to 2027 it is written
for 41 of 41 doors and 104 of 105 windows (the one other already had a
rotation of its own, which is Revit's) and none differs. Every door's and
window's body, and the opening it fills, is where it was in world
coordinates, as a saved mesh and as a record box, and its GlobalId, type
GlobalId and host wall are unchanged, on Core Interior, RE1 Architecture and
the two office files (`tools/re/placed_bodies_vs_base.py`, runs [42092391898](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42092391898)
and [42106731054](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42106731054); scored again in CI, on the same exports, by Measure runs [45074892701](https://github.com/DrunkOnJava/rvt-rs/actions/runs/45074892701) and [45074900834](https://github.com/DrunkOnJava/rvt-rs/actions/runs/45074900834) (kept: each model's `pairs/placed_bodies_vs_base.txt` in the [file list][kept-43] and the [box-body run's][kept-44])). A door set in a curtain wall, which rvt-rs binds to no wall since Revit's export
cuts it no opening, is placed the same way, reversed also where its curtain
wall's `m_isFlipped` is set (RE-474, #1494): 269 of 269 equal to Revit's on
the BIM4LCA office's four files and RE1 Architecture (Measure run
[43688985749](https://github.com/DrunkOnJava/rvt-rs/actions/runs/43688985749) (kept: each model's `probe_score.txt`, its rows with `"rule": true`, in the [file list][kept-16])). Another door bound to none, a roof-hosted door or window and a turned instance keep the default axes, which say
nothing of the direction they face; the origin is still the record box's
centre, more than 0.5 ft from Revit's on all 1,061 walled doors and windows
scored (#1465, RE-357): Revit's is the stored origin plus an offset that is
one value for every element of an `IfcDoorType` or `IfcWindowType` entity
(160 of 160), which revit-ifc keeps in the type's `StyleTransform` from the
instance that created the type and the file does not record; two of its axes
follow the element's own opening and the third does not, so no rule with 0
wrong exists (Measure run [42127619521](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42127619521) (kept: each model's `probe_score.txt` in the [file list][kept-17]),
`reports/element-framing/RE-357-door-window-origin.md`). On Revit 2025,
2026 and 2027 the same elements are held to the 2024 save by the same-project
check (`tools/re/bodies_across_saves.py`, run [42106711251](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42106711251) (kept: [2025][kept-18], [2026][kept-19], [2027][kept-20])): it compares 107,
79 and 65 doors and windows of `rac_advanced` and 17 each of `rac_basic` (of
them 66, 44, 31 and 14, 14, 14 not on the default axes), so two buildings,
each saved by three releases, exercise it; 28 and 42 the 2024 save places by
the rule are left on the default axes in the 2026 and 2027 saves of
`rac_advanced`, not scored
(`reports/element-framing/RE-347-door-window-placement-axes.md`).
**On Revit 2015 to 2023, doors and windows set in a wall take their stored
placement axes too** (RE-616, #1158; owner-approved split at Revit 2023):
on 2015 to 2022 a plain-wall opening reverses the stored X axis where its two
flips differ, while a door in a curtain wall keeps the stored X itself; from
2023 a plain-wall opening keeps that rule, while a curtain-wall door reverses
its stored X when exactly one of the two flips differing and the curtain wall
being flipped is true (both cancel), and is marked as placed from a stored host
as on 2024. Revit's own 2019, 2020 and 2023 IFC exports of `rac_basic` give
these axes on all 31 wall-hosted doors and windows in each save (16 exports);
Revit 2019's own IFC2X3 export of `rac_advanced` agrees on all 124 axes of 100
doors and 24 windows, including four flipped curtain-wall doors the former rule
turned. The two roof-hosted skylights stay on the default axes, as in 2024.
The owner's Revit 2017 and 2021 exports agree; there is no same-year 2022
oracle here, so 2022 is unverified. 2024 to 2027 are unchanged
(`reports/element-framing/RE-616-older-door-window-placement-axes.md`).
**Storeys on Revit 2024 are the Revit `Level` elements themselves, names
and elevations together** (#218, RE-24). A `Level` record carries the
same 88-byte element-record prologue with `OST_Levels` (−2000240) at
`+0x12` but no bounding box — it is a datum plane, so the record ends at
`+0x56` where a column's bbox marker would start. Of the 75 such records
on Core Interior, the #211 instance test (no container at `+0x32`,
placement kind `0xffffef7f` at `+0x42`) selects exactly **15**, which is
the number of `IfcBuildingStorey` Revit's own export writes. Each of the
15 owns exactly one name/elevation parameter block, framed the way RE-22
framed the `IFC Export As` overrides — the owning `ElementId` as a `u64`
at `value-0x47`, a 56-byte `0xff` sentinel run, three zero bytes, the
`u32` UTF-16 length, then the name; the elevation is an `f64` in feet 55
bytes past an 8-byte marker searched forward from the end of the name,
repeated 153 bytes later, both copies required to agree. All **15 of 15**
`(name, elevation)` pairs equal an `IfcBuildingStorey` `Name` /
`Elevation` in Revit's export exactly — `Basement 2` −40, `Basement 1`
−20, `Level 1` 0, `Mez 1-2` 15, `Level 3 / 4 / 4 - Wall Layouts 1 / 2 / 3`
at 31 / 46 / 61, `Level 6`…`Level 13` at 76 / 91 / 106 / 121 / 136 / 151 /
166 / 185.5 ft — including the four elevations #213 could not see because
no column stands on them. The names are *asserted* rather than joined:
the block is keyed by the Level's own `ElementId`, so the file states the
pairing. Recovery is all-or-nothing per file — a Level with no accepted
block emits nothing, and the whole set is discarded unless every Level
record owns exactly one block and no two levels share an elevation.
Both manifests gate `diagnostics.exported.storey_count` at 15,
tolerance 0, with `levels` inside the claimed surface, and both
OctetProof verdicts carry `entity_counts.IFCBUILDINGSTOREY` **and**
`storeys.IFCBUILDINGSTOREY` — the exact `[name, elevation]` set — on
which rvt-rs, IfcOpenShell 0.8.5 and IFClite 7.1.1 agree byte for byte.
**The element record names the Level that hosts it** (#219, RE-27), and
that is now the first join tried. The counted reference list at `+0x88`
— the same list RE-23 reads for a door's host wall — carries the host
`Level` as a plain ElementId slot, and it is accepted only when it names
exactly **one** of the fifteen recovered Levels. That restriction is not
a threshold: a Revit column or wall carries a base *and* a top
constraint and both are in the list, so all 344 `OST_Columns` records
that name a Level name two of them and resolve to nothing, keeping the
elevation join they already bind exactly on. Where both joins answer the
same element the two agree **537 of 537**, with 0 disagreements, which
is why the stated join runs first. Containment therefore moves **801 →
969 of 970**: all 256 columns, all 132 doors, all 6 windows, all 116
rooms, all 100 record-backed plates (`IFCSLAB` 80 of 80,
`IFCSHADINGDEVICE` 20 of 20) and 359 of 360 walls. The 46 plates that
used to sit 0.1667 ft below their level at the structural-slab /
architectural-topping interface, and the 6 windows whose record base is
a sill height 4.73 ft above their level, are exactly the elements a
named Level reaches and an inferred elevation cannot. What stayed unbound
was **one** wall, whose record names no single Level (RE-59 now binds it
through its base constraint); such an element is contained in the
**`IfcBuilding`** — "in this building, storey unknown" — where the
writer used to drop such elements into whichever storey came first,
which on this file put 71 elements, some of them at 185 ft, into
`Basement 2` at −40 ft. The 18 name-only `IFCSPACE` rows that used to
head the unbound list are gone: #90 / RE-29 replaced them with 116
record-backed rooms that each name their Level outright. The rooms are
the one part of this measured against the reference: each of the ten
Levels they name maps to exactly one `IfcBuildingStorey` of Revit's own
export, and the storey it maps to is the one that export aggregates the
room into, 116 of 116. On the BIM4LCA office, the 30 Areas carry no record
box. They are read from their partition chain records and aggregated into
their Levels' storeys as Revit's export aggregates them, 30 of 30 on each
file (RE-191), and drawn as the region their area boundary lines enclose
(RE-317). The other 853 bindings stay **NOT MEASURED**
against Revit's own `IfcRelContainedInSpatialStructure`.
The #213 column-derived path (`STOREY_ELEVATION_SOURCE_TYPES` =
`IFCCOLUMN`) survives as the fallback for files with no recoverable Level
records; its measurement stands unchanged, including the RE-22 finding
that admitting slab tops as an elevation source would buy −40 ft and
185.5 ft at the cost of 13 false elevations.
**The reference list also names the joins** (#238 / #239, RE-29). The
same counted list at `+0x88` that carries the type and the Levels holds
the ElementIds of the walls a wall is joined to, and of the walls that
cut a column. Two predicates on RE-26's solver — the trim candidate must
be named in this record's list, and it is tested for reach against its
*own* cut-back run rather than its recorded one — take wall ends from
**689 to 711 of 720** and wall bodies from **336 to 351 of 360** exact,
with 15 walls improved, 345 unchanged and **0 regressed**. The 9 ends
that remain are a **measured negative, narrowed**: one side of each of
two *true L corners* (one repeated on eight storeys) where neither run
continues past the meeting point and Revit cuts exactly one of the pair.
RE-127 (2026-09-28) reads which one from the lists of walls each wall is
joined to: the wall whose entry for the other is a run of consecutive
values is cut. Wall ends are now **720 of 720** and wall bodies **360 of
360** exact.
Nothing in the file ordered the two sides — the survivor is the thicker
wall once and an equal-thickness wall once, the higher ElementId once
and the lower once — so before RE-127 the solver cut both rather than
guessing, and the over-trim was recorded in
`reports/element-framing/RE-29-join-reference-list.md` §4
instead of being hidden. On columns the same list closes #239 outright:
the exported body is the record prism minus the untrimmed record prisms
of the walls it names, which is **256 of 256** exact at a worst residual
of 9.4e-13 ft (from 176 of 256 at 0.5833 ft). `difference_box` is
fail-closed — it answers only when the surviving material fills its own
bounding box exactly by volume, which is true on all 80 columns whose box
shrinks and false on all 69 interior slots, Ls and crosses — so a decline
never removes material Revit kept. The cut plan rectangles reproduce
Revit's own body-extent histogram exactly. Emitted product counts,
relations, storeys and the diagnostics sidecar are unchanged; the one
moving count is `IFCPROPERTYSINGLEVALUE` 9231 → 9311, the new
`JoinCutWallCount` provenance row per cut column. Substituting the
join-trimmed wall runs for the untrimmed ones scores 190 of 256, so a
wall runs its full recorded length into a column it cuts.
**A wall type is a record of its own, and every wall names exactly one**
(#88, RE-28). A `WallType` has the bbox-less RE-24 shape with a third
placement-kind value at `+0x42`, `0xffff8080`; eight `OST_Walls` records
carry it on Core Interior, of which Revit's export writes four as
`IfcWallType` and never places the other four. Replacing RE-26's
positional `references[1]` read with a *set* test — the single slot of
the reference list that is a wall-type record — is exact on **360 of
360** (against 356 of 360 positionally), needs no tie-break and declines
nothing, and the recovered distribution equals the export's own
`IfcRelDefinesByType` distribution exactly: 129 / 127 / 100 / 4. That
also closes #240 — the `18" Basement` slot reading `1851` where the
export's `IfcWallType.Tag` is `3897` was an **index artifact**, not a
second id space: the list is ascending and both ids are in it, with
`1851` a record of category −2009014 that is not a wall type at all.
**The join began in the library.** It ships as
`rvt::research::partition_type_records::unique_type_reference` with the corpus gate
`tests/iter_elements_typed.rs::core_interior_2024_wall_type_record_join`;
since #322 (RE-44) the emitted wall carries its type's name as the
element-record property set's `TypeName`.
**RE-28 left compound layer thicknesses unrecovered, and found this
corpus cannot witness them** (#88, RE-28 §4–§5; RE-53 and RE-58 below
supersede this). A 128 KiB sweep centred on each of the
four exported wall-type records finds **0** runs of consecutive `f64`
summing to that type's nominal width, and the two 6″ types have no
`0.5` ft hit anywhere in their span. More decisively, the reference
export is a **`ReferenceView_V1.2`** file carrying **0**
`IfcMaterialLayerSet`, **0** `IfcMaterialLayer` and **0**
`IfcMaterialLayerSetUsage`; all 360 walls associate to a single
`IfcMaterial` rather than a constituent set. #88's layer-thickness
criterion therefore has **no oracle on this artifact** — it can be
neither met nor refuted here — and closing it needs a layer-set-carrying
export of the same `.rvt` or an owner-supplied wall-type schedule. The
same work bounds materials: the
real carrier is a record family, **86** `OST_Materials` records in the
same bbox-less shape, a closed byte-derived set against the 102 the
string heuristic yields. RE-28 recovered no name from them; RE-58 names
78 of the 86 and RE-547 all of them. The element → material join is still
incomplete, and the manifest row stays `known_gap` (#34, #86).
**RE-53 (2026-09-23) found the layers** in the type's own element data,
not near its record, which is where RE-28 swept. On Core Interior each of
the four types is one layer by category. On Snowdon Towers, 42 of 42
types give Revit's constituent sequence, and the glTF export draws 2024
walls as their layers in their materials' colours
(`reports/element-framing/RE-53-wall-layers.md`). RE-58 writes them into
the IFC export.
**RE-54 (2026-09-23)** builds a 2024 wall's body from its stored location
line, which is its centreline, at its type's thickness, where the record
box does not already give it. Core Interior's walls are unchanged.
Snowdon's angled walls, which were their whole axis-aligned box, have
Revit's faces on 75 of 102 (`reports/element-framing/RE-54-wall-bodies.md`).
**RE-55 (2026-09-23)** reads the same wall line, orientation and layers on
Revit 2025: a house saved in 2024 and 2025 reads the same on all 50 of its
walls, and 2025 walls now get centreline bodies and layers
(`reports/element-framing/RE-55-wall-lines-2025.md`).
**RE-56 (2026-09-23)** reads a roof edge's slope and draws a 2024 shed roof
along it when its rise and thickness reproduce its recorded height
(`reports/element-framing/RE-56-roof-slopes.md`).
**RE-57 (2026-09-23)** draws floors, roofs and ceilings in the glTF export
and the viewer as their type's layers, stacked top first, where they add up
to the element's recorded height; every layer matches Revit's on Snowdon's
236 and Core Interior's 68 compared slabs
(`reports/element-framing/RE-57-slab-layers.md`).
**RE-58 (2026-09-23)** reads each material's name from its own data, by
ElementId, and the IFC export writes the layers of walls, floors, roofs
and ceilings as an `IfcMaterialLayerSetUsage` over an
`IfcMaterialLayerSet`, each layer with its material and thickness.
- Materials named: 219 of Snowdon's 220 and 78 of Core Interior's 86, and
  every one of RE1's, Projeto1's, `teste_export_2025`'s and the tutorial
  house's.
- Against Revit's own exports, the layer names are Revit's, in Revit's
  order, on 3,321 of Snowdon's 3,322 layers and all of Core Interior's
  and RE1's.
- The sets sit on Revit's bodies within 0.001 ft on 1,196 of 1,207
  Snowdon elements, 403 of 403 on Core Interior (88 before RE-91) and 15
  of 15 on RE1, whose
  2025 export writes the same four sets
  (`reports/element-framing/RE-58-material-layer-sets.md`).

Since #34, the IFC's material list on Revit 2024 and 2025 is those named
material records, each with its colour, rather than every material-like
string in the file: Snowdon writes 219 materials instead of 946, and Core
Interior 78 instead of 104. Every material Revit's own export writes is
among them, except two on Snowdon.

Core Interior's reference export is a Reference View file with no layer
set in it. There the layers are scored against the faces Revit's body
styles with each material. Its walls' single layers take their category's
material, and since RE-91 they carry the one the document's object styles
give walls, "Default Wall", as Revit's export does.

**RE-200 to RE-206 (2026-10-21)** read family instances', mullions',
curtain panels', off-centre columns' and walls' materials by name from the
native records and the family's own embedded document, not from byte
offsets (#355):
- a type whose map holds no material: the instance's own material
  parameters (RE-200);
- a mullion's or panel's type: `m_renderStyleId` (RE-201);
- an off-centre column: one layer of the first joined wall that overlaps
  it, on its side of the wall (RE-202, RE-205);
- rendered content (RPC, planting) is `<Unnamed>` (RE-202);
- a type's geometry map and a material's name: `m_geomTag2MaterialId` and
  `Material.m_name` (RE-203);
- `<Unnamed>` only where the family shows a visible form with no material
  (RE-204, RE-205);
- a layer taking its category's material, where the object styles are
  unset or not read (every 2025 file): the category's graphics style
  (RE-206).

Of the elements rvt-rs gives a material, all 5,134 on Snowdon Towers have
Revit's set (3,457 of 4,042 before), 71 of 71 on RE1 Architecture and 49 of
49 on RE1 Electrical. On the 22 R2025 models, 195 have Revit's set (24
before) and none another. Core Interior is unchanged. Elements whose
material was not read at all still got none until RE-548: 407 on Snowdon
(members, railings, stair flights), 12 slabs on Core Interior and a railing on
RE1 Architecture (`reports/element-framing/RE-200-…` to `RE-206-…`).

**RE-547 (2026-12-22)** reads each material's name, colour and transparency
from its own record, on Revit 2015 and later. The 47 files measured have one
for every material, where up to 146 of a file's had no name before, and all 210
that Revit's exports of 18 files style have Revit's colour and transparency
(`reports/element-framing/RE-547-materials-from-their-records.md`). A saved name that has a
colon is read from after its first one, as Revit gives it. **RE-548** adds
those of stairs' runs, landings and supports, of railings, and of floors, roofs and
foundation slabs whose layers don't fill their box, and **RE-550** gives a family
element the material of each of its solids, paint included, as Revit's export does.
With the three, 46,106 of the 46,237 elements that rvt-rs and Revit both export from 19
projects have exactly Revit's materials (99.7 %), where 43,061 had
(`reports/element-framing/RE-548-stair-and-railing-materials.md`,
`reports/element-framing/RE-550-materials-of-each-solid.md`).

**RE-570 (2026-12-23)** reads a material's appearance asset whole, and the textures in it: their
image names, size, offset, turn and repeat. It's in `rvt::research::native_appearance_assets`
and in no export, since Revit's own writes no textures and the images aren't in the file. On a
Revit 2019 project WallanceLee held it to their add-in's table: 17 of 18 uses of a texture have the
same image, size, offset, turn and repeat, and rvt-rs finds no image for the 18th
(`reports/element-framing/RE-570-material-textures.md`).

**RE-59 (2026-09-23)** contains an element whose record names two Levels,
its base and top constraint, in the base constraint: the higher of the two
at or below the record's base, else the lower. That is the storey Revit's
own export gives it on 650 of 650 such Snowdon records, 482 of 482 on Core
Interior and 7 of 7 on RE1. Core Interior now binds all 970 building
elements, each in Revit's storey. On Snowdon, 5,612 elements are in
Revit's storey (3,975 before) and 294 are on none (1,931 before). The
tutorial house, where 230 were on none (#365), leaves one railing
(`reports/element-framing/RE-59-base-constraint-levels.md`).
**RE-60 (2026-09-24)** places elements whose record names no Level:
- a railing takes the storey of the stair or ramp it names, which is
  Revit's storey on 73 of 74 Snowdon railings;
- any other element takes the Level its work planes carry, but only where
  that is also the highest Level at or below its base. That is Revit's
  storey on 161 of 161.

Snowdon now has 5,805 elements in Revit's storey and 102 on none
(`reports/element-framing/RE-60-hosted-levels.md`).
**RE-61 (2026-09-24)** names each layer set `Family:Type` as Revit does,
for example "Basic Wall:Exterior - Brick on Mtl. Stud". Revit stores no
system family name; a type with compound layers is a Basic Wall, Floor,
Compound Ceiling, Basic Roof or Pad by its category. The names equal
Revit's on all 1,210 Snowdon elements and on every Core Interior and
RE1 element
(`reports/element-framing/RE-61-system-family-names.md`).
**RE-62 (2026-09-24)** gives a curtain-wall part whose record names no
wall the curtain wall whose record box contains it. That is Revit's parent
for all 89 such mullions on Snowdon
(`reports/element-framing/RE-62-curtain-part-containment.md`).
**RE-63 (2026-09-24)** names walls, curtain walls, floors, ceilings, roofs
and railings `Family:Type:ElementId`, with `ObjectType` `Family:Type`, as
Revit's export names them. The system family is derived by RE-61's rule.
On Core Interior all 460 such elements carry Revit's name, and on Snowdon
every wall, curtain wall, ceiling and roof does
(`reports/element-framing/RE-63-system-family-element-names.md`).
**RE-64 (2026-09-24)** names three more kinds the same way. A curtain
panel that holds a basic wall takes the one layered wall type its record
names, and slab edges and ramps take their only system family. On Snowdon,
18 of 18 panel walls and 59 of 59 slab edges carry Revit's name, and both
ramps its `ObjectType`
(`reports/element-framing/RE-64-panel-walls-slab-edges-ramps.md`).
**RE-65 (2026-09-24)** names stairs `Family:Stair:ElementId` and their
runs, landings and supports after them ("Assembled Stair:Stair:620883 Run
1"), with `ObjectType` from each type's name and a flag in its own object
(Assembled, Cast-In-Place or Precast Stair, Monolithic or Non-Monolithic Run,
Stringer or Carriage). On Snowdon all 256 stair elements carry Revit's name
and `ObjectType`. On Revit 2025 the same names come from the stairs' native
records (RE-65 §6): on puzzbobb's five R2025 stair models every stair,
flight and stringer has Revit's name and `ObjectType` and a type object
with Revit's GlobalId, where none had either
(`reports/element-framing/RE-65-stair-names.md`). A stair type whose record holds its name where the read expects
parameter entries (`rac_basic`'s Precast Stair) takes its family and name
from its native record on Revit 2024, and the native read names
construction 2 `Precast Stair` on 2025 to 2027 (#2309, RE-65 §9).
**RE-491 (2026-11-19)** names the family of a landing whose type is
monolithic, `Monolithic Landing`, where only a landing of a type that is not
monolithic was named: on the eight BIM4LCA office and housing files (Revit
2024) 86 landings gain Revit's `ObjectType` and a type object, 86 of 86, and
`rac_basic`'s one landing the same family and type on its 2024 to 2027 saves.
The file does not hold the family words of a stair and its parts (the office's
files never hold `Monolithic Landing` as a word of its own, though Revit's
export of each writes it)
(`reports/element-framing/RE-491-monolithic-landing-family.md`).
**RE-622 (2026-12-25)** writes every name that Revit gives of itself, and no file
holds, in the language the file was saved in: the built-in families' (`Muro básico`),
and the words for a stair, a bar's shape, a model group, an assembly, a
sub-division of a toposolid and a Level. They were read from Revit in each of
its languages. A foundation slab is of the family `Foundation Slab` now, not
`Floor`, a gutter has its type, and a storey of a file older than Revit 2026 its
`ObjectType`. Revit's own property sets, with `--revit-property-sets`, keep
their English names
(`reports/element-framing/RE-622-built-in-names-in-every-language.md`, #2339).
**RE-499 (2026-11-28)** writes a Revit 2024 ramp the way Revit's export
does when that export makes it a container: an `IfcRamp` with no body,
whose first part is an `IfcRampFlight` carrying the ramp's body,
with Revit's own GlobalId, and whose other parts are the railings
the ramp generated. Which ramps are containers is read from each ramp's
runs (every run with both its side boundaries set), which separates all 14
ramps of the public corpus; the plain side rests on the BIM4LCA office
alone. The flight carries its type's name in its `Reference` sets, and in
`Qto_RampFlightBaseQuantities` its width and, where its body is a closed mesh
or one whose openings cannot move its volume by more than 1e-5 of it (all 20
BIM4LCA flights, equal to Revit's), its body's volume (#2186, RE-501). The
flight, or a plain ramp, is associated with the material its ramp type names,
or `<Unnamed>` where the type sets none: the same set as Revit's on all 20
BIM4LCA flights and on its 18 plain ramps (#2186, RE-502).
(`reports/element-framing/RE-499-ramp-flights.md`).
**RE-500 (2026-11-28)** draws a Revit 2024 door, window or lamp whose saved
parts are of see-through and other materials with its see-through parts in the
material their render style names and the rest as the whole element was drawn
before, opaque (a window's frame at full alpha), in the GLB, so its glass is
see-through and the rest is not, where the whole element took one material. On the BIM4LCA
files and Core Interior every window and lamp Revit draws with both kinds, and
69 of 73 and 70 of 72 such doors on the office's two files, read within 10 per
cent of the see-through area Revit's own export gives them; the housing's doors
read 9 of 17, its 7 UO-5 doors being record boxes whose saved graphics pass the
default graph value budget. The IFC export is unchanged
(`reports/element-framing/RE-500-glass-parts.md`). **RE-546 (2026-12-22, contributed
by WallanceLee)** does the same on Revit 2019 and 2020, where `--saved-meshes` draws such
an element from its saved mesh: on two projects all 59 windows, 8 doors and 9 lamps read
within 1 per cent
(`reports/element-framing/RE-546-saved-face-styles-2019-2020.md`).
**RE-555 (2026-12-23, contributed by WallanceLee)** draws every part of a
Revit 2019 or 2020 saved body in the material its face's render style names, on
every kind of element, where RE-500 and RE-546 split only a door, window or
lamp that is both see-through and opaque. On the two files measured, the
elements whose every material area equals Revit's go from 1,811 to 5,898
(2019) and 443 to 513 (2020), and the GLB grows by 0.40% and 0.09%. Revit 2024
keeps RE-500's rule; the IFC export is unchanged
(`reports/element-framing/RE-555-saved-body-face-materials.md`).
**RE-509 (2026-12-06)** writes a railing whose saved mesh is not drawn with
no body, where it was its record box: the 8 such railings measured (the BIM4LCA
office's `KAI-6`, the R2025 spiral stair's 2, Snowdon Towers Architectural's 5)
had boxes holding 0.04% to 3.5% of Revit's body, and each stair holding one was
66 to 277 times Revit's volume, now 79% to 89% of it where its other parts are
drawn. A railing whose mesh is drawn is unchanged: Revit's body of a railing is
its own mesh, which already places its rails, within 1% on 35 of the office's 41
(`reports/element-framing/RE-509-railings-without-a-box.md`).
**RE-510 (2026-12-06)** reads the native records of Revit 2011 to 2014,
and their saved parameters. Five things stopped them: a schema of 2008 to
2013 has no GUID list after a class, the element table's identifier source is
a shared object before 2015, an Element of 2008 to 2013 has up to five more
fields, 2008 to 2011 have no extensible storage, and Revit 2011 writes its
partition segments with no class tag. On nine local files of 2011 to 2014
every record group frames as on 2015 to 2017 and 98.7 to 99.4 per cent of the
graphs decode; the 2013 `rac_advanced` sample's 59,683 saved parameter values
equal its 2015 save's. `rvt-elements` and Python give these files' elements
their saved parameters; the default export is unchanged. Revit 2008 to 2010
store a partition as one gzip member with no record channels, which RE-511
below reads (`reports/element-framing/RE-510-native-records-2011-2014.md`).

**RE-511 (2026-12-06)** reads the native records of Revit 2008 to 2010. A
partition of these releases is one gzip member holding its channels'
sections one after the other, channels 101, 102 and 103, framed as from
2011 on, with no id on 2008's channels 102 and 103, whose records are
channel 101's in the same order. On the four local files held, all 10
partitions frame, 98.7 to 100 per cent of the graphs decode, and every
decoded graph names its record's id. `rvt-elements` and Python give their
elements their saved parameters, with no later save of these models to
check the values against; the default export is unchanged
(`reports/element-framing/RE-511-native-records-2008-2010.md`).

**RE-66 (2026-09-24)** reads a railing type's name from its type object
when the type has no element data. On Snowdon all 131 railings now carry
Revit's name, up from 101
(`reports/element-framing/RE-66-railing-type-names.md`).
**RE-67 (2026-09-24)** names model text "Model Text:<type>:<ElementId>":
its list names a text type, a type object that frames a font after its
name. On Snowdon all 7 model texts carry Revit's name
(`reports/element-framing/RE-67-model-text-names.md`).
**RE-68 (2026-09-24)** places the Snowdon elements RE-59 and RE-60 left on
no storey. A multistory stair takes the Level its base sits at, and its
railings follow it. The parts of a nested light fixture follow the fixture.
Slab edges, light fixtures, wall sweeps, generic models, hardscape and
stairs take the storey their base elevation gives, as every class does since
RE-553. 97 of the 102 are now on Revit's storey and none is on a wrong one
(`reports/element-framing/RE-68-remaining-storeys.md`). Its addendum
(§6, #369) places the 4 plumbing fixtures left over: they take the Level
their Level objects carry, as Revit does, whatever their base elevation
gives. On Snowdon 5,949 elements are on Revit's storey, 1 on no storey.
**RE-69 (2026-09-24)** names wall sweeps "Wall Sweep:<type>:<ElementId>"
from the one type object their record names, and names a sweep of a wall
type's own structure by its ElementId, as Revit does. On Snowdon all 258
wall sweeps carry Revit's name
(`reports/element-framing/RE-69-wall-sweep-names.md`).
**RE-70 (2026-09-24)** reads which wall runs through a butt join from the
walls' own join lists: the wall that names the other runs on to its far
face, and the other stops at its near face. They never contradict a joint
Revit's export draws cleanly on Snowdon Towers (212 of 212 decided ends),
nor the record box at 1,110 axis-parallel ends on five 2024 and 2025
files. Between single-layer walls the body now ends there, which gives 8
more Snowdon walls both of Revit's ends and makes none worse. Layered
joins, which Revit cleans layer by layer, keep their ends, but every
decided end, layered or not, names its partner wall and whether it runs
through, in the IFC and in the viewer's element panel
(`reports/element-framing/RE-70-wall-join-lists.md`).
**RE-71 (2026-09-24)** draws layered walls' corners layer by layer: the
layers nest like concentric Ls, the through wall's layers reaching the
outer edges of the other wall's and the stopping wall's their inner edges.
Where both walls show the same layers in the same order and share their
base and top, the wall's body is that staircase. On Snowdon Towers 516 of
976 axis-parallel walls have both of Revit's ends (346 before) and 3,925 of
5,634 layer ends match Revit's body (3,078 before). A few such joints
Revit draws as clean butts, which nothing read predicts: 16 layer ends on
Snowdon get worse. One RE1 wall does too, but RE1's export writes each wall
as one rectangle and cannot show layered ends
(`reports/element-framing/RE-71-layered-wall-joins.md`).
**RE-72 (2026-09-24)** reads the curtain grid a panel lies on, whose own
data names its curtain wall, and exports panels that hold a basic wall as
`IfcCurtainWall` with their body, as Revit does. On Snowdon all 2,075
curtain parts Revit aggregates have Revit's whole and all 60 curtain walls
match Revit's (`reports/element-framing/RE-72-curtain-grids.md`).
**RE-625 (2026-12-25)** does the same on files from before Revit 2024. There a
wall in a panel's place was left out, and the curtain wall around it was drawn
wrong. On BIM-Speed's Vitoria from Revit 2018 all four have the GlobalId, name,
type name and parent of the file's own export, and the class and shape of the one
that Revit 2024 makes of it (local only). On the building's later save, which is
held out, there are three, all with Revit's shape. No other export of the
reference models changes, so this rests on one building
(`reports/element-framing/RE-625-panel-walls-before-2024.md`).
**RE-73 (2026-09-24)** draws T joints: a wall that ends part way along
another stops against it layer by layer, each layer passing the other
wall's layers of lower priority and stopping at the first of equal or
higher priority, and a single-layer wall stops at the face. On Snowdon
Towers 280 of 313 measured T ends are right in every layer, 675 of 976
axis-parallel walls have both of Revit's ends (516 before) and 4,290 of
5,634 layer ends match Revit's body (3,925 before). Revit draws some T
joints as a clean stop at the face, which nothing read predicts, and 13
Snowdon walls lose an end they had. Against RE1's export, which writes each
wall as one rectangle, 3 of its 7 do
(`reports/element-framing/RE-73-wall-tee-joins.md`).
**RE-74 (2026-09-24)** ends walls that meet at an angle on slanted lines:
RE-70's, RE-71's and RE-73's joins apply at 45 to 135 degrees, each layer
ending where its two edges meet the other wall's line. On Snowdon Towers
34 of 102 angled walls have both of Revit's ends (18 before) and 689 of 976
axis-parallel walls (675). Every angled L join drawn is right along every
layer edge, and 18 of 22 angled T joints; one wall gets worse
(`reports/element-framing/RE-74-angled-wall-joins.md`).
**RE-75 (2026-09-25)** draws curved walls along their arc. The record RE-49
reads as a line is an arc where the `u64` before it is 1, with its angles,
axes, radius and centre. On Snowdon Towers the 24 curved walls Revit draws
with an arc axis have Revit's centre and radius, and each is now the ring
sector its arc and thickness make: faces Revit's on 23 (0 before), and a
median footprint overlap of 0.95 (0.03 before). Their ends are not yet
trimmed at joins (`reports/element-framing/RE-75-curved-walls.md`).
**RE-86 (2026-09-27)** draws tapered walls. A wall type stores three face
angles after a fixed frame (`u32 2`, eight zero bytes, `f64` 0.7, a count
of 3), and a wall whose orientation word is 2 is tapered by them. On
Snowdon Towers every such wall Revit tapers leans its exterior face by the
type's 10 degrees and keeps its interior face vertical, and is its type's
thickness about its line at the top. Each is now that cross-section along
its line: 19 of the 20 within 0.001 ft of Revit's body across the wall at
five heights (none within 0.1 ft before), and 24 walls better in the GLB,
none worse (`reports/element-framing/RE-86-tapered-walls.md`).
**RE-213 (2026-10-24)** reads the same face angles on Revit 2025, which
frames them with twelve zero bytes after the `u32 2` instead of eight. On
Snowdon Towers saved by Revit 2025, 19 of the 20 walls Revit tapers are within
0.001 ft of its body across the wall (none within 0.1 ft before), and 24 walls
are better in the GLB, none worse
(`reports/element-framing/RE-213-tapered-walls-2025.md`).
**RE-87 (2026-09-28)** reads a family instance's transform: twelve `f64` in
its data, a 3 x 3 rotation stored row by row and its origin. On Snowdon
Towers, of the 1,956 upright transforms in Revit's export, 1,951 point X
along Revit's placement X, against it or square to it (the 5 others are
walls); RE1 Architecture's 49 all do. A family instance turned off the
model's axes is now the rectangle at its angle whose box is its record box:
all 181 turned Snowdon instances are closer to Revit's body along their own
axes (median 1.47 ft off before, 0.48 ft now), and the openings of the 27
turned doors and windows are Revit's width along them
(`reports/element-framing/RE-87-instance-transforms.md`).
**RE-88 (2026-09-28)** gives walls whose body is not a layer set their
layers' materials as Revit's export does: one layer its `IfcMaterial`,
several an `IfcMaterialConstituentSet`, exterior first, a material's k-th
occurrence named " (k)". That is Revit's association on every Snowdon wall
rvt-rs writes a layer set for (143 of 143, 823 of 824); 95 of the 111
walls that had no material now have Revit's, none a different one,
including walls whose data does not place them
(`reports/element-framing/RE-88-wall-materials-without-layer-sets.md`).
**RE-89 (2026-09-28)** cuts a window's opening in a tapered wall as Revit
does: a vertical box the host type's thickness deep, centred on the
window's own origin (RE-87). All 20 such windows on Snowdon Towers now have
Revit's opening across the wall (none before)
(`reports/element-framing/RE-89-tapered-wall-window-openings.md`).
**RE-91 (2026-09-28)** reads each category's material from the document's
object styles (`i64 BuiltInCategory · ff×8 · u32 1 · ff×8 · u64
material`). Where the Walls entry is set, a wall layer taking its category's
material takes it: Core Interior's 356 such walls carry "Default Wall", as
Revit's export does, and its layer sets go from 88 to 403
(`reports/element-framing/RE-91-category-material.md`).
**RE-92 (2026-09-28)** reads a stair run's StairsRun record (seven
`f64`, a `u32` top riser index, then centre mark, begin with riser and
end with riser flags). "End with Riser" is 0 on exactly the three
Snowdon runs with one riser line more than risers, which are now drawn
ending with a tread. Monolithic runs are drawn as one cast body. 38 of 43
Snowdon flights are drawn as their steps (34 before), and the 4 added
equal Revit's geometry but for one nosing edge
(`reports/element-framing/RE-92-stair-run-ends.md`).
**RE-93 (2026-09-28)** reads a type's length parameters from its value
block (`f64 · ff×8 · i64 parameter`). Revit's export cuts a window's
opening its type's Width by Height, centred on its origin, from 3.0 ft
above it, which is the type's Default Sill Height where the type stores
one. 56 of Snowdon's 68 windows now take that opening, each within
0.001 ft of Revit's (none before), and their `OverallWidth` /
`OverallHeight` (`reports/element-framing/RE-93-window-openings.md`).
**RE-94 (2026-09-28)** cuts a door at its type's Rough Width by Rough
Height where its body is Rough Height tall, which on Snowdon is exactly
the 57 doors Revit cuts that way; 54 now match Revit's opening within
0.001 ft (none before), and all 57 carry Revit's `OverallWidth` /
`OverallHeight` (`reports/element-framing/RE-94-door-openings.md`).
**RE-96 (2026-09-28)** reads a sketch line's arc, stored in RE-75's arc
layout without the marker a curved wall's has, and keeps an arc outline
only where it spans its element's record box. On Snowdon Towers 149 of
199 slabs carry an outline (132 before), and 87 match Revit's area
within 0.1% (73 before)
(`reports/element-framing/RE-96-sketch-arcs.md`). Its addendum reads a
sketch with a quarter arc from its curves, where RE-25's box solve had
closed it with the arc's chord: the BIM4LCA office's roof 1461758 then has
Revit's outline, its two 9.6 ft corner arcs included (#824).
**RE-97 (2026-09-28)** takes a sketch's lines from its Sketch element's
curve list, which names the sketched element, where a line's own owner
reference names another element after an edit. 176 of Snowdon's 199
slabs and all 20 roofs carry an outline, and 102 slabs match Revit's
area within 0.1%
(`reports/element-framing/RE-97-sketch-curve-lists.md`).
**RE-98 (2026-09-28)** gives ceilings their sketch's outline, as roofs
have: 66 of Snowdon's 68 ceilings and all 6 of RE1 Architecture's match
Revit's outline within 0.1% of its area (50 and 5 before)
(`reports/element-framing/RE-98-ceiling-outlines.md`).
**RE-99 (2026-09-28)** cuts shaft openings from the floors, roofs and
ceilings within their height, where the shaft lies strictly inside the
outline. Their sketches' crossing diagonals (the X Revit draws in plan)
are left out. On Snowdon 7 elements take a shaft void, all closer to
Revit's area (`reports/element-framing/RE-99-shaft-openings.md`).
**RE-100 (2026-09-28)** reads a full-circle sketch line (tag `04 00 08 00`,
the arc layout with both angles 0), which gives round shaft 903725 its
outline; 154 of Snowdon's slabs now match Revit's area within 0.1%
(`reports/element-framing/RE-100-sketch-circles.md`).

**RE-508 (2026-12-06)** reads a family file's own types and their parameter
values from its records (#1189). The family's own `Family` record holds a
`FamilyTypeTable` with each type's name and its parameter slots, a slot read
from the field its definition's storage type names; the family's
`FamilySymbol` records are its nested families' types. `rvt-info` lists them
(`family_type_records`) beside the `PartAtom` table, and on Autodesk's sample
family of every release 2016 to 2027 (the phi-ag corpus; the 2027 file local
only) and 11 other families and templates of 2015, 2020 and 2025 (local only)
every type PartAtom lists is read, 59 in all, and all 279 of the values
compared equal PartAtom's at its precision. Built-in slots have no definition
in the file and are not read; nothing is measured yet against Revit's export
of a family placed in a project, which W3 asks for. The native preamble no
longer refuses those families: their increment tables open with the
template's increments, which count no episode and forward to the first
stored one, and a 2015 template chains 236 redirects, beyond the old bound of
128. So a family's elements get their saved parameters where every 2016 to
2027 Autodesk family said `saved-parameters-unread`, and the IFC of all 28
family and template files read is unchanged
(`reports/element-framing/RE-508-family-types-from-records.md`).

**`rvt-elements --all` (2026-12-23, #2468)** lists every element saved in the file, whether or not
it becomes something in an export, on Revit 2015 to 2027: its ElementId, `UniqueId`, class,
level, phases, owner and design option. On 49 files of 2015 to 2027 the list has each of the
1,024,934 elements their `Global/ElemTable` declares, once. All 34,897 elements that Revit's own
exports of eight projects name in a `Tag` are in it, and on the 34,103 that Revit writes in one
piece the GlobalId is the one the `UniqueId` gives. An element in a partition over the limits the
file was opened with is counted in a warning. `elements::saved_elements_lossy` and `_strict` and
Python's `saved_elements()` give the same.

**RE-207 (2026-10-22)** lists each element's saved parameters in
`rvt-elements` and Python's `decoded_elements()`, on Revit 2023 to 2027
files (#35; 2015 to 2022 since RE-281, experimentally). They are read from the element's native record: its typed
parameter sets, the family slots of its own `FamilyParams` that a
definition resolves, and the native fields read as built-in parameters,
each named by the file's own definition (family, shared, project and
global parameters). A family instance's type adds the type parameters the
instance does not hold. On the BIM4LCA office every parameter named
`<set>.<property>` holds the value Revit's export writes for that property
on the element, 7,606 of 7,606 as built and 7,592 of 7,592 at building
permit, and on the R2025 models a window's `FireRating` is its type's `Fire
Rating`, 18 of 18 (`reports/element-framing/RE-207-element-parameters.md`).
Built-in parameters had no name (the built-in catalog is not shipped,
#255), a family's built-in slots such as a window type's Width were not
resolved, and nothing new was written to IFC; RE-515 below names some.

**RE-515 (2026-12-05)** names the built-in parameters rvt-rs reads that
Revit's own export names (#1962). The file holds no definition for a
negative id, so each built-in value is paired, by Tag and by value, with the
properties of Revit's IFC export with "Export Revit property sets", and an id
is named only where one property is its best match, contradicted on at most
5% of its records, told apart from the runner-up by a record, and (unless a
text) matched on two values or more; an id Revit names differently by
element class, or whose values equal another id's everywhere, is not. On
puzzbobb's 19 Revit 2025 models and Autodesk's Snowdon Towers HVAC and
Architectural (2025, local only), 46 of the 549 ids and slot fields read are
named (`src/research/builtin_parameter_names.rs`; 49 matched, and three whose saved
value is not Revit's on some elements are left out): 28 of them with a family slot field,
whose holding field (`m_value`, `m_int`, `m_str`) is the one Revit's export
showed, so a window type's Width (−1001301) and Height (−1001300) are read
from `m_value`, 88 and 93 types with Revit's value and none contradicted.
`rvt-elements`, Python and the viewer give them their name and, for a
length, area, volume or angle, the SI value; `rvt-ifc --revit-property-sets`
writes them in the set and on the IFC classes Revit's export showed them in.
Properties equal to Revit's: Snowdon Architectural 59,625 → 76,364, HVAC
50,173 → 53,842, the R2025 models 2,502 → 3,086, whose 84 more that differ
are Revit 2025's 1/304.8² lengths
(`reports/element-framing/RE-515-builtin-parameter-names.md`). Built-ins
rvt-rs does not read, or that the exports do not tell apart, have no name.

**RE-256 (2026-10-27)** gives a wall, floor, ceiling and roof its type's
saved parameters after its own in the same lists, through the member its
native record names its type in (`m_WallAttributesId`,
`m_floorAttributesId`, `m_ceilingAttributesId`, `m_roofAttributesId`). On
Snowdon Towers every such value Revit's export writes on the element's type
object is Revit's: type name, assembly code, type mark and walls' fire
rating, 4,297 of the 4,314 Revit writes (the 17 left are stair landings,
which name no type this way)
(`reports/element-framing/RE-256-system-family-type-parameters.md`).

**The viewer's saved parameters (#35, 2026-11-05)**: selecting an element
lists the same saved parameters in the info panel, instance and type apart,
named ones first and the nameless ones behind a fold that groups them by why
they have no name (#255; RE-515 names some built-ins since), each row saying in words where its parameter is
defined. The `savedParameters` binding reads them for the selected element
only, in a worker of its own that ends with the answer, so the open is not
changed and nothing of the file stays resident. Nothing is requested once the
first file is open: both workers are bundled into the page and start from blob
URLs (the page's `worker-src` gained `blob:`, `docs/viewer-privacy-posture.md`),
the decoder's glue is a static import, and the compiled wasm the first open's
worker hands over serves the next open, the reads and the main thread's IFC,
plan and CSV exports, so a page taken offline after the load still reads,
exports and opens the file again. The Parameters row of File Status no longer says the rest are
still to be decoded: it counts the values written to the IFC property sets and
points to the panel. The panel says so when a file is of a release outside
Revit 2015 to 2027, when one of 2015 to 2022 is read only experimentally
(RE-281), when an element has no saved parameters and when a read failed. A
read has taken 0.74 to 1.04 times the open's wasm memory, rising with the file,
so a selection is read on its own only while the wasm memory the page holds is
at most 1 GiB (nothing above the office's 910 MiB is measured) and asks first
above that, saying that clicking may close the tab; after a read has run out of
memory the file is read only when asked. The page keeps each element's answer,
up to 64 and the least recently selected going first, until a file is opened
again. `viewer/tests/parameters-row.spec.ts` holds the panel's entries for an
element to the entries `rvt-elements` prints for the same ElementId, whole, on
Einhoven and on Core Interior. Viewer tests run [42125048710](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42125048710) (kept: the [log lines][kept-41] that print the figures of Einhoven, Core Interior and the office, its 927 MiB cap included) on head 3146f14e (CI runner, WASM without LTO): all 37 of
Einhoven's tree elements were selected, 28 with parameters (369 entries, 332
instance, 37 type, 8 named) equal to `rvt-elements`' and 7 with none showing
the empty state; a read took a median of 153 ms (most 210 ms) in 17 MiB of wasm
memory, the open's worker 23 MiB. On Core Interior four elements match, each
read 1.5 to 1.9 s in 275 MiB (the open: 326 MiB, 17.3 s). On the BIM4LCA office
(62 MiB), not compared with `rvt-elements`, a selection read on its own: 8
entries in 3.9 s in 943 MiB, the open's worker 910 MiB (66.6 s), and the page
then kept 2 answers, 4,654 characters of JSON. Under a V8 cap of 927 MiB of wasm
memory, between the office's open and its read, a read really runs out of
memory and the file is read only when asked from then on. The page's one
script is 40.27 kB larger (8.65 kB gzipped) than in the build of d1de8adf (kept: the two builds' size lines, [this run's][kept-41] and [run 42109657349's][kept-42]),
mostly because the glue and the two workers it fetched later are inside it. The release-outside-the-range and
experimental-release states are measured with the worker's answer replaced, as
no such file is in the viewer's job.

**RE-210 (2026-10-22)** adds `rvt-ifc --revit-property-sets` (#35). It
writes each element's named saved parameters (RE-207) as Revit's exporter
does with "Export Revit property sets", following revit-ifc's
`Release_25.x.x` branch: one set per parameter group, named for the group,
the type's on its type object (or on its elements with `(Type)` added where
it has none), the IFC group left out, one parameter per name in a group,
and each value by its storage and spec, air flows, pressures, powers,
voltages and currents in SI units. Against Revit 2025's export of
Autodesk's Snowdon Towers HVAC with "Export Revit property sets" (measured
locally, not committed), all 28,906 properties written (counted per
element) are in the set of the same name, on the element or type object of
the same Tag, with Revit's value; Revit writes 79,907 more, nearly all
built-in parameters. On Snowdon Architectural, 58,346 of 58,733 are: 369
more are in sets Revit names with `(Type)` on 13 of its type objects, as
the order of its export has it, and 18 are curtain panels' type category,
written before. Against the exports with Revit's property sets of
puzzbobb's 19 Revit 2025 models, which Measure scores in CI (run
[41636859789](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41636859789) (kept: each R2025 model's `revit_property_sets_vs_ifc.txt` in the [file list][kept-21])), 2,502 of the 2,646 properties written are Revit's: 126 differ,
as Revit's export writes a window type's sill height and its nested
families' lengths at 1/304.8² of their value, and 18, a stringer type's, are
in no set Revit writes there. On the BIM4LCA office as
built, `FireExit` in `Identity Data` equals Revit's `Pset_DoorCommon` and
`Pset_WindowCommon.FireExit` on 498 of 498 doors and windows
(`reports/element-framing/RE-210-revit-property-sets.md`). Built-in
parameters, enumerations and other specs are left out, and the sets keep
rvt-rs's own GlobalIds.

**RE-215 (2026-10-24)** gives each door and window on Revit 2024 and 2025
whose symbol cuts an outline the `OverallWidth` and `OverallHeight` Revit's
export writes: the extents of the outline the symbol that draws it cuts in
its host, read from that symbol's `m_pCutLoops`. The instance names that
symbol in its `InstanceInfo.m_symbolId`, and it is its own where the
instance's parameters size the family. Equal to Revit's on 138 of 138 doors
and windows on Core Interior (its six windows had `$`), on RE1
Architecture's 4 doors with one and on the R2025 models
(`reports/element-framing/RE-215-symbol-cut-loops.md`). On the BIM4LCA
office, 187 of its 269 doors cut one and have Revit's sizes. **RE-218
(2026-10-25)** sizes a door or window whose symbol cuts no loop by its record
box, along its own X axis and through its height, where its element record
names a wall or a curtain wall: all 269 of the office's windows and 71 more
of its doors now have Revit's `OverallWidth` and `OverallHeight`, and so
does RE1 Architecture's curtain-wall door. Its addendum sizes one whose
record names no wall along its own Y axis, as revit-ifc measures the
height of a family no wall hosts: 266 of the office's 269 doors are then
Revit's, and two are 0.1137 ft wider than Revit's
(`reports/element-framing/RE-218-box-sizes.md`, #810). **RE-318
(2026-11-03)** takes the width of such a door or window from the lines of no
category in its symbol's saved graphics, the edges of the boxes that bound
its forms, hidden forms included, ahead of the record box's: the two wide
doors are wall hatches whose 90 degree type hides the 180 degree leaf Revit's
width includes, and the office's doors and windows then all have Revit's
`OverallWidth` (268 of 268 doors Revit sizes, 269 of 269 windows as built; 268
and 265 at building permit). It fires only where the record box sized the
door or window before: of the other measured models only RE1 Architecture's
curtain-wall door, whose width is unchanged. One building's families, and
what the boxes are is inferred from Revit's widths
(`reports/element-framing/RE-318-symbol-wire-width.md`).

**RE-216 (2026-10-24)** gives a family instance whose element data sits in
two partitions, with transforms that disagree, the copy its current record is
in instead of no transform. That opens Core Interior's last 8 doors as Revit
does: all 132 of its door openings are within 0.001 ft of Revit's
(`reports/element-framing/RE-216-current-instance-copies.md`). Its
addendum does the same for a sketch's lines, its curve list and its slab's
box: the BIM4LCA office's permit-stage slabs 1384047 (a box before) and
1474132 take Revit's outline, 61 of 63 slabs then. Walls keep dropping
disagreeing copies, as their current copy misses 7 of Core Interior's
walls by 0.333 ft (RE-216 §8).

**RE-217 (2026-10-24)** draws a Revit 2025 stair run as its treads and
risers. RE-52's and RE-92's byte anchors are absent on 2025, so its sketch,
riser height and ends are read by member name from its native records
(`StairsRun`, one `StairsTreadInfo` per tread, its `StairsRunType`), with
puzzbobb's `m_endWithRiser` (#357), and its run type from its element
record, as on 2024, which is Revit's on all 75 runs measured. On
puzzbobb's R2025 stair models 13 and 14 each flight now has Revit's volume
and every vertex of Revit's body lies on rvt-rs's, and so do the riserless
run (15), drawn as its separate treads, and the monolithic one (16); the
monolithic spiral run (17) keeps its box
(`reports/element-framing/RE-217-stair-runs-2025.md`). Its addendum draws a
monolithic run with upright risers and no nosing as RE-92 draws one with
slanted risers: model 16's flight then has Revit's volume. A second
addendum cuts a monolithic run's underside where Revit does: at its
`m_extendBelowBase` below its base where it starts at its stair's base, not
at all where it starts on a landing. On the BIM4LCA office 34 of 35 flights
then have Revit's volume, with every vertex of Revit's on rvt-rs's. The
office's spiral run is drawn as its 18 treads, each an extrusion of two
arcs about the spiral's centre and two lines, as Revit writes it, from
the centre, radii and angles its treads' native records hold: Revit's
volume and height (RE-217 §11). A third addendum gives each flight the
predefined type its treads' `m_runType` names, `STRAIGHT` or `SPIRAL`:
Revit's on all 35 office flights of each file and on the 5 R2025 stair
models, where none had one (#323). A fourth gives each stair the
predefined type its runs and landings make, by revit-ifc's rule: Revit's
on all 16 stairs of each office file, where 2 had it, and on the 5 R2025
stair models, and ten more office stair type objects then take Revit's
GlobalId (RE-217 §12).

**RE-214 (2026-10-24)** draws a monolithic stair landing on Revit 2024 as
its slab instead of a box the height of its storey. Its outline is the
lines at its top in its own data, joined straight across where its flights
meet it; its top is `StairsLanding.m_baseElevation`; its thickness is its
landing type's `m_thickness`, the type its own element record names. On
the BIM4LCA office all 21 monolithic landings on each file are slabs with
Revit's top and outline, and the office's slab outlines within 0.01 ft of
Revit's go from 40 to 60 of 63. Revit's underside also follows a flight's
soffit where the flight meets the landing, drawn flat until 2026-12-21, when
the slabs were 100.4% to 104.7% of Revit's volume
(`reports/element-framing/RE-214-landing-slabs.md`). Its addendum draws the
office's one landing that is not monolithic, beside its spiral run, as the
tread it is: its native outline loop, arc and all, one run tread thick,
Revit's body to 0.0000022 ft (RE-214 §7).

Since 2026-12-21 (#2258, by shifatrHtH) the underside of a monolithic landing
follows the soffits of the two straight flights that meet it. All 51 such
landings of the four BIM4LCA office files are Revit's body, to 0.000004 ft in the
written IFC, and no other model Measure reads has one. A landing met by another number
of flights, or whose joined shell does not close, keeps the flat underside.

**RE-220 (2026-10-25)** gives the project, site and building the
GlobalIds the file stores, which Revit's export writes: under the project
information's IfcGUID parameters on BIMcollab's Revit 2015 example, and as
a triple related as revit-ifc's fake ElementIds -16, -15 and -14 relate
them on the BIM4LCA office. All three are Revit's on those three files,
where none were, and the 2015 example's five storeys take their stored
values, Revit's. A file that stores none keeps generated ones: the GUID
Revit derives them from is not found (RE-459 finds it: the project's own GUID in
the header of `Global/History`)
(`reports/element-framing/RE-220-stored-global-ids.md`).

**RE-221 (2026-10-25)** draws a column whose type is a square hollow
section as that section, rounded corners and all, where it was a solid
box. The section's outside, wall and corner radius are the family's own
parameters `b`, `Ht`, `t` and `kr`, named by their `ParamElemFamily`
records; the profile is written as Revit writes it, an
`IfcArbitraryProfileDefWithVoids` over `IfcIndexedPolyCurve`s. On the
BIM4LCA office all 79 such columns as built and 55 at building permit are
Revit's body, vertices within 0.001 ft and volume within 0.0001. A
rectangular or turned hollow section, or one whose family names its
parameters otherwise, keeps its box
(`reports/element-framing/RE-221-hollow-section-columns.md`).

**RE-222 (2026-10-25)** reads a wall's T joints from its native record: where
another wall meets a wall's end with its middle, the body stops half that
wall's thickness short, as Revit's does on 315 of the BIM4LCA office's 396
such ends against 289 for the join lists. A wall the partition data gives a
line but no orientation (13 of the office's 17 US-1 exterior walls) takes the
native record's word and flip, which equal the partition data's on every wall
that has both, and is drawn from its centreline and in its layers. On the
office as built 428 of 607 walls now end where Revit's do (412 before), and
22 more walls carry Revit's layer set and layer bands; at building permit
377 of 589 (374) and 32 more. Core Interior, RE1 and the R2025 models are
unchanged. A corner rule from the join order and the native line for walls
whose copies disagree were measured and are not used
(`reports/element-framing/RE-222-wall-native-joins.md`).

**RE-223 (2026-10-25)** reads a wall type's core from its native
`CompoundStructure` (`m_numShellLayersExt`, `m_numShellLayersInt`). At a T
joint a layered wall's core now runs through the other wall's layers outside
its core and stops at that core, as Revit's does, where RE-73's layer
priorities stopped it at the face of partition walls whose layers are all
marked structure. On the BIM4LCA office as built 482 of 607 walls end where
Revit's do (428 before), and 422 of 589 at building permit (377); Core
Interior, RE1 and the R2025 models are unchanged
(`reports/element-framing/RE-223-wall-tee-cores.md`).

**RE-322 (2026-11-03)** reads a wall's end at a corner of three or more walls
from the order its native record lists the walls of the join in. Once the
walls that do not overlap it in elevation are left out (the list also names
the walls on other storeys that end at the same point), an earlier wall wins:
a wall stops at the near face of the perpendicular walls listed before it,
meets flush a wall that continues it when that is listed before the next
perpendicular wall, and otherwise runs through the perpendicular walls listed
after it, to faces taken from where each wall's own line ends. It is read
only where it is right on every measured end (a butt join, straight walls at
right angles or straight on, nothing but walls cutting the wall, single-layer
walls or a layered wall stopping against single-layer walls), and names the
wall it stops at or runs through only where one perpendicular wall alone
decides the end. On the office as
built 510 of 607 walls end where Revit's do (482 before), and 430 of 589 at
building permit (422); two single-layer walls that meet at a mitre end on the
line through its corners (R2025 `18_WallJoins`: 9 of 9, from 7). Core
Interior and RE1 are byte for byte as before. Layered corners of two walls,
a layered wall at layered walls and every corner a column cuts were measured
and are not read
(`reports/element-framing/RE-322-wall-corner-order.md`).

The public viewer's demo gallery leads with the two files this section
measures, staged from the deploy workflow's `magnetar-io/revit-test-datasets`
checkout and pinned by sha256 (#257): `Revit_IFC5_Einhoven.rvt` (2023,
913 KB) and `2024_Core_Interior.rvt` (2024, 33.7 MB). Staging refuses a file
whose bytes do not match the catalog hash, and both cards are gated by
Playwright. Viewer File Status lists
recovered storey names, material name samples, and a Parameters row that
counts the Revit parameter values written into the export's property sets
(the info panel lists a selected element's saved parameters, below). The scene tree groups each
storey's elements by category, type name first, with curtain-wall and
stair parts under their whole. Elements reach their storey from the
Level their record names (RE-59, RE-60): all 970 of Core Interior's
building elements sit on Revit's storey, and all 28 of Einhoven's on its one
Level (RE-440).
The tree, the Schedule panel and the info panel then put each element on the
storey the IFC export writes it on (a part on its whole's, an element in a
room on the room's, an opening on its host's) and list only the elements the
export writes (#1422).
RE-20 (same corpora) found **no** recoverable Level ElementId map; its premise that
`Level` is absent from Formats schema was an artifact of the 64 KB schema scan (the whole schema carries Level, #410); LevelAssociationCell / name /
elevation proximity scans are noise-dominated — Floors/Rooms stay
Unassigned by evidence, not omission. RE-24 (#218) does not reopen
that: it recovers a *Level's own* ElementId from its `OST_Levels`
partition record, which is what lets a name be paired with an
elevation, but it does not give a Floor or a Room a reference to one.
RE-19 found **no** reliable Door vs Window discriminator in the
opening-index bytes and **no** schema-field / 2024 ArcWall envelope
suitable for fail-closed decode; both negatives stand, and the
`schema_field_wall_instances` diagnostic still fires. What #211 and
#222 solved is a different carrier — the partition element record.
The opening-index rows are not openings at all: every id they name is a
system element (RE-376), and they are no longer merged. AProperty*
carriers are not present in production `iter_elements` / Global/Latest
candidate scans on these corpora (#35 host joins idle). Floor↔ElemTable id binding is closed for the recovered
slab set (every record-backed slab carries its ElementId), slab
extrusion thickness is measured from the record bbox, and the slab
*profile* is the boundary polygon its `OST_SketchLines` records close
on **80 of 80** exported slabs (#31, RE-25, closed 2026-09-19), and
since RE-95 the 20 shading plates carry theirs too, each equal to
Revit's. Eighty-one classes
remain registered, each through `SimpleDecoder`; `MVP_TYPED_CLASSES` are
consulted by `iter_elements`.

**RE-184 (2026-10-27)** leaves out the elements that do not exist in the
export phase, as Revit's export leaves them out (#328). A project's
`AllProjectPhases.m_phaseIds` lists its phases in order, and with no phase
chosen Revit's export shows the last: an element is exported when it was
created in that phase or before it and not demolished in it or before it,
by its `m_createdPhaseId` and `m_demolishedPhaseId`. Measured against
Revit 2025's exports of two models made for it (a wall created in the last
of three phases is exported, a wall demolished in it is not). On Snowdon
Towers the phases run Legends, Existing, New Construction, so #328's six
slabs, created and demolished in Legends, are left out, and nothing else
is. An export setting that picks another phase is read since RE-326
(`rvt-ifc --phase`), not a view's. Rooms are left out by a rule of their own
(RE-326).

**RE-326 (2026-11-04)** leaves out a room whose own phase is not the export
phase, as Revit's exporter does (revit-ifc `IsRoomInInvalidPhase`). A room's
phase is the `m_phaseId` field of its `RoomElem` record, on Revit 2015 to
2027, and not its created phase, which is unset on every room. The export
phase is the project's last, or the one `rvt-ifc --phase <name|id>` names, and
the status rule of RE-184 for the other elements reads it from the same place.
A room whose phase is unset, unread or not one of the project's is written,
and so is an Area or an MEP space. The diagnostics count the rooms left out in
`skipped` as `room_not_in_export_phase`, one item for each phase they sit in.
The 621 rooms of the 12 models that have a Revit export (Core Interior, RE1
Architecture, the BIM4LCA office as built and at permit and its two terrain
variants, six R2025 room models) are all in the last phase and all in
Revit's export, so none of them changes: in the unfiltered Measure (run
[41784044966](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41784044966) (kept: each model's `ifc.sha256` on both sides in the [file list][kept-22])) 12 of 111 exports move, the `rac_basic_sample_project` saves of
Revit 2016 to 2027, and 99 are byte for byte as before, the held-out models
included. The rule is unmeasured against a
Revit export made with the default setup, because no project in the corpus
has a room outside its last phase and such an export: Autodesk's
`rac_basic_sample_project` has 14 rooms in the second of its three phases, on
all 13 releases, and a public Revit 2017 export of it holds all 14. They are
left out by that change's default and written with `--phase "Working Drawings"`,
which writes 14 of that export's 17 spaces by GlobalId and changes no other
entity (Measure runs [41784415396](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41784415396) and [41784419457](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41784419457)).
Since #1359 the default export writes the same 14 rooms, and a Measure run of the
2018 save with the default scorers pairs them with that export when its host
answers, keeping only the counts (#2148; run
[46053386384](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46053386384), kept: [the counts][kept-47]). Revit 2014
and earlier write every room, as every element: both phase rules start at
Revit 2015 (#1332). The Python bindings and the viewer follow the default
(`reports/element-framing/RE-326-room-phases.md`).

**RE-477 (2026-11-15)** types, on Revit 2015 to 2023, a door or window the
reference-list join names no type for (#1603). The list holds the type's master
symbol, not Revit's type, which is an id with no record or name entry; the
instance's own native record names the type id (`InstanceInfo.m_symbolId`, or
the master symbol for a member of a model group), its master symbol the type's
name (`SymbolInfo.m_name`) and the family (`Family.m_name`). On the spent
Revit 2018 project the 70 windows and 68 doors have Revit's Name and
`ObjectType` (windows 0 of 70 before, doors 66 of 68), and 72 more type objects
whose Tag is Revit's on 72 of 72; on a held-out Revit 2020 project the 4
windows and 9 doors that differed are equal, on BIM Whale's held-out Revit 2021
project the 115 doors that differed are equal (126 of 126), and the same two
doors of `rac_basic`'s nine saves of 2015 to 2023 take the name its 2024 save
gives them. On the BIM Whale project 10 of those 115 doors take a
`Pset_DoorCommon.Reference` that Revit's IFC2X3 export does not write, so
"values Revit does not write" goes from 13 to 23 there. The new type objects'
GlobalIds are not Revit's, the type's material map is not read for these
elements, and railings and stairs are unchanged
(`reports/element-framing/RE-477-pre-2024-window-and-door-types-from-the-native-record.md`).

**RE-462 (2026-11-14)** makes a wall of a curtain wall type a curtain wall on
Revit 2024 to 2027, as it already was on 2023, and leaves a curtain wall that is
the host panel of another out on both (#1960). The 2024 reader needed a mullion
or a grid to name a wall, so the two single-cell curtain walls of `rme_basic`
and `rme_advanced` that hold no mullion (573660 and 573664) came out as
`IfcWall` where the 2023 reader writes `IfcCurtainWall`. Revit's exporter
decides by the curtain grid a wall has, with no test of mullions or cells, and
folds a host panel into its owner; Snowdon Towers' 23 one-cell walls that
Revit's export leaves out are exactly its 23 host panels, each named by a panel
of another curtain wall and holding a `HostPanelInfo`. The rule is Revit's on
all 9 curtain walls of `rac_basic` (Revit's 2018 export) and all 42 of Snowdon
Towers that are not host panels. No Revit export holds a mullion-free curtain
wall, so what Revit writes for 573660 and 573664 rests on the exporter's source
(`reports/element-framing/RE-462-curtain-wall-type-and-host-panels.md`).

**#1975 (2026-11-14)** also leaves out the panel those host panels were written
as: each kept the panel category in its element record, so it was written as
an `IfcPlate` Revit's export has no entity for (23 on Snowdon Towers
Architectural, local only). On Revit 2024 a curtain panel whose wall record
holds a `HostPanelInfo` is left out and counted as
`element_record_curtain_host_panel`; the release is the one a file holding
host panels is measured on.

**RE-642 (2026-12-25)** writes a stair that repeats on every storey it stands
on, checked on files of Revit 2021 to 2027 and read from 2018 on. The stair's own record lists the Levels, where
#1977 had inferred them from the gaps between the other stairs of its group
(RE-463), and only on Revit 2024. A copy has the name, storey, kind, type object
and GlobalId of Revit's, also of a stair with four copies, or with one below its
own storey. Its railings are drawn one storey at a time, on each storey that
their own drawing has them; since 0.24.0 each copy had the railing of all the
storeys. A sketched stair, the older kind, is one stair with all its storeys
(`reports/element-framing/RE-642-where-a-stair-repeats.md`).

**RE-461 (2026-11-13)** holds four of the eight rules whose release range was
wider than the range their report measured (#1945, found by the batch 9 export
audit) to the release each is measured on, and says for the other four what
holds them. A hollow-section column's `CrossSectionArea`, `OuterSurfaceArea`,
`GrossVolume` and `NetVolume` (RE-247) and a wall sweep's and a ramp's type from
its own record (RE-240) are written on Revit 2024 only; the wall that embeds a
curtain wall is drawn from its saved mesh on 2024 to 2027, since the records of
2023 name no embed step (RE-340); and a shaft's cut takes only the outlines
drawn from sketch lines, as RE-99 measured. A beam's storey at its record box's
top (RE-119; since RE-544 only where no record of it names its Reference Level),
a pipe from its own record (RE-370), a door's origin from its
stored transform (RE-361) and a railing's type from its payload (RE-66) keep
their range, each held to the project's 2024 save on the releases the corpora
have a file of; RE-119 and RE-370 still run on releases no file measures, the
experimental band, and a file of one of them is how they are measured. In an
unfiltered Measure of 146 exports (run [43525326226](https://github.com/DrunkOnJava/rvt-rs/actions/runs/43525326226) (kept: each model's `ifc.sha256` and `diagnostics.json` on both sides in the [file list][kept-23]), the held-out and spent
models included) none of the exports and none of the 121 diagnostics moves: no
file of the corpora holds a case of the four rules that stop. The tool is
`tools/re/release_rules_across_saves.py`
(`reports/element-framing/RE-461-release-gates.md`).

**RE-459 (2026-11-13)** gives the project, building and site of a Revit 2017 to
2027 file that stores none the GlobalIds Revit's export gives them, and the
storeys of a 2017 to 2022 file theirs, from the project's own GUID, which the
header of `Global/History` holds four times (RE-220 did not find it: it is not
an entry of the history). Revit's export writes that GUID with the fake
ElementId -16, -15 or -14 XORed into its last 32 bits for the project, the
building and one site, and with the Level's ElementId for a storey before 2023.
Against Revit's exports of the 67 models of Measure that have one, the project,
building and site are Revit's on 63 of the 64 files of 2017 to 2027 whose export
is of their own project (the other, a held-out Revit 2018 file, follows no rule
found) and the storeys of 2017 to 2022 on 69 of 69, on 11 files; from 2023 each
Level's own episode gives them, as before (the project's GUID gives 0 of 229).
A file that stores its ids keeps them (14 of the 67 models), and Revit 2015 and
2016 have no file to measure the rule on, so they keep generated ids. The
history of the spent Vitoria 2018 model, which `EpisodeHistory::parse` refused
for four entries closed by `0x1e`, is read: 1,297 of its 1,314 elements that
Revit's export holds are Revit's, from none, and 1,420 of 1,441 on the held-out
Revit 2018 project, with the 73 rooms of each (an unfiltered Measure of 146
exports: the project, building and site of 50 models, and the storeys of 11 files,
become Revit's, and the diagnostics of all 121 are equal). It moves the
GlobalId of every project, building, site and storey it applies to, so it ships
in the release after 0.22.0, with any other GlobalId change
(`reports/element-framing/RE-459-episode-global-ids-2015-2023.md`).

**RE-458 (2026-11-13)** reads a roof by extrusion on Revit 2024, 2026 and 2027
as on 2025 (RE-211): drawn as its sketch's section, where the B-spline of its
sketch lines was read on 2025 alone. Of the 146 models of an unfiltered
Measure only Autodesk's `rac_basic` holds one, roof 243274, which was its saved
mesh on its 2024, 2026 and 2027 saves (34.974 m3 on the last two, against the
2025 save's 35.424 m3), and is now the 2025 save's body on all three: 3 of
the 146 exports move, `rac_basic`'s 2024, 2026 and 2027, and the same-project
check's list of roofs that may differ from the 2025 save
(`ROOFS_NOT_THE_2025_BODY`) is empty. No Revit export of a 2024, 2026 or 2027
roof by extrusion exists here, so the witness is the same project's 2025 save,
which cannot catch an error both saves share. `rac_advanced`'s roof 201262,
which #1479 took for a second roof by extrusion, is drawn from its sketch's
slope on 2025 and from its saved mesh on 2026 and 2027, equal in volume to
0.1%; lifting the hold on 2026 and 2027 roofs (RE-341) changed no body on any
local file, so it stays
(`reports/element-framing/RE-458-roofs-by-extrusion-2024-2026-2027.md`).

**RE-457 (2026-11-13)** writes a floor of the Structural Foundations category as
an `IfcSlab` with `BASESLAB`, and a framing instance whose stored structural
usage is the horizontal bracing's (8) as an `IfcMember`. `StructuralFoundation`
was mapped to `IfcFooting` and `StructuralFraming` to `IfcBeam` whole, and on a
reporter's Revit 2027 structural model Revit's export writes the 59 foundation
slabs as `IfcSlab` (`BASESLAB` on their types) and the one framing instance of
usage 8 as `IfcMember`, where the 914 of usage 3 and 6 are `IfcBeam` (#1841). A
floor is told from a footing by the class its record names: Snowdon Towers
Structural has 4 floors among its 90 footings, `rac_basic` has 1 on each save
from 2024 and `rst_basic` none among its 36, and the usage is read in the pass
that already reads the beams' rotations. No
model Measure holds with a Revit export has a foundation or a bracing, so
neither rule is scored against Revit here: the reporter's counts after a
release are the check, and the member's `PredefinedType` is not read
(`reports/element-framing/RE-457-foundation-slab-and-bracing-member.md`).

**RE-533 (2026-12-22)** gives a duct's or pipe's port the direction Revit's export
gives it. Of a join's two connectors the one of the element with the lower ElementId
decides, a duct's or pipe's own direction first, and an Exhaust Air port is
`SOURCEANDSINK` only where no air flows through it. Against Revit's exports of
`rme_basic`, `rme_advanced` and Snowdon Towers HVAC and Plumbing (all local only), 96 of
31,684 such ports have another direction, down from 1,608 (#834,
`reports/element-framing/RE-533-port-directions-of-a-join.md`).

**RE-528 (2026-12-22)** exports MEP spaces, which every export left out. A Revit
Space is a room's record in a category of its own, so it is read as a room is. On
Autodesk's `rme_basic` and `rme_advanced` they are the 87 spaces of Revit's own
exports, by GlobalId, with Revit's numbers, names and storeys. A space whose record
names a linked model among what bounds it is left out, as Revit's exports leave out all
215 of six MEP files that link their architecture, and counted
(`element_record_space_bounded_by_link`)
(`reports/element-framing/RE-528-mep-spaces.md`).

**RE-521 (2026-12-22)** ends each layer of two walls at a corner where Revit's body ends it,
also where the two have different layers or heights. The layers pair up around the core,
strongest first, and interlock over the height the two walls share; above and below it an
end is flat. Where an opening takes the end of a wall that stops at another, its layers end
at the opening. On the eight BIM4LCA models, four versions each of a housing building and an
office, 304 ends move, 238 of them to Revit's and 58 nearer to it, and 134 more walls have
Revit's body: 2,672 of 3,829, where 2,538 had. Corners
of three layered walls and those that hold a column are left
(`reports/element-framing/RE-521-layered-corners.md`).
**RE-561 (2026-12-23)** reads an element's native record whole however long the history of cuts
in it is. Most readers stopped at 100,000 values and lost the record, and with it the
element's structural usage and location line. The limit now grows with the record's length, up
to 1,000,000. On a contributor's roof truss (local only) 13 braces are `IfcMember` now, as in
Revit's export, and seven doors of the BIM4LCA housing have Revit's overall width and height
(`reports/element-framing/RE-561-long-native-records.md`).

**RE-556 (2026-12-22)** does it at mitres, at T joints and where three walls meet, each at
every height: the end follows the walls that stand there, as the join's own step says. A
wall whose data copies disagree has its line from its own record, where it was a plain box.
On four projects these rules weren't made on (local exports) 219 of 335 walls have Revit's
body, 65 %, where 204 had. On the BIM4LCA models it's 2,966 of 3,829; those are two
buildings, and of their 1,183 different walls 811 are right in every version they're in, 69 %,
where 624 were. No wall that had it loses it. Corners of three layered walls whose step leaves
none out are left, and so are openings that aren't boxes
(`reports/element-framing/RE-556-wall-lines-and-corners.md`).

**RE-592 (2026-12-24)** takes both of two Levels at one elevation that are building stories, where the
Levels' own records confirm the name, the elevation and the setting. Such a file had no storeys at all
before. On two files that Revit 2020 saved, all 12 elements are on the storey of Revit 2024's export
(local only; `reports/element-framing/RE-592-storeys-at-one-elevation.md`).

**RE-589 (2026-12-23)** puts each material's surface style on the body itself in the IFC, as an
`IfcStyledItem` on every item, as Revit's export does. rvt-rs hung it on the material alone, which
says nothing of a body's parts, such as a door's pane. A body drawn from its saved mesh is
written in parts, one for each material its faces name, on every release, and a layered wall, floor
or ceiling as a solid for each layer, as in Revit's Reference View exports. On five projects (three of them local only) 24,433 of 24,681
bodies have exactly the styles of Revit's export, where none had, and on others that it wasn't worked
out on 4,220 of 4,234. On held-out ones it's 1,904 of 2,880, where most of the rest has no style yet. The GLB draws those parts in their own materials, too (`reports/element-framing/RE-589-styles-on-bodies.md`).

**RE-582 (2026-12-23)** works `IsExternal` out on Revit 2015 to 2023 as on 2024, where only walls, framing
and columns had it, and gives walls and floors `LoadBearing` there. On seven saves of five projects
16,512 of 16,516 values of the first and all 2,136 of the second are those of Revit's own exports. The
one that differs is a wall whose type changed between two saves, and three windows stand in walls that
aren't written. On eight held-out projects from Revit 2018 to 2023 (counts only) it's 2,613 of 2,759,
where it was 1,376, and all 1,464, where it was 153, and none differs (`reports/element-framing/RE-582-external-and-load-bearing-before-2024.md`).

**RE-576 (2026-12-23)** gives a window its host's `IsExternal`, since its type has no Function to say.
All 109 windows of three Autodesk samples have the value of Revit's exporters 24.3.60 and 26.5, where
they had none. With RE-573 every `IsExternal` rvt-rs writes on Snowdon Towers, 4,931 of them, is
exporter 26.5's (`reports/element-framing/RE-576-windows-are-external-by-their-host.md`).

**RE-573 (2026-12-23)** gives a building element proxy that's placed on another element that one's
`IsExternal`, as Revit's exporter does where nothing on the element or its type says. In Revit's
exports of three Autodesk samples by exporters 24.3.60 and 26.5 all 206 proxies placed on an external
element are external, where rvt-rs had them as not. The 214 nested in another family, such as a
window's trim, aren't, and stay so. Early exporters of Revit 2024 and 2025 have a defect that calls
all but the first of a type not external (RE-269), and there rvt-rs writes the later ones' value
(`reports/element-framing/RE-573-hosted-elements-are-external.md`).

**RE-584 to RE-588 (2026-12-23)** take the cuts in a wall from the shape Revit saved for it, layer by
layer. rvt-rs makes a wall of several layers itself, since the saved shape doesn't have where each
layer ends at a corner, but it didn't know of every roof, beam and wall that cuts into one. Now a
wall is what its layers and the saved shape have in common at each depth. Walls with Revit's body go
from 779 to 900 of 1,078 on Snowdon Towers (local only) and from 1,023 to 1,079 of the BIM4LCA
models' 1,183 different walls in every version they're in. On two projects that no wall rule was
made on (local only) it's 138 of 142, where it was 125. No wall that had it loses it
(`reports/element-framing/RE-584-one-layer-walls-with-openings.md` to
`RE-588-layers-cut-as-the-mesh.md`).

**RE-593 (2026-12-24)** draws the walls of Revit 2015 to 2023 as those of newer files. A straight wall
follows its line there, its layers end one by one at a corner, and roofs, floors and windows cut it as
they cut the shape that Revit saved for it. Before, it was its record's box, or followed its line only
where that box fitted. Walls with Revit's body go from 1 to 148 of 247 on BIM-Speed's Vitoria
from Revit 2018, whose exports are local only, and from 8 to 105 of 146 on Autodesk's
`rac_advanced` from Revit 2023, which has 105 from Revit 2026 as well. No wall that was right by those exports
is lost (`reports/element-framing/RE-593-older-walls-follow-their-line.md`).

**RE-596 (2026-12-24)** gives the walls of Revit 2015 to 2022 their areas and volumes, from the shape
saved for each, as on newer files. On two Revit 2019 projects made for tests all twelve net volumes
and side areas are Revit 2024's, and on a Revit 2018 project 225 of 247 net volumes are, with none
different. Revit 2019's own exporter writes the net values under the names for gross ones
(`reports/element-framing/RE-596-older-walls-areas-and-volumes.md`).

**RE-610 (2026-12-24)** gives each pipe the `Constraints` Revit's export writes with its property
sets: its Start, End and Middle Elevation, each end's Centerline, Bottom, Top, Invert and Obvert
Elevation, its justification and its `Slope`, from its own record, as RE-371 gives a duct's. On
Snowdon Towers Plumbing (Revit 2025, local only) all 16 values are Revit's on 3,051 of 3,051 pipes
and `Slope` on 1,963 of 1,963. On `rme_basic`, which the rule wasn't made on, they are those of
Revit 2025's and 2027's exports on 491 of 491 pipes. Other releases are held to the same projects'
other saves (`reports/element-framing/RE-610-pipe-constraints.md`).

**RE-601 (2026-12-24)** gives a wall of one layer the `Length` that Revit's exports do, on files of
every release. RE-252 had found that a wall's `Length` is one of two, and not what decides. It's the
number of layers, and on one of several the kind of export too
(`reports/element-framing/RE-601-wall-lengths-by-layers.md`).

**RE-311 (2026-12-25)** draws bodies with faces along a B-spline (`GNurbSpline`) from their saved
shape, where the mesh closes; it was measured in November and left off, as no export at hand had
such a body. A family of our own, made and exported by Revit 2024 to 2027, now has Revit's body
within 0.001 mm at its corners, and six waste bins of the BIM4LCA terrain offices within 0.3 mm. Surfaces that are splines themselves (`HermiteSurf`) still leave a
box (`reports/element-framing/RE-311-fitting-faceting-cones-splines.md` §3.1).

**RE-606 (2026-12-24)** writes a wall's `Axis`, its location line, straight or curved, beside its
body as Revit's exports do (#2367, by @MadsHolten). It goes as far as the shape that Revit saved for
the wall, and a wall whose shape isn't read whole, or doesn't say, has none. On six projects that
it wasn't made on, 139 of 156 walls have the line of Revit's IFC4 export, and the 17 others are on
one of them (`reports/element-framing/RE-606-the-axis-of-a-wall.md`).

**RE-621 (2026-12-25)** gives a wall of several layers its `Length` and its `GrossFootprintArea`.
Revit's exports disagree on that length: the Reference View has the whole location line's, and the
others that of the line cut back at the wall's joins. rvt-rs writes the second. It's how long the
wall is, how IFC4 defines it, and as long as the wall's `Axis`. Against exports of the other kinds
every one of the 392 layered walls that have one here has Revit's, on the two 2019 projects in this
repository and, in local exports, on the BIM4LCA office, `rac_basic` and Vitoria. With
`--revit-property-sets` the length that Revit shows, the whole line's, is in the wall's `Dimensions`,
the same on all 654 walls of two projects (local exports)
(`reports/element-framing/RE-621-layered-walls-as-long-as-their-axis.md`).

**RE-608 (2026-12-24)** draws a wall that its type writes as another class as the wall it is. Thin
linings are often `IfcCovering`, and rvt-rs left them out of every rule about walls. Now their
openings are cut, and they have their `Axis`. Seven linings of the BIM4LCA housing had a wrong body,
and each has Revit's now. All 49 of the concrete housing and office, as built, have Revit's `Axis`
(`reports/element-framing/RE-608-walls-written-as-another-class.md`).

**RE-609 (2026-12-25)** draws a floor or ceiling as the shape that Revit saved for it where its
sketch isn't that. One that slopes filled its whole box before, and a deck that goes on past its
sketch ended there. Its area and volumes are that shape's. On Snowdon Towers' structural model (local
only) 43 of 108 slabs have Revit's body, where 26 had, and all but one of the others are round
footings, which are circles in both files. A floor whose sketch isn't read, as on files from before
Revit 2024, no longer has the area of its box
(`reports/element-framing/RE-609-floors-from-their-saved-shape.md`).

**RE-620 (2026-12-25)** counts the holes in the gross area and volume of a floor or ceiling, as IFC4
defines them and Revit's exporters write them since 22.7, 23.4 and 24.2. Revit 24.0's took the holes
off, and rvt-rs had followed that. A wall with a recess in one side has no gross area any more, since
Revit's exporters disagree there (`reports/element-framing/RE-620-gross-areas-count-the-holes.md`).

**RE-575 (2026-12-23)** reads a mitred corner by the order of the join's list, as RE-565 does a butt
join. Of the walls that stand at a height the first two make the mitre, through the point where their
centrelines cross, and a later one stops flat against them. That's Revit's on all 80 mitred ends of
layered walls in the BIM4LCA housing, the one project here where it changes a wall. There 13
more walls have Revit's body in timber and two in concrete, and over the BIM4LCA models' two
buildings 1,023 of 1,183 different walls have it in every version they're in, where 1,011 had. No
wall loses it (`reports/element-framing/RE-575-mitres-by-the-list.md`).

**RE-572 (2026-12-23)** writes the opening a door or window makes in a second wall that it cuts.
The step in that wall's record has a flag, `m_bCutSomething`, and where it's set Revit's export has
the opening, whatever the heights of the two walls. rvt-rs refused those. On Snowdon Towers (local
export) 779 of 1,078 walls have Revit's body, where 766 had, and over the BIM4LCA models' two
buildings 1,011 of 1,183 different walls have it in every version they're in, where 1,008 had. No
wall loses it (`reports/element-framing/RE-572-cuts-in-second-walls.md`).

**RE-569 (2026-12-23)** finds that the number of layers of a wall's type says which quantities
Revit's export writes on it. A wall of one layer that has its side areas has a footprint area too,
however short it is. On the reference models 1,194 of Revit's 1,442 footprint areas are equal, where
386 were, and 3,070 of 3,756 gross side areas and volumes, where 2,957 were. None differs. A
layered wall has the areas in Revit's Reference View, however many faces it has, and not always in
its other exports, so one that had none still has none
(`reports/element-framing/RE-569-wall-quantities-by-layers.md`).

**RE-566, RE-567 and RE-568 (2026-12-23)** each remove one cause of wrong wall ends. Ten upright
walls of the BIM4LCA housing were read as leaning, so they had no line and the joints that list
them weren't read. At a T joint no layer outside a wall's own core enters the core of the wall it
stops at, whatever their functions. And where an end's own join lists two walls, a third that
only ends at the same point has no part in it. On the BIM4LCA models' two buildings 1,008 of
1,183 different walls have Revit's body in every version they're in, 85 %, where 956 had, and on
Snowdon Towers (local export) 766 of 1,078, where 745 had. No whole wall is lost
(`reports/element-framing/RE-566-walls-read-as-leaning.md`,
`reports/element-framing/RE-567-layers-that-stay-out-of-a-core.md`,
`reports/element-framing/RE-568-a-wall-that-only-ends-at-a-corner.md`).

**RE-565 (2026-12-23)** reads the ends of layered walls where three or more meet, height by
height. Of the walls that stand at one height, in the order the record lists them, the first
two end as if they were alone and every later one stops flat at the earlier ones across it. A
column or a floor that takes a wall's whole end takes the layers past it too. On the BIM4LCA
models' two buildings 956 of 1,183 different walls have Revit's body in every version they're
in, where 874 had, most of the gain on the timber housing, and on Snowdon Towers (local export)
745 of 1,078, where 738 had. No whole wall is lost. Two walls that pass each other, one below and
one above, are plain in Revit's body about as often as not, and nothing found says when
(`reports/element-framing/RE-565-joints-of-three-walls.md`).

**RE-564 (2026-12-23)** gives a wall's layers a base and a top of their own. A wall type can
unlock layers at its base or its top, and each wall then says how far they go. rvt-rs drew
every layer over the wall's full height. On `rac_advanced` (local export) 96 of 146 walls have
Revit's body, where 84 had, and on the BIM4LCA models' two buildings 25 more different walls do.
No wall that had it loses it. How layers end at a corner where some are missing rests on few ends
(`reports/element-framing/RE-564-layers-of-another-height.md`).

**RE-562 (2026-12-23)** reads four more kinds of corner of two walls. A wall of one layer takes
part as all core, so the other's outer finish goes on across its end. A drawn line or a curtain
wall in the join has no part in it. And outside the cores the softer finish is the outermost,
right on 38 of 39 ends where the reverse was wrong on all. On `rac_advanced` (local export), where
all four were found, 84 of 146 walls have Revit's body, where 75 had, on Snowdon Towers (local only) 738 of 1,078,
where 727 had, and on the BIM4LCA models' two buildings 858 of 1,183 different walls are right in every
version they're in, where 828 were. No whole wall is lost. Of 2,976 corner ends Revit leaves 64
plain, and why isn't known (`reports/element-framing/RE-562-what-takes-part-in-a-corner.md`).

**RE-563 (2026-12-23)** reads the record of a wall with an edited elevation profile for the walls
beside it, its T joints and its free ends. Its own ends at a corner aren't, since Revit leaves some
plain (`reports/element-framing/RE-563-walls-with-an-edited-profile.md`).

**RE-559 (2026-12-22)** ends each layer at a T joint where Revit does when both walls have
two of one function outside their cores: the inner of two boards passes the other wall's
outer one. On `rac_advanced` (local export) 113 of 114 such ends are right in every layer,
where 50 were, and 26 more are on BIM4LCA's timber office. Few whole walls change: 75 of
146 there are Revit's, where 71 were. An end that the wall's own record joins to nothing is
no longer cut back by an older join list. Revit 2026's export also cuts a notch where such a
layer passes the other wall's finish, and Revit 2024's mostly doesn't, so rvt-rs draws none
(`reports/element-framing/RE-559-t-joint-layers.md`).

**RE-554 (2026-12-22)** writes the opening of every curtain wall embedded in a wall, as
long as in Revit's export. It reaches as far as the curtain wall's own line, or as its
panels and mullions where it's cut back at another wall. Before, one was written only
where the curtain wall lay half a foot inside its wall and no other wall stood beside it,
85 of the 294 on the BIM4LCA offices, and the other walls were drawn closed. All 294
are Revit's now, box and volume, on `rac_basic` and `rac_advanced` all 7, and on Snowdon
Towers 18 of 22 (local only). A curtain wall that's joined to a roof, has something cut out
of it or has an edited outline is left out and counted
(`reports/element-framing/RE-554-curtain-wall-openings.md`).
**RE-552 (2026-12-22)** writes a site family's model lines, such as the markings of a
sports field, as the element's `FootPrint` with `rvt-ifc --site-lines`, as Revit's export
does where its "Export 2D plan view elements" is on. It's off by default, as there. In a
contributor's Revit 2019 project both families with such lines have the 10 curves of
Revit's export each, with the same centres, radii and ends
(`reports/element-framing/RE-552-site-footprint-lines.md`).

**RE-553 (2026-12-22)** puts an element that's on no Level, such as a ramp, a wall
foundation, a skylight or a balcony, on the building storey at or below its bottom, or up
to 0.33 ft above it, and where there's none on the lowest. 281 elements of 19 projects are
placed so, all on the storey of Revit's own exports. Before, a ramp was on its Base Level's
storey, and many of the others on none
(`reports/element-framing/RE-553-storeys-of-elements-on-no-level.md`).

**RE-598 (2026-12-24)** puts a part of a nested family on the storey of the family it's
directly in, where that's a beam, a brace, a truss member or an instance on a work plane, as
Revit's exports do. A column or wall is on the Level its own record names, where its element
record lists two. 257 of the 7,428 elements of a contributor's steel project were on another
storey than Revit's, and none is now. It rests on that one project
(`reports/element-framing/RE-598-storeys-of-nested-parts.md`).

**Shared meshes (2026-12-23).** A mesh that several elements have, as two bolts or chairs of one
type that stand the same way do, is written once: in the IFC as an `IfcRepresentationMap` that
each element's body maps, as Revit's own export does it, and in the GLB as one buffer they
share. No body moves or changes. The BIM4LCA office goes from 123 to 77 MB as IFC and from 69
to 35 MB as GLB.

**Nested parts (#2368, 2026-12-23).** `rvt-ifc --nested-parts` writes a family instance as the
whole of the shared families nested in it, in an `IfcRelAggregates`. The outer instance's record
lists the nested ones and theirs name it, and a link is taken where both agree. A part is then
in the storey or the room through its whole, and an instance that draws nothing itself is
written without a body. Snowdon Towers' chandelier 1612603 has its 16 pendants, and the node of
a contributor's roof truss its 115 parts (both local only). It's off by default, since Revit's
own export writes these elements unrelated.

**RE-558 (2026-12-23)** cuts a door's or window's opening with the solid its family cuts, where
that is no plain outline: a sill that steps up behind the frame, a splayed reveal. rvt-rs cut
the solid's box, up to 38% too much. Revit's own exports cut the same solid on all 1,379
openings of this kind, on nine files of three projects (358 different ones). The GLB still cuts
the box (`reports/element-framing/RE-558-opening-solids.md`).

**RE-560 (2026-12-22)** writes structural connections: the bolts, washers, embeds and studs of
Revit's Structural Connections category, each an `IfcBuildingElementProxy`. Revit's exports
of a contributor's roof truss and of Snowdon Towers Structural (both local only) have 5,562 of
them. rvt-rs left them all out, and an export didn't say so. A connection placed with Revit's own steel tools
is counted and not written, since no export at hand shows what Revit writes for it
(`reports/element-framing/RE-560-structural-connections.md`).

**RE-557 (2026-12-22)** leaves out a family instance that draws nothing, as Revit's export
does: a connection node made of plates and bolts that are families of their own, an opening
family that only cuts, a column cut away whole. rvt-rs wrote each as its record's box. Revit's
own exports of four projects have none of the 152 there (131 of them in two files that are
local only). They do have the 181 plants and people of three more (local only), which are drawn
from Autodesk's render library, and those stay. The diagnostics count what's left out as
`element_draws_nothing`. It needs the saved graphics, which are read by default
(`reports/element-framing/RE-557-elements-that-draw-nothing.md`). Since 2026-12-25 it
also stands in for two narrower rules, by which a device taken for one nested in another
(RE-79) and, before Revit 2024, whatever is nested in a door or window (RE-81) were left out
even if they draw something.

**RE-628 (2026-12-25)** draws a tree, a shrub or a person of Revit's library of
rendered content from the mesh that Revit saves beside its picture, which its
exports have, too. It was its record's box. shifatrHtH and sebgoubier found and
read that mesh (#2260, #2320). Three projects have 181 such elements: 173 have the
surface of Revit's own export within 1 mm, and all but one tree within 3 cm
(`reports/element-framing/RE-628-trees-and-people.md`).

**RE-551 (2026-12-22)** puts each family element in the room, or else the MEP space, that
Revit's own export has it in, on Revit 2015 and later. An element's own record may store
both, and for the others it's the room around the centre of their box, moved up to half a foot
towards their Level. That's Revit's own test point for a family that takes no host, which
mahach666 found and WallanceLee brought here (#2464). On eight projects 5,410 elements are in Revit's room or space, where 1,829 were, none
is in another one, where 326 were, and none in one where Revit has it on its storey, where 20
were. A ceiling isn't read, 79 there. Mechanical equipment that stores no room goes in the one
around it too, which is Revit's for all 151 pieces of a contributor's Revit 2019 project, one
roof (#2411).
A room with a face that can't be meshed is read by its floors and ceilings: all 26 such rooms
of nine projects are (`reports/element-framing/RE-551-rooms-of-elements.md`).

**RE-530 (2026-12-22)** gives a pipe's and an electrical port their `SystemType`
(#834). RE-371 wrote it for supply, return and exhaust air and supply hydronic pipes.
Now every classification that `rme_basic`, `rme_advanced` and Snowdon Towers' MEP
files (local only) hold has the name Revit's exports give it: on the 37,040 ports both
sides hold, all equal, where `main` had 15,705 equal on the 34,315 it wrote
(`reports/element-framing/RE-530-port-systems.md`).

**RE-526 (2026-12-22)** exports cable trays and their fittings, flexible ducts,
pipe accessories and plumbing equipment, which every export left out (#2400), and
gives conduits their type and `CONDUITSEGMENT`. Held to exports by Revit 2024 and
2026 of Autodesk's `rme_basic` and `rme_advanced` and of Snowdon Towers' three MEP
files (local only), every such element is there with Revit's name, type and storey.
The ports of conduits, trays and their fittings are typed `CABLECARRIER` and
`CONVEYING`, and where one meets equipment there is no port, as in Revit's exports.
Duct accessories and communication devices are proxies, as a contributor counted them
in the export Revit 2019 made of their own project
(`reports/element-framing/RE-526-cable-trays-pipe-accessories-and-flexible-ducts.md`).

**RE-529 (2026-12-22)** draws a room under a ceiling that steps or slopes from the mesh
Revit saved for it, on Revit 2023 to 2027, where it was its outline straight up to its
highest point. On the four BIM4LCA office buildings and the four housing ones 1,756 of
1,780 rooms have Revit's volume and surface within 0.1%, where 1,520 had. On them and
the office's two terrain files 244 more `NetVolume`s equal Revit's and none differs
(#1207, `reports/element-framing/RE-529-rooms-under-an-uneven-ceiling.md`).

**RE-524 (2026-12-21)** exports the families of Revit's Site category (street
furniture) and the toposolids of Revit 2024 and later, which every export left out
(#2401). On the four BIM4LCA terrain files that is 310 elements, all with Revit's
GlobalId, name, type and class; Snowdon Towers' 75 and `rac_basic`'s three are the
ones Revit's exports hold too. A toposolid is an `IfcGeographicElement` `TERRAIN`; a
site family with no "Export to IFC As" value an `IfcGeographicElement`, as Revit 2026
writes it, where Revit 2024 writes a second `IfcSite` inside a storey, which IFC4 does
not allow. A toposolid whose saved mesh doesn't decode whole has no body: 33 of the 82
(`reports/element-framing/RE-524-site-families-and-toposolids.md`).
**RE-525 (2026-12-21)** holds a family type's materials to its own record. rvt-rs read
them from the bytes of the type's data, where any 1 followed by a material's ElementId
passed for a map of one material, and a template's materials have ids as small as 23.
Every duct fitting, pipe fitting and air terminal of Autodesk's `rme_advanced` came out
as "Wood - Laminated", where Revit writes no material. On three samples 5,284 elements,
and 43 of the BIM4LCA timber office at permit, now have exactly Revit's material; 9,617
of 16 older saves lose a wrong one; and none loses a right one. Before Revit 2024 such an
element has no material, where Revit writes its own parameter's or `<Unnamed>`
(`reports/element-framing/RE-525-type-materials-held-to-the-types-own-record.md`).

**RE-522 (2026-12-21)** takes a column out of a wall whose own native record holds a
cut pair with it (#1194). rvt-rs drew such a wall through the column. On the BIM4LCA
office's four Revit 2024 files Revit does so on all 631 such pairs whose bodies
share any space, and the rule gives 193 more walls Revit's shape and brings 120
nearer. It rests on that one building (`docs/one-project-rules.md`), so it is
limited to Revit 2024, and it leaves alone a wall or a column that is no plain block
(`reports/element-framing/RE-522-columns-cut-walls.md`).

**RE-532 (2026-12-22)** gives a family instance of a Revit 2015 to 2023 file its type
from its own native record where its element record names none, whatever its category;
RE-477 did so for doors and windows. On sixteen of Autodesk's samples 383 elements gain
a type, all 383 with the type name of the same project's 2024 save, and no other type
changes (`reports/element-framing/RE-532-family-instance-types-before-2024.md`).

**RE-578 (2026-12-23)** gives a curtain panel or mullion of those releases its type the same way. Its
type is a `SysPanelFamSym` or `SysMullionFamSym`, which RE-532 didn't look for, so one whose reference
list doesn't single it out had none (#2468). The exports of six of Autodesk's samples, where every
part had its type already, stay the same
(`reports/element-framing/RE-578-panel-types-from-their-record.md`).

**RE-580 (2026-12-23)** leaves out a curtain panel that fills its grid cell with nothing by its type's
own record, `SysPanelFamSym.m_empty`, as Revit's export does. Until now that was by the English name
of its family and on Revit 2024 to 2027 alone, so a file in another language, or any from before 2024,
had a glass panel there (#2468)
(`reports/element-framing/RE-580-empty-panels-by-their-type.md`).

**RE-543 (2026-12-22)** writes reinforcing bars: each along the centre line Revit saves for
it, as an `IfcReinforcingBar` with an `IfcSweptDiskSolid`, and an `IfcGroup` for the bars
of a set or area reinforcement. All 3,680 bars of `rst_basic` and 149 of Snowdon Towers
Structural are those of Revit's own exports (local only), line, type, GlobalId and storey.
Revit 2023 and later: older files don't save the line, and their bars are left out and
counted (`reports/element-framing/RE-543-reinforcing-bars.md`). `rvt-ifc --no-reinforcement`
leaves the bars out and says how many elements that is, for a check that needs none (#1829).

**RE-599 (2026-12-24)** writes each model group as an `IfcGroup` that holds its elements, the
groups in it and the openings cut in its walls, on Revit 2015 to 2027. All 176 groups of six
projects have the GlobalId, name and type of Revit's own exports, and every element that both
files have is in the same groups (`reports/element-framing/RE-599-model-groups.md`, #2495).

**RE-600 (2026-12-24)** writes each Revit assembly as an `IfcElementAssembly` with its members
under it, on the storey its lowest member stands on. On BIM-Speed's Vitoria from Revit 2018, the
one project here with any (local export by Revit 2024), all three have Revit's GlobalId, name, type,
storey and 21 parts. Every element of that file is on Revit's storey now, where 19 weren't
(`reports/element-framing/RE-600-assemblies.md`, #1444).

**RE-607 (2026-12-24)** puts a project's linked Revit files in its IFC on request, with
`rvt-ifc --link-dir`, as Revit's export does with linked files "In same project": each link a site
of its own, where the project places it. It's checked on a host that links one file twice, and on the
same host with Core Interior as a link: 1,287 of its objects and types have the GlobalIds of Revit's
export. A third host has a link of each kind: a link that's attached to a linked file is written, too,
and one that's overlaid, unloaded or mirrored isn't, as in Revit's export
(`reports/element-framing/RE-607-linked-files-in-one-ifc.md`, #2290, #2530).

**RE-545 (2026-12-22)** splits a family's type on Revit 2015 to 2023 files as Revit's export
does: one type object for each symbol that draws its instances, and one for each instance
with a shape of its own. A Revit 2018 project has 353, as in Revit 2018's own export, where
it had 107. A door type is one for each side, so it can say which way it opens, as from
2024 on. Up to Revit 2021 most of these GlobalIds are ones Revit makes up for each export,
and a door's or window's of 2022 and 2023 is rvt-rs's own
(`reports/element-framing/RE-545-older-files-types-by-symbol.md`).

**RE-542 (2026-12-22)** gives a door type the `OperationType` Revit's export gives it, such
as `SINGLE_SWING_LEFT`. rvt-rs wrote `NOTDEFINED` on every one. In ten files with
Revit's exports all 859 doors whose operation those say have it, and none has one they
don't say. Whole turns and double doors that swing both ways are left `NOTDEFINED`, since
no export at hand holds one (`reports/element-framing/RE-542-door-operations.md`).

**RE-541 (2026-12-22)** writes each HVAC zone as an `IfcZone` that groups its MEP spaces.
On `rme_basic` and `rme_advanced` all 51 zones of each have Revit's GlobalId, name, spaces
and property values. Both are one building. Revit 2027 keeps its zones another way, and
none is written there
(`reports/element-framing/RE-541-hvac-zones.md`, `docs/one-project-rules.md`).

**RE-540 (2026-12-22)** gives an element the GlobalId it stores itself, as Revit's export
does, unless an element of a lower id has it. On three disciplines of Snowdon Towers (local
only) 121 split pipes, ducts and conduits had another, and now all 11,464 elements have
Revit's. Revit 2024 and later (`reports/element-framing/RE-540-stored-global-ids.md`).

**RE-539 (2026-12-22)** gives each storey the grid lines that cross it, as an `IfcGrid`
with Revit's sets of axes and Revit's GlobalId; rvt-rs wrote none. In every IFC4 export at
hand that holds grids all of them match: Core Interior, six BIM4LCA models, and samples of
Autodesk's (local exports). Since 2026-12-25 curved lines are written too, with the
straight ones through their centre, and the grids of Revit 2025 files have Revit's
GlobalIds (`reports/element-framing/RE-539-grids.md`).

**RE-537 (2026-12-22)** writes each structural beam system and truss as an
`IfcElementAssembly` holding its beams, from the list in its own record (#1444). On four
of Autodesk's projects (local exports) the 106 beam systems and 2 trusses hold exactly
the 868 beams and members Revit's exports give them. Each is on Revit's storey, which its
beams follow: on `rac_advanced` 23 joists had been two floors up
(`reports/element-framing/RE-537-beam-systems-and-trusses.md`).

**RE-538 (2026-12-22)** writes each duct system, pipe system and circuit as Revit's IFC4
exports do: an `IfcDistributionSystem` with Revit's GlobalId, its type's name, its class
and its ports beside its elements, where it was an `IfcSystem` with a name. On
`rme_advanced` and three disciplines of Snowdon Towers (local only) all of it equals
Revit's on all 907 systems, 23,430 ports among it. Files of Revit 2015 to 2023 have their
systems too (`reports/element-framing/RE-538-mep-systems-as-revit-writes-them.md`).

**RE-535 (2026-12-22)** names electrical equipment by its panel name, as Revit does, and
stairs drawn as a sketch and model text by their type. On the eight large BIM4LCA models 41
or 52 more names each are Revit's, and on `rme_basic` every one is
(`reports/element-framing/RE-535-names-from-their-own-records.md`).

**RE-534 (2026-12-22)** puts a stair's runs, landings, stringers and railings under it on
Revit 2015 to 2023, as from 2024 on, with their names and types (#2395). On Autodesk's
2015, 2019 and 2023 samples every one of them is as on the same project's 2024 save
(`reports/element-framing/RE-534-stairs-before-2024.md`).

**RE-536 (2026-12-22)** reads the IFC class a family gives its types among its own
parameters, which are stored in another form than a type's. On a held-out house all six
plumbing fixtures have Revit's class and predefined type through it; no export of an open
model changes (`reports/element-framing/RE-536-a-familys-own-export-class.md`).

**RE-527 (2026-12-22)** reads an element's own record past the data an add-in stored on
it (Extensible Storage) on Revit 2015 to 2020, where any such data in the file had
hidden every record that holds some (#2394, #2395). On Autodesk's 2015 and 2019
`rme_basic` and `rme_advanced` it adds 457 connections, each in Revit's export of the
same project's 2024 save (local only), and gives 3,102 more ports Revit's direction. On
a contributor's Revit 2019 project all 736 doors and windows have Revit's type, 123 of
which had lost it (`reports/element-framing/RE-527-add-in-data-before-2021.md`).

**RE-520 (2026-12-21)** takes a wall of one layer from the mesh Revit saved for it
(#1474). For such a wall that mesh is the body Revit's export writes; for a wall
of several layers it often is not, since the export cuts the layers one by one at
a corner where the mesh ends flat. On Revit 2023 to 2027 a one-layer wall drawn
as a straight block stands where its mesh does, ends, base and top, and one whose
mesh is no straight block, with no opening written in it, is drawn from the mesh.
On the eight large BIM4LCA models and thirteen Revit 2025 models 250 walls become
exactly Revit's, and none that was stops being so. Revit 2026's exporter leaves out
a cut that runs square through a wall and out of its end, as where a floor meets
it: of the 9 walls of `rme_basic` and `rac_advanced` the mesh would draw it writes
2 without theirs and a third without one of its two. So on 2025 to 2027 a wall
with such a cut stays as it was
(`reports/element-framing/RE-520-one-layer-walls-from-the-saved-mesh.md`).

**`--saved-meshes` on Revit 2015 to 2022 (#2396, 2026-12-21)** now does what its
help says: it draws the bodies that would be boxes from the meshes Revit saved for
them. Until now the reader refused those releases and the switch changed nothing.
Held to Revit's own exports, a body counts as right with its box within 0.002 ft and
its volume and surface area within 0.1%. On seven held-out projects of Revit 2018 to
2022 the switch takes 868 right bodies of 4,017 to 1,813, and on `rac_advanced`'s six
saves of 2015 to 2020, held to Revit 2026's export of its 2026 save, 4,638 of 5,439 to
between 5,023 and 5,031. No class of element loses a right body on any of them. A mesh that does not
decode whole keeps its box. It was off by default on those releases, since on one of
the seven it also gives 151 walls quantities that Revit's export of them leaves out.

**Bodies from saved graphics by default on Revit 2015 to 2022 (#1158, 2026-12-23).** What
`--saved-meshes` gave there is the default now, as it has been from Revit 2023 on. On the seven
held-out projects right bodies go from 885 to 1,953 of 4,017, and on `rac_advanced`'s six saves of
2015 to 2020 from 4,640 to between 5,034 and 5,036 of 5,439. No class of element loses one
(the base of Measure run [51397914687](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51397914687)
and the head of [51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999), which
holds the corner repair of #2259 as well).
A mesh that leaves out only a part whose visibility depends on the view is whole there too, which it
wasn't until RE-577. One thing a saved mesh gives is kept to Revit 2023 to 2027, where it's
measured: the body of a room, which on one of the seven projects is Revit's on 61 fewer rooms. A
wall's quantities were too, until RE-596. An export grows, `rac_basic`'s from 2 to 23 MB and `rme_advanced`'s from 31 to
99, and `--no-saved-meshes` keeps the boxes
(`reports/element-framing/RE-577-view-components-on-older-saves.md`).

**RE-523 (2026-12-21)** gives a wall of Revit 2015 to 2023 the type its own native
record names (`m_WallAttributesId`) and that type's name, where rvt-rs picked one
by name among the elements the wall refers to (#2394). The pick gave a curtain
wall no type, three walls of `rac_basic` a material's name, and on a contributor's
Revit 2019 project 48 walls a name of unrelated characters, a list of ElementIds
read as text. On three held-out projects of Revit 2018, 2020 and 2021 all 834 walls
have the type name Revit's own export gives them, where 667 had. In 33 saves of
Autodesk's samples 3,031 of 3,032 have the name a later save of the project gives,
where 2,524 had (`reports/element-framing/RE-523-wall-types-from-their-own-record.md`).

**RE-519 (2026-12-21)** draws a rolled steel section with the fillets between web
and flanges that its type stores (BuiltInParameter -1005528), as the profile's
`FilletRadius`, on the beams and columns drawn as their type's I section on Revit
2017 to 2027. Against Revit's own exports, both local only, the volume is Revit's
to four decimals on all 35 such members of `rst_basic`'s 2024 save and 416 of the
417 of Snowdon Towers Structural, where square corners left it up to 13% short.
Tees, channels and angles are drawn from the saved mesh or the record's box, as
before (`reports/element-framing/RE-519-steel-section-fillets.md`).

**RE-581 (2026-12-23)** takes that mesh where it isn't closed, too, if it's the whole beam all the
same: seen along the beam its faces cover 99% of the section at each end, and each side is there. A
cut against a round column leaves slivers in it. On a concrete frame of HWT-25's, all 895 beams with a
saved mesh have Revit's ends now, 18 of them by this. No file here has one, and the 14 braces of
`rst_basic` whose open mesh is wrong stay as they are. A sloping steel section that's cut square is
drawn from its mesh, too, where it was a solid bar: two rafters of `rac_advanced`, 8 times too heavy
before and Revit's now, and twelve round tubes of `rst_advanced` 2019, 4.6 times before and within
1% now (`reports/element-framing/RE-581-open-beam-meshes.md`).

**RE-583 (2026-12-23)** draws a sloping steel beam as its type's I section or tube where its record
box is too deep for it. A brace cut plumb at its ends stands taller than one cut square, so the depth
worked out from the box was too great and it was a solid bar. On `rst_basic` 2024 (local only) 14 braces
had 18 times Revit's volume and have 1.04 times it now. Their ends are still square, up to 0.49 ft
past Revit's, which are cut plumb (`reports/element-framing/RE-583-sloping-steel-sections.md`).

**RE-517 (2026-12-21)** ends a beam where the mesh Revit saved for it ends, on
Revit 2023 to 2027 (#1839). Revit cuts a beam back where it joins a column or
another beam, and rvt-rs drew it to the end of its location line. Where the
beam's saved mesh is one closed piece, of the beam's own section and cut square,
its ends move to the mesh's and its record says `BodyEndsSource`; its line, its
section and its `Length` stay. All 300 beams drawn along their line on the ten
BIM4LCA models with beams end where Revit's do; on Autodesk's samples (local
only) the beams and members with Revit's extents go from 555 to 941 of 942 on
Snowdon Towers Structural and from 216 to 340 of 372 on `rst_basic`, and none is
further from Revit's than before. On `rst_basic` 14 braces whose saved mesh has a
gap keep their old ends. Saves of 2015 to 2022 are as before, and no model here
has a concrete frame whose columns stand at an angle to its beams, the case #1839
was reported on
(`reports/element-framing/RE-517-beam-ends-from-the-saved-mesh.md`).

**RE-507 (2026-12-06)** writes a framing instance whose stored structural
usage is 12 as an `IfcMember` with `BRACE` on the occurrence and its type (on
a 2027 or later save on the type only, as for every member). Two cloud exports
of `rst_advanced`'s 2019 save, by Revit 2024 and by Revit 2026, write its 22
framing instances of usage 12 as `IfcMember` `BRACE`, exactly by Tag; `BRACE`
on the occurrence is measured on that save alone. A framing member takes a
beam's line and mesh values in `Pset_MemberCommon` and
`Qto_MemberBaseQuantities` (#2284). Revit 2026 also writes usage 4 as `JOIST`,
5 as an `IfcMember` `PURLIN` and 11 as an `IfcMember` `CHORD`, where Revit
2024 writes `IfcBeam` `BEAM`. A Revit 2026 save can be exported only by Revit
2026 or later, so on such a save rvt-rs writes usage 4 as `IfcBeam` `JOIST`
and usage 5 as an `IfcMember` `PURLIN`, as Revit 2026's export of
`rst_basic`'s 2026 save does on all 198 and all 102, by Tag; on other saves,
and for usage 11, it keeps Revit 2024's, a disagreement reported in #2283.
None of these cloud exports has been checked against desktop Revit
(`reports/element-framing/RE-507-framing-usage-classes.md`).

**RE-507 §9 (2026-12-24)** writes the chords of a truss (stored usage 11) as
`IfcMember` `CHORD` on Revit 2025 to 2027 saves, as each of those releases'
own export of `rst_advanced` does (local only). All 397 of its beams and members now have
Revit's class, type and GlobalIds on each of the three saves.

**RE-507 §8 (2026-12-24)** takes 2025 and 2027 saves with 2026's. Desktop
Revit 25.4's IFC4 export of Snowdon Towers Structural's 2025 save (local
only) writes its 602 framing instances of usage 4 as `IfcBeam` `JOIST` and its
25 of usage 5 as `IfcMember` `PURLIN`, by Tag, as Revit 2026 does. Revit 2024
cannot open a 2025 save either, so on 2025, 2026 and 2027 saves rvt-rs writes
usage 4 and 5 so, and Snowdon's 942 framing elements have Revit's class,
`PredefinedType` and type on all 942. Revit 2027's own exports of three of
Autodesk's 2027 samples write their 247 joists and 102 purlins so, too.

**RE-512 (2026-12-06)** writes a family instance of the Structural Foundations
category as an `IfcSlab` with `BASESLAB`, as RE-457 writes a floor of it, and a
wall foundation (`ContFooting`) as an `IfcFooting` with `STRIP_FOOTING`, on
saves of 2024 to 2027, whose records name their class. Three cloud IFC4
exports, of `rst_basic`'s 2024 save by Revit 2024 and by Revit 2026 and of
Snowdon Towers Structural by Revit 2026, write all 109 piles, round
foundations and pile caps and all 13 wall foundations so (#2281, by its
counts); on those two samples rvt-rs now writes the same 109 and 13. Bodies
are unchanged. The rule also moves `rac_basic`'s 22 and `rst_advanced`'s 294
family instances on saves of 2024 to 2027 (`rst_advanced` read on its 2027
save only), which no Revit export covers.
No isolated pad footing is in those exports, saves of 2015 to
2023 are as before, and the reporter's Revit 2027 model's footings (#1829) are
not read for their kind
(`reports/element-framing/RE-512-foundation-family-instances-and-wall-foundations.md`).

**RE-454 (2026-11-13)** puts a beam or brace in the storey of its Reference
Level, which its record's second counted reference list holds. The storey bind
read the first list alone, so on each BIM4LCA timber office file 63 beams were
in a storey other than Revit's: 47 that name two Levels in the first list (the
base constraint picked the lower, Revit's storey is the highest) and 16 that
name one there while the second list names the Level Revit puts them in
(#1842). A beam's Level is the second list's where that names any, else the
first's, the one it names or the highest of several (RE-174, RE-175), now for
the storey as it was for the `Reference Level` property. On both office files
the 63 are in Revit's storey and no other element changes storey. The second
list gives the same Level on the 2024 and the 2025, 2026 and 2027 saves of
Autodesk's `rac_advanced` (37 of 38 beams, the other naming none) and `rst_basic`
(370 of 370), where the first list's single Level changes for 10 beams from 2026
on (#1864), and within each export every Level a beam is bound to now carries
one `Reference Level` name on all its beams: Snowdon Towers Structural 942 of
942 (455 of them on no storey before), `rst_basic` 370 of 370 and `rac_advanced`
37 of 37, where 278 of 487, 37 of 366 and 4 of 16 bound beams carried another
name than the rest of their Level's. On the Revit 2015 to 2023 saves of
`rac_advanced` and `rst_basic` a beam's Level is the 2024 save's on more beams
than before and on none fewer (`rst_basic` 297 to 325 of 366). A record of
another class that names three or more Levels, and the foundations, floors and
stair runs that name none, are as before
(`reports/element-framing/RE-454-framing-reference-level-storeys.md`).

**RE-453 (2026-11-13)** gives a door or window with no curtain grid found the
curtain wall its list names when that is the one wall the list names. RE-452
left out 84 of the 268 doors that Revit's export aggregates into a curtain wall
on the four BIM4LCA offices (21 in each): each names that wall alone, its
element data names the wall at no place, and nothing else its list holds
separates it from the 184 RE-452 had (#1912). Every door of the offices and of
Snowdon Towers Architectural that Revit puts in a curtain wall names that wall
alone, and the three Snowdon doors that name a curtain wall and that Revit
leaves standalone (RE-46) name a second wall, their host. The rule as first
written in RE-452 took the named wall whatever else the list names and was a
measured negative on those three and on a Revit 2018 door; with the list
naming one wall in all it is right for 268 of 268 office doors and 6 of 6
Snowdon doors, and none is in a wall Revit's export does not put it in. The
doors and windows that are parts of a curtain wall are now the same on every
save of an Autodesk sample project (`rac_advanced` 17 on all 13 saves of 2015 to
2027, `rac_basic` 5, `rme_advanced` and `rme_basic` 17), where they differed by
release before. A door whose list names a curtain wall and another wall keeps
RE-452's rule
(`reports/element-framing/RE-453-curtain-openings-one-wall.md`).

**RE-452 (2026-11-13)** gives a door or window of a curtain wall the wall its
list names, where the element data of an id in its list names that wall too.
Doors and windows took a curtain wall only through the curtain grid their
record names, whose offsets (RE-72) are not found on Revit 2027, so the curtain
door 216844 of Autodesk's `rac_advanced` was a part of the curtain wall 162023
on the 2025 and 2026 saves and stood alone, contained in the storey, on the 2027
save, and lost the `IsExternal` its wall gives (#1865). The fallback RE-449 added
for mullions never reached openings, and RE-449's statement that this door's
match gave it the wall on both saves was wrong: a door is not one of the parts
that match runs on. The door is a part of 162023 on 2027 again, with its
`IsExternal`. The rule as first written took the named wall alone and put all
268 doors that Revit's export aggregates into a curtain wall and the four BIM4LCA
offices did not in the right one, and one door of a Revit 2018 model in a curtain
wall where Revit's export leaves it in an ordinary one: a measured negative, so
the element data has to name the wall too, which exists on Revit 2024 and later.
184 of the 268 office doors now match Revit's export, with none in a different
wall; 21 in each of the four files are still left out. 21 of the 146 exports of
the unfiltered Measure run change (the four offices, the `rac_advanced`,
`rac_basic`, `rme_advanced` and `rme_basic` samples of 2024 to 2027, and
Snowdon Towers Architectural) and no export of Revit 2015 to 2023 does
(`reports/element-framing/RE-452-curtain-openings-named-wall.md`).

**RE-451 (2026-11-13)** stops Revit 2023 from reading the element before a
furred ceiling as the ceiling's type. On Autodesk's `rac_advanced` saved by
Revit 2023 the two furred ceilings (247617 and 247677) were written as
`Ceiling-247617` and `Ceiling-247677`, with no `Pset_CoveringCommon` and no
`Pset_EnvironmentalImpactIndicators`: six parameter values short of every save
from 2015 to 2022 (#1899). A 2023 system type is the one named id of an
element's record that is the most specific (RE-111), and each ceiling names two
ids that have neither a record nor a name entry of their own: its type, 242823
`Furred Ceiling`, and the element before it (247616, 247676), whose data opens
with a list of one ElementId that reads as a name of one character. Neither
candidate's naming categories are a subset of the other's, so the ceilings had
no type. Revit 2015 to 2022 drop every element-data name of one character
(RE-180) and 2023 now drops one that is a single non-ASCII character, as its
name entries already did; a one-letter ASCII name stays, as RE-180 left it. A
probe over the 40 models of Autodesk's 2015 to 2023 samples and Einhoven finds
the choice of a system type changes for these two elements only. Of the 146
exports of the unfiltered Measure run 145 are byte for byte as before; the 2023
`rac_advanced` gains the two ceilings' type name and their
`Pset_CoveringCommon` and `Pset_EnvironmentalImpactIndicators`, and its
parameter values go from 19,973 to 19,979, as on every save from 2015 to 2022
(`reports/element-framing/RE-451-lone-names-2023.md`).

**RE-579 (2026-12-23)** closes a corner of a saved solid of flat faces, by up to 0.03 mm, where the
file records it: three planes meet there, one edge ends on that point exactly on both its sides, and
the solid so closed has no gap. It was behind a switch since #2388. All 23 beams of Autodesk's
`rac_advanced` that it draws are Revit's body, where a rectangle along their axis was ten times too
big, and so is one room of the BIM4LCA housing
(`reports/element-framing/RE-579-planar-corners-by-default.md`).

**RE-574 (2026-12-23)** puts the owner that `Global/ElemTable` gives a curtain panel or mullion
before the grids, lists and boxes that rvt-rs read a part's whole from. It's Revit's whole for
17,504 of 17,593 parts in six projects, and for the other 89, mullions of a wall that's a panel
itself, the owner's owner is. On nine files of seven projects the exports don't change. On the Revit 2019 project of #2468 the older
rules put 14 panels of a glazed roof in the curtain wall beside it
(`reports/element-framing/RE-574-owner-before-grids.md`).

**RE-571 (2026-12-23)** writes a roof of sloped glazing as Revit's export does: an `IfcRoof` with no
body of its own, and its panels and mullions as its parts. Such a roof's type is a
`CurtainRoofAttributes`, and `Global/ElemTable` gives the roof as the owner of each part. On
Autodesk's `rac_advanced` (local export) the three such roofs have exactly the 162 parts Revit gives
them, with their `IsExternal`, where rvt-rs drew three solid roofs and left the parts beside them.
The owner also settles the corner mullions that stand on two curtain walls where neither RE-72's
grids nor RE-449's element data choose between them: 2 on the BIM4LCA concrete office as built and
the 5 of `rac_advanced`'s 2027 save that RE-449 left alone. A roof without an element record is
added from its own record. On one held-out Revit 2022 project, and on the six of the Revit 2019
project of #2468 as WallanceLee measured it, name, storey and GlobalId are Revit's. Of those six
roofs' 217 panels 14 are still in a curtain wall, by one of the older rules
(`reports/element-framing/RE-571-sloped-glazing.md`).

**RE-449 (2026-11-13)** gives a curtain part that names two curtain walls and
no grid the wall the element data of its list names. Revit 2027 saves the 79
corner mullions of Autodesk's `rac_advanced` with both walls of their corner in
their reference lists where the 2025 and 2026 saves name one, so RE-46's rule
(exactly one named wall) left them without a whole and without an `IsExternal`
(#1865). Neither the order of the list nor the part's record box tells the two
walls apart, but the element data of another id of the list, the part's grid,
names exactly one of them, at offsets that move between grid kinds and
releases and are RE-72's on neither save, and that wall is the one that held
the part on 2025 for 75 of 75 parts that have such an id on each save. 74 of
the 79 mullions are now under it (the 2027 save's 34 curtain walls hold 4,458
parts, from 4,384, and 29 of them as many as on 2025), `IsExternal` lost
between the 2025 or 2026 save and the 2027 one goes from 79 to none, and the
2026 to 2027 pair of `rac_advanced` differs in 425 fields, from 573. The 5
mullions whose lists hold no such id stand alone with the `IsExternal` their
two walls share, and the curtain door 216844, which the 2026 and 2027 saves
leave out of its wall for a cause not found, is unchanged. The rule reaches
every file with a part that names two or more curtain walls and finds no grid,
not that file alone: 14 other exports of the unfiltered Measure run gain
`IsExternal` on curtain mullions (the 2015 to 2023 saves of `rac_advanced`,
9 to 79 each, and the four BIM4LCA offices, 2 to 4), values that are not
measured and not equal (Revit's export writes them as an exporter artefact
and the census counts them apart, RE-269), and two members of the BIM4LCA
timber office take the curtain wall Revit's own export puts them under
(`aggregates_vs_ifc`, `IfcMember` same whole 7,872 to 7,874). The 2023 save of `rac_advanced` was
six values short of its neighbours
([#1899](https://github.com/DrunkOnJava/rvt-rs/issues/1899), closed by RE-451)
(`reports/element-framing/RE-449-curtain-corner-mullions.md`).

**RE-445 (2026-11-11)** reads the project's display units from its
`UnitsElem` record: from Revit 2021 its `AUnits.m_formatOptionsMap` gives
every spec its display unit (133 to 150 specs on the corpus), and a family's
document inside the project keeps a `UnitsElem` of its own, named by
`m_famId`. The diagnostics report the units of length, area, volume, angle,
mass and time in `recovered_unit_identifiers` and every spec's in
`project_display_units`; Core Interior and Snowdon Towers read feet and
fractional inches where the old count of unit strings gave metres. A family
the native walk does not read takes its units from its string records where
their maps agree (Autodesk's sample families of 2021 to 2027). Revit 2015 to
2020 keep an array without spec names, which is not read. The IFC is
unchanged: values and unit assignment stay SI
(`reports/element-framing/RE-445-project-display-units.md`).

**#1359 (2026-11-05)** gives the rooms a fallback, a choice by Griffin. An
outside importer reported Autodesk's `rac_basic_sample_project` going from 14
rooms to 0 between 0.13.0 and 0.14.0, and the cause is the RE-326 rule: all 14
rooms are in Working Drawings, the second of three phases, and the last,
Learning Content, holds none (Measure run [41985023986](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41985023986) (kept: each `rac_basic` save's `diagnostics.json` in the [file list][kept-24]) on the 2016 to 2027 saves:
`room_not_in_export_phase` 14 on each, all in Working Drawings). Where no phase
is named and the project's last phase holds no room, the export now writes the
rooms of the latest phase that holds any, because rooms all in one phase
cannot overlap and the only Revit export of this model holds them. The
diagnostics name the phase and count the rooms (`room_phase_fallback`),
`rvt-ifc` and `rvt-schedule` print a line, and the Python bindings raise a
`RuntimeWarning`. Every other element still follows the last phase, a phase
named (`--phase`, `phase=`), the last included, is exact, and a project with a
room in its last phase is unchanged. It is a choice and not a measurement of
Revit's default: no Revit export made at the last phase of such a project
exists, and a project with no room in its last phase gets earlier rooms that
Revit's default might leave out. Measured (Measure run [42035308270](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42035308270) (kept: each `rac_basic` save's `diagnostics.json` in the [file list][kept-25]) at `ea0c7449`): the 12
saves of 2016 to 2027 each write 14 `IfcSpace` of kind `room` (0 before) and the
other 99 of 111 exports, held-out ones included, are byte for byte as before; the
default is byte for byte the `--phase "Working Drawings"` export and pairs 14 of
the Revit 2017 export's 17 spaces by GlobalId, and naming the last phase writes
what 0.14.0 wrote (`reports/element-framing/RE-326-room-phases.md` §9.4).

**RE-328 (2026-11-04)** finds which test of `beam_body` keeps a beam as its
record box when its element data holds one location line (#1247), and draws
one class of them. Every beam of Autodesk's 2024 samples with one line that
the check declines fails the closure of the section solve, bar 2 of Snowdon's
whose line leaves the box by up to 100 ft. 34 of the 52 are level, have no
Cross-Section Rotation and have a record box longer than their line, by at
most a foot; RE-49 took 15 of Snowdon's for beams with oblique end cuts, and
the saved mesh says they are rectangles. Those 34 (17 Snowdon, 9 rst_basic,
8 rac_advanced) are now drawn as the record box's extents along the line,
`BodySource` `partition_beam_box_along_axis`. Its direction and its section
come from the line and the box, and the section across the line is the beam's
own saved mesh's (Revit's tessellation, not an IFC export; there is no Revit
IFC of a 2024 structural model) on all 25 whose mesh decodes whole. **Its
length is the box's, not the beam's**: the mesh's ends are the body's on 16 of
the 25 and end inside it on 9, by more than 0.01 ft and at most 1 ft (the
record box's extent along the line runs past the mesh on 21 of the 25, by up
to 1 ft), so it can run past the beam at its ends. The line must be level
and within 25 degrees of a model axis, the only angles measured. The 9
rst_basic beams have no decodable mesh and sit on a model axis, where the
body is their record box. It gets no
`Qto_BeamBaseQuantities.Length` (so no `Span`, `Slope` or `Roll`) and no I
section; `AxisLength` is the line's length and `BodyLength` the body's. 16
sloped, rolled beams of rst_basic and the 2 Snowdon beams keep their box. The
beams that were drawn along their line are unchanged, and the BIM4LCA office
is byte for byte the same. The probe for a private file is
`probe_re328_beam_rejections`
(`reports/element-framing/RE-328-beam-rejections.md`). **Since RE-428
(2026-11-11, #1697)** the beam's location line gives such a beam the
`Length`, `Span`, `Slope` and `Roll` it was left without, as it does every
beam that has a line, whatever its body is drawn from; the 39 beams of this
kind in the BIM4LCA files read Revit's four values (the report holds the
counts).

**RE-604 (2026-12-24)** draws the run and the landing of a precast stair that ends in a notch from
the shape Revit saved for them, on files of Revit 2024 and later, where its sketch and its outline
have no notch. On Autodesk's `rac_basic` of 2024 both runs and the landing have the volume of Revit's
export (local only), where one of the three had
(`reports/element-framing/RE-604-notched-stairs.md`).

**RE-590 (2026-12-24)** gives a beam or brace its `Span`, `Slope` and length from the line its own
record names (`FamInstCurveDriver.m_pCrv`), where the search in its data found none: 17 of the 67
framing elements of a contributor's truss, and 333 beams of `rst_advanced` that columns cut. The
length is the one its drawing symbol stores (`StructSetbackSymFamRef.m_Length`), up to 0.96 mm off
the line's. And `Roll` is the rotation the record stores, not only where that's 0. On five projects
(local only) `Span` is Revit's on all 1,788 framing elements, where it was on 1,341, and `Roll` on
1,786, where it was on 1,262 (`reports/element-framing/RE-590-framing-lines-and-rolls.md`).

**RE-281 (2026-10-30)** reads the project's phases and each element's saved
parameters on Revit 2015 to 2022, experimentally, and the phase order on
Revit 2023, which `native_element::decode_base` refused with every 2015 to
2023 record because it took `Identifier` for the 8-byte `m_id64` of Revit
2024: before 2024 it is a 4-byte `m_id`. On Autodesk's 33 sample projects of
2015 to 2023 every file lists its phases (two or three) and no element is
left out of the last; on BIMcollab's Revit 2015 example 8 are, none of them
written. So no export moves. Parameters, read by name, hold the values of the same
project's Revit 2023 copy (932,645 equal, 243 different, over 23 projects).
Every other native reader (types, stairs, symbol cuts, mullion hosts, ports,
saved meshes) stays on 2023 to 2027, and a record that needs the
extensible-storage catalogue before Revit 2021 or is one of 2015 to 2017's
`VarSketch` records is refused. BIMcollab's 16 footings name no Level: their
Element base, `-1001352` and `-1002062` are all unset, as are the 15
columns', which Revit still puts on a storey (#879;
`reports/element-framing/RE-281-native-admission.md`).

**RE-283 (2026-10-30)** reads a wall's type Function and the project and
shared parameters named for `IsExternal` or for a standard property from the
saved parameters on Revit 2015 to 2023, experimentally, so a wall's
`IsExternal` and any parameter named for a property are written there as on
2024 and 2025 (RE-193, RE-194). The Function is equal to the same project's
later copy on 1,982 of 1,983 walls (24 pairs of 2015 to 2022 against 2023; the
other is an edit between the saves). Against Revit's exports: BIMcollab's 114
walls' `IsExternal` and `LoadBearing`, which two parameters on the walls
give, and modelo_bim's 4 walls' `IsExternal`, which the Function gives, are
all Revit's value where they were missing. 36 of 94 exports of the unfiltered
run move, all files of Revit 2015 to 2023
(`reports/element-framing/RE-283-wall-function-and-named-parameters-pre2024.md`).

**RE-284 (2026-10-30)** writes each wall's `ExtendToStructure` on Revit 2015 to
2023, experimentally, from the same flag of its native record that RE-228
reads on 2024 and 2025: a `JoinToRoofGStep` with `m_baseOrTop` 1. Against the
same project saved by a later release it is equal on all 1,983 walls both
files hold (24 pairs of 2015 to 2022 against 2023) and on the 249 walls of the
2023 samples against their 2024 copies. Revit's own exports agree on the 114
walls of BIMcollab's Revit 2015 example and the 4 of modelo_bim (a Revit 2023
file), all false: the value true is measured against an export on 2024 and
2025 only. 36 of 94 exports of the unfiltered run move, all of files of
Revit 2015 to 2023, and every file of 2024 to 2027 is identical
(`reports/element-framing/RE-284-wall-top-join-pre2024.md`).

**RE-285 (2026-10-30)** writes `LoadBearing`, true, on every structural column
and structural framing element, as Revit's exporter gives it by category,
unless the element's own parameter named for it says otherwise; on Revit 2015
to 2023, experimentally, it also writes their `IsExternal`, not external, the
calculation's last step. Against Revit's exports: BIMcollab's Revit 2015
example 91 of 91 beams and 15 of 15 columns for each property, modelo_bim (a
Revit 2023 file) 8 of 8 beams and columns for `IsExternal` and 9 of 9 for
`LoadBearing`, and the BIM4LCA office as built all 289 columns, none
different. A parameter named for it on the element's type is not read. 58 of
94 exports of the unfiltered run move: every file with structural columns or
framing (`reports/element-framing/RE-285-structural-load-bearing.md`).

**RE-429 (2026-11-11)** writes a wall's `LoadBearing` as Revit's exporter
calculates it: true when the Structural box of its native record is set and
its usage is Bearing, otherwise false, and a floor's from its Structural box
and an unchecked stair's as false, all on Revit 2024 and later; a parameter
named for the property still replaces it. Against Revit's exports: 4,006 of
4,253 walls of the BIM4LCA models, the R2025 models and RE1, 294 of 313 slabs
and all 168 stairs, none different, and the 138 walls of the held-out models
of Revit 2024 to 2027. A stair with a checked box, a wall whose usage is Shear
or Combined, and walls, floors and stairs before Revit 2024 are left without
(the older models show only the false state, so nothing is written for them;
Vitoria's 247 walls are the ones the census counts apart)
(`reports/element-framing/RE-429-structural-load-bearing.md`).

**RE-450 (2026-11-13)** cuts each door's and window's opening on a Revit
2015 to 2023 save to the outline its symbol cuts (`m_pCutLoops`), placed by
the instance's own transform (`InstanceInfo.m_Trf`), as #227 does on 2024
to 2027, and writes the outline's extents as its `OverallWidth` and
`OverallHeight` (RE-215); before, the opening was the element's record box,
frame and trim included. On every save of Autodesk's `rac_basic` and
`rac_advanced` from 2015 to 2023 the 26 and 107 openings are the 2024 save's
within 0.001 m, but for 24 `rac_advanced` windows that are its size and
0.0075 m off it on the 2015 to 2020 saves, as before; 34 of 60 local files
are unchanged, every 2024 and 2025 file among them
(`reports/element-framing/RE-450-opening-cut-loop-pre2024.md`).

**RE-448 (2026-11-12)** sets each door and window of a Revit 2015 to 2023
save in the wall its own native record names (`m_hostId`), where the
reference list's nearest wall is another plain wall: RE-245's rule, which
ran on 2024 to 2027 only and read the host only in 2024's 8-byte
ElementId. Autodesk's `rac_advanced` has 28 doors and windows and
`rac_basic` one rebound on every save from 2015 to 2023, each now in the wall
the same project's 2024 save sets it in, its opening's centre and faces
within 0.0005 m of the 2024 opening's; nothing else changes on 58 local
files of 2015 to 2023
(`reports/element-framing/RE-448-opening-native-host-pre2024.md`).

**RE-456 (2026-11-12)** writes, on Revit 2015 to 2023, the openings RE-321
writes from the steps of a wall's native record: a rectangular wall opening's,
a door's in a second wall, a cabinet's and a curtain wall's. A 2015 to 2023
step names its cutter in a 4-byte ElementId, which the reader took only in
2024's 8-byte shape, and the records of 2015 to 2022 were not read. A
rectangular opening of 2015 to 2018 saves its rectangle only in the wall's
face, `[u, v]` along the wall's location line and up from it, and is placed
on that line; on 2019 to 2027, which save both, the two agree on all 220
local openings. Autodesk's `rac_basic` gains its two rectangular openings and
`rac_advanced` its one on every save from 2015 to 2023, each equal to the
same project's 2024 save in placement, outline and depth, and BIMcollab's
Revit 2015 structural example gains 18, the 15 that Revit's own export of
it holds each equal to that export's in placement, outline and depth
(`reports/element-framing/RE-456-wall-cut-openings-pre2024.md`).

**RE-440 (2026-11-12)** finds that the 24 records the Revit 2023 ArcWall
pattern matches on `Revit_IFC5_Einhoven` are none of them walls: their
ElementIds' native records are 15 curtain panels and 7 curtain grid lines, and
2 have no ElementId. A match is now kept only where its native record is an
`ArcWall` or `SWall`, which leaves none on any local file. Einhoven's one
`Level` is its storey (a lone 2015 to 2023 Level is kept where the file's
native `Level` records are that one alone), and a 2023 wall whose type is a
`NewCurtainWallType` is an `IfcCurtainWall` named by that type, aggregating
the panels that name it. Einhoven exports 1 wall, 1 curtain wall of 24 panels
and 2 windows on `Level 1`, where it exported 26 walls, 9 panels and 4
storeys; 2023 `rac_basic`'s 9 curtain walls take the type name its 2024 and
2025 saves give them; a curtain wall whose panels carry its body is no longer
reported as missing one. No other 2015 to 2023 export changes
(`reports/element-framing/RE-440-einhoven-curtain-wall.md`).

**RE-327 (2026-11-04)** rebuilds a family's extrusions from their own records:
the sketch's `CurveElem` lines and arcs (in the family's coordinates), chained
into loops, placed in the `SketchPlane`'s frame and swept between the
extrusion's two `Double` parameters. Against the mesh Revit saved for each
form, the 24 extrusions of the family corpus (12 releases) match within
0.001 ft and so do all 6,172 extrusions of Autodesk's 58 sample projects
(Revit 2015 to 2027) whose saved mesh decodes whole (by the report's §4
criterion: volume within 1%, bounding box, vertices and surface samples
within 0.01 ft): 6,093 with the sketch
plane's normal as its matrix gives it, and 79, a down-facing plane that is
not flipped and whose extrusion reads `m_alwaysRefPlaneNorm` false, with the
normal reversed (a rule found on those 79). Ellipses (137 forms) were
refused; they are read now (RE-611: on the 13 `rac_basic` saves all 130 are
built and all 117 with a complete mesh match it, and so do the 7 and 6 of
Snowdon Towers, local only). Sweeps are read since RE-626: a
planar path of lines and arcs, sketched or a `Path3d`, with a sketched
profile or a profile family's type, mitred at corners; on 26 local sample
saves and the two 2014 Stertil families all 393 with a complete saved mesh
match it (202 of them with a profile family; a corner at an arc is held to
partial meshes only), and 36 others are refused by name. Swept blends are
read since RE-627: a path of one line or one arc and two profiles of as many
curves, paired at the turn whose curves start nearest; all 31 with a complete
saved mesh match it, and the 21 whose profiles differ in curve count are
refused. Two open sketches (26), sweeps,
revolutions, blends and voids' cuts are not drawn. The 2014 family of Discussion #112 is in
the releases read since RE-489, but its 85 of 86 is not measured: the one
run that put the probe on it (47475546333) could not fetch the family. The 79 are
reversed by default, a rule found on them and not held out; every instance in
an export is checked against its own mesh. `rvt-ifc --family-extrusions`
(opt-in; the default export is unchanged, hash for hash on 34 of 34 models of Measure run [41884073888](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41884073888) (kept: each model's `ifc.sha256` on both sides; [file list][kept-26]), 111 of 111 at the earlier heads) draws an
instance from its family's extrusions where they reproduce its saved mesh.
On Core Interior, RE1 and the BIM4LCA office files the first run (`aaa38de8`, before
the flat-arc rule), which drew arcs as arcs, replaced 335 bodies; of the 251 the body scorer matched, 250 had
Revit's vertices within 0.001 ft of their surface and one did not: Revit 26.2's
IFC2X3 export draws that circle (0.2292 ft) as an `IfcCircleProfileDef`, which
IfcOpenShell cuts into 27 chords, and two half arcs of it come out as 28, so
no vertex coincides (a count mismatch, reproduced and measured in
`reports/element-framing/RE-327-family-extrusions.md` §11). That count
mismatch is the default tessellation's, not a difference of shape: the bar for
a body both files write as true curves is the fine tessellation (RE-331 §8,
the maintainer's decision on #1355). Revit 24.0.5's IFC4 export of the office
writes a circle as half arcs and Revit 26.2's IFC2X3 export as an
`IfcCircleProfileDef`. Every arc is written as the arc, whatever its radius
(#1366). Measured at `34750454` (Measure runs [41884078892](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41884078892) (kept: the bodies replaced in each model's `diagnostics.json`, the bodies scored in its `family_extrusion_bodies_vs_ifc.txt`; [file list][kept-27]) and [41884639625](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41884639625) (kept: each model's `ifc.sha256` on both sides, held-out models left out; [file list][kept-28]),
RE-331 §9.1): 335 bodies are replaced (Core Interior 37, each office file 129,
each terrain file 11, RE1 Architecture 8, Electrical 8, Mechanical 1, Plumbing
1), where the 0.12 ft rule of #1352 replaced 66 and kept 269; 251 of them are
scored by `mesh_bodies_vs_ifc` (the 42 per office file written as `IfcSpace`
are scored by `space_profiles_vs_ifc`), and all 251 hold "ref on ours", both
directions within 0.001 ft and the volume within 0.01%: 187 are decided by the
fine tessellation, the bar for a body both files write as true curves (the
arcs: 78 in each office file, 11 in each terrain file, 6 in RE1 Electrical and
1 in RE1 Architecture, and 2 circles of 0.12 ft or less), and 64 by
IfcOpenShell's default one; 6 of the 53 exports move against `main`'s (the
office files, the terrain files, RE1 Architecture and Electrical), each only by
the bodies the rule kept, none held-out, and no row that passed on `main`
fails. At `aaa38de8`, before the flat-arc rule, the first arc run had 250 of
the 251 within the default tessellation's bar, the one that did not being a
count mismatch between its default tessellation of Revit 26.2's IFC2X3 circle
profile (27 chords) and of two half arcs of it (28) (run [41805333248](https://github.com/DrunkOnJava/rvt-rs/actions/runs/41805333248) (kept: [RE1 Architecture][kept-29], and each model's `family_extrusion_bodies_vs_ifc.txt` in the [file list][kept-30]), RE-327
§11). The flag reads Revit 2024 to 2027
(measured on 2024 and 2025); an earlier file has no instance transform that
reads, so nothing is replaced (`reports/element-framing/RE-327-family-extrusions.md`
§9).

**RE-350 (2026-11-05)** measures why three categories stay unread, on 59
models with a Revit export and Autodesk's samples (Measure runs [42097940515](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42097940515) (kept: [Snowdon Towers Structural][kept-32]),
[42108271073](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42108271073) (kept: [`rst_basic`][kept-33], [`rac_basic`][kept-34], [`rac_advanced`][kept-39], each the 2023 save); `probe_re350_category_stages`, under its earlier name
`probe_re348_category_stages` at `32586847`; #1444, #1445, Discussion #1241).
The files hold them as frames, the same on every save of 2020 to 2027: 346
`Rebar` on `rst_basic` (14 on Snowdon Towers Structural), 16 Structural Beam
Systems on `rst_basic` (15 with a body) and 1 on `rac_advanced`, 3 placed
Furniture Systems on `rac_basic`. No Revit export measured holds a reinforcing
bar (0 of 60), and the only export of a project with a beam system, the
three.js IFC2X3 export of `rac_advanced`, holds neither it nor any of the
project's 38 framing members (23 of them the system's), so neither is added.
Furniture Systems are `IfcSystemFurnitureElement` in the public IFC4 export of
the 2018 `rac_basic` (RE-326 section 5, read locally): the 3 placed Furniture
Systems of that save are all in it (3 of 3), none written that it lacks;
the category meets the rule, and RE-352 below adds it. Revit's exporter has
code for rebar and beam systems (revit-ifc, CLEANROOM source 5), so the
absence of an export is not evidence that Revit never writes them. On
`rac_advanced` and `rac_basic` the sweep reads
1,349 panels, 3,276 mullions and 100 doors, and 44 panels, 144 mullions and 16
doors, on all eight saves of 2020 to 2027, every placed frame written. The 192
panels, 1 door, 4 mullions and 2 panels that RvtIO counts beyond them on its
2023 files are `FamilyInstance` records in the main model that every save
2018 to 2027 holds with no frame, so no stored bounding box; the public IFC4
export of the 2018 `rac_basic` holds none of the 6, and the IFC2X3 export of
`rac_advanced` none of the 193. Their family types are not read from the file
(`reports/element-framing/RE-350-unread-categories-and-rvtio-extras.md`).

**RE-352 (2026-11-05)** exports Furniture Systems (`OST_FurnitureSystems`,
#1444) as `IfcSystemFurnitureElement` with no `PredefinedType`, from their
element records on every release the exporter reads, where `category_map` gave
`FurnitureSystem` the class `IfcFurniture` and nothing produced it. It rests
on one project and 3 elements: Revit's public IFC4 export of Autodesk's 2018
`rac_basic` holds 3 `IfcSystemFurnitureElement`, and the 3 the head writes for
that save are its 3 by `Tag`, none extra and none missing, with record boxes
equal to Revit's bodies to 0.0000 ft (counts and distances; the export has no
licence and nothing is quoted from it; Measure run [42135914864](https://github.com/DrunkOnJava/rvt-rs/actions/runs/42135914864) (kept: each model's `ifc.sha256` on both sides; [file list][kept-31]) on `4ca938ad`).
That export writes no property set on its 3, so no `Reference` is written. It
contains all 3 in a space; rvt-rs contains 2 of the 3 in a space on Revit 2024
and later only, as for every furniture class, and the third has no Level and
stays in the building. Type objects are not written, though Revit's export
types all 3. In that run 13 of 111 exports move, every `rac_basic` save of 2015
to 2027, each by 3 `IfcSystemFurnitureElement` and nothing else, 98 are byte
for byte main's, and the same-project gates pass (the three `rac_basic` saves
among their 9 samples hold the category). No other model in Measure places a
Furniture System
(`reports/element-framing/RE-352-furniture-systems.md`).

**RE-641 (2026-12-25)** writes a family of any category but a mass, with the class Revit gives it
(#2547). 22 categories were left out, among them medical equipment, security and nurse call devices,
signage and the parts of bridges. A project with one family of each of the 61 that take one was made
and exported by Revit 2024, 2025, 2026 and 2027 (local only), and all four agree on every class and
kind. A framing family that wasn't placed as a beam or a brace is an `IfcBuildingElementProxy`, as in
Revit's exports. No project at hand but that one holds most of these
(`reports/element-framing/RE-641-families-of-every-category.md`).

**RE-640 (2026-12-25)** writes `NOTDEFINED` as the kind of light fixtures, ducts, pipes, their
fittings, air terminals, appliances and the like where the project leaves it open, on files of Revit
2024 to 2026, and `STANDARD` on the type of a basic wall, on files of Revit 2022 to 2026. System
furniture and slab edges have their types (`reports/element-framing/RE-640-kinds-and-types-left-open.md`).

**RE-629 (2026-12-25)** reads a saved mesh that holds one normal for each facet on every element, not
only on trees and people. Two toilets of the BIM4LCA office were boxes, 346 mm off, and are within
7 mm now (`reports/element-framing/RE-629-meshes-with-one-normal-a-facet.md`).

**RE-591 (2026-12-24)** takes an element's class and predefined type from the shared parameters
`IfcExportAs` and `IfcExportType` (or `IfcType`) on Revit 2015 to 2022, by their names, on the element
or its type, as Revit's exporter does (#1695). Furniture, railings and roofs without one get
`NOTDEFINED`. All 12 elements and 12 types of two files that Revit 2020 saved are as in its own export
(`corpus/original-furniture-2020`), and on held-out files of Revit 2020 to 2022 (counts only) 12 of 12
pieces of furniture, 2 of 2 railings and 3 of 4 roofs. Revit 2023's built-in parameters aren't read yet
(`reports/element-framing/RE-591-export-parameters-by-name.md`).

## Performance

Opening a large project is no longer a minutes-long wait. Every partition
consumer used to open the CFB stream and inflate all its gzip members for
itself — once per `BuiltInCategory`, once per sweep, and again for the
diagnostics pass — which on `2024_Core_Interior.rvt` meant re-inflating
178.9 MiB of `Partitions/*` more than twenty times per export. #266
memoises the inflate on the `RevitFile` handle, screens string candidates
on the raw UTF-16 code units before decoding rather than after, and uses
`memchr::memmem` for the category substring sweep.

Measured on Apple Silicon / macOS with `/usr/bin/time -l`, best of three,
against `main` at `8425a3f` (that is, *after* #267, #268 and #269):

| `rvt-ifc --mode geometry` on `2024_Core_Interior.rvt` | before | after |
|---|---:|---:|
| wall clock | 26.07 s | **1.69 s** |
| peak RSS | 2641.4 MiB | **490.1 MiB** |

`Revit_IFC5_Einhoven.rvt` (913 KB) is the control: 0.44 s / 25.1 MiB to
0.12 s / 20.7 MiB. Under `tools/perf_budget.py --require-category medium`
the three heavy rows go `element_decode` 6116 ms / 1858.0 MiB to 919 ms /
478.5 MiB, `ifc_export` 17880 ms / 2642.0 MiB to 1454 ms / 516.2 MiB and
`viewer_parse_render` 18014 ms / 2642.6 MiB to 1469 ms / 498.8 MiB; every
budget passes afterwards where all three failed on peak RSS before. No
budget was changed to make that true.

**The IFC output is byte-identical.** Both emitted STEP files match the
pre-change binary once the two wall-clock stamps the writer emits are
normalised (`FILE_NAME` and the `IFCOWNERHISTORY` epoch). This comparison
was made before `rvt-ifc` honoured `SOURCE_DATE_EPOCH`; with it set, those
two fields are now pinned and two exports are byte-identical, as
[`tests/reproducible_outputs.rs`](../tests/reproducible_outputs.rs) checks.

In the browser the same change takes the 33.7 MB Core Interior demo from
about 28 s to **about 3 s** of decode, measured live on the deployed
site (6.7 s including the 32 MB download). The viewer's loading card
opened with an "about N s" hint from that measurement —
`DECODE_BYTES_PER_SECOND` is 11 MB/s since #271, up from the 1.15 MB/s
the pre-#266 figure implied. It is a laptop's figure, and since #1195 the
card shows the decoder's own progress as soon as it reports (see
[`viewer-api.md`](viewer-api.md#decode-progress)).

## Capability Matrix

The capability matrix is [`support-matrix.json`](support-matrix.json): every
capability, its status ceiling, its evidence and what it means for a user,
checked by `tests/support_matrix.rs`. `rvt-capabilities --matrix -f text`
prints it from any installed build.

## Roadmap Position

- **v0.31.0** (2026-12-23) is the latest release: crates.io (`rvt` and
  `rvt-rs-mcp`, both published from the tag), the `rvt` wheels and sdist on
  PyPI, GitHub Release archives for Linux, macOS and Windows, and the container
  image, each checked from its published artifacts ([`install.md`](install.md));
  docs.rs had built `rvt` when they were checked (`rvt-rs-mcp` is a binary crate
  with no documentation there). Against 0.30.0, over the elements that rvt-rs's
  export and Revit's own both hold on 42 public models, walls with Revit's body go
  from 68.4 to 88.7 % and all bodies from 92.5 to 94.8 %, quantities equal to Revit's
  from 93.4 to 94.3 % and property values from 95.3 to 95.5 %; 15 of 388,212 values
  are different, as in 0.30.0. Those models are what the rules are worked out on. On
  ten projects that are kept apart, counts only, all bodies go from 27.1 to 51.8 % of
  4,265 and walls from 37.4 to 39.5 % of 1,284 (Measure run
  [51438294665](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51438294665)). A file
  from Revit 2023 or later takes 0.90 to 1.04 of 0.30.0's time on 16 files. On 21 of
  Autodesk's samples from Revit 2016 to 2021 it's 1.17 to 1.65, since files from 2015 to
  2022 are drawn from their saved shapes now. `[0.31.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what
  each change measures and what it does not.
- **v0.30.0** (2026-12-22): published on every channel, each checked from its
  published artifacts. Against 0.29.0, elements with Revit's materials went from 92.1 to
  99.8 %, those in Revit's room or space from 90.4 to 100 % and walls with Revit's body
  from 58.5 to 68.4 % on 42 public models. `[0.30.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) has the rest.
- **v0.29.0** (2026-12-09): published on every channel, each checked from its
  published artifacts. It ships serde_json 1.0.157, closing
  RUSTSEC-2026-0649, -0650 and -0659 in the 1.0.154 that 0.28.0 was built with:
  the published `rvt-rs-mcp` 0.29.0 crate's packed `Cargo.lock` pins 1.0.157,
  so `cargo install rvt-rs-mcp --locked` no longer installs 1.0.154. On Revit
  2015 to 2023 saves, foundation family instances are `IfcSlab` `BASESLAB` and
  wall foundations `IfcFooting` `STRIP_FOOTING`, as from 2024, and foundation
  slabs write `IsExternal` (#2281, #2336, RE-514); wall foundations are named and
  typed from their native record on every release (#2318, #2333, RE-513); a
  Revit 2023 save's storeys take their Level type as `Reference` (#2326);
  columns, beams and casework drawn from their own geometry take their own type
  GlobalId (#2299, RE-167); and two research readers serve a sheet printer,
  `rvt::research::symbol_graphics` and the views reader on Revit 2015 to 2023
  files (#2288, #2289, both contributed by puzzbobb). Against 0.28.0, 57 of the
  127 measured exports differ, each traced to one of these; on the BIM4LCA files,
  scored against Revit's own exports, 1,543 more type GlobalIds equal Revit's,
  and on the held-out project saved in Revit 2023, 16 more values equal Revit's
  and none differs. What it does not measure: foundations on saves from 2015 to
  2022 rest on two upgraded exports of `rst_advanced`'s 2019 save and the
  exporter's source, and BIMcollab's Revit 2015 export writes its 16 foundation
  family instances as `IfcFooting`, as 0.28.0 did (#2281 stays open); the
  own-type rule on Autodesk's 2024 to 2027 samples has no Revit export on
  Measure, and the casework entry rests on one element; the office at permit
  writes one column type more than Revit's, not yet traced. `[0.29.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what it
  does not.
- **v0.28.0** (2026-12-06): published on every channel, each checked from its
  published artifacts. `rvt-ifc --site` writes the project's site with
  its latitude and longitude and turns its placement as Revit's export does, and
  `rvt-info --site` reports them (#2218, RE-505); on structural models braces
  and, on Revit 2026 saves, purlins are `IfcMember`s and joists `JOIST` beams
  (#2283, #2295, #2298, RE-507), a member takes a beam's line quantities and a
  vertical one no `Slope`; foundation family instances are `IfcSlab` `BASESLAB`
  and wall foundations `IfcFooting` `STRIP_FOOTING` on Revit 2024 to 2027 saves
  (#2281, RE-512, contributed by puzzbobb); sprinklers are read (#2277,
  contributed by oguzhanakk); several saved-mesh readers close gaps that left
  bodies as boxes (#2276 and #2278 to #2280, contributed by oguzhanakk, and
  #2296, by shifatrHtH); on Revit 2027 saves, flight and stair types
  Revit 27.3's exporter cannot name are `USERDEFINED`, as it writes them (#2302,
  #2315, both breaking); and IFC4 files name an IFC4 view definition in their header
  (#2253). Against 0.27.0 every export's digest moves with that header; on the
  BIM4LCA files, scored against Revit's own exports, 510 wall and 84 beam base
  quantities are now written, all equal to Revit's, and the housing's precast
  stairs take Revit's type and names. What it does not measure: the site's
  placement stays at the internal origin, short of where Revit's
  shared-coordinates export puts it; joists and purlins rest on Revit 2026's
  cloud export of one sample's 2026 save, not checked against desktop Revit;
  the 2027 types change one flight type and one stair type, on Autodesk's
  `rac_basic` 2027 save, which no Revit export checks; precast stair types on Revit 2025 to 2027 saves
  have no export to check; sprinklers were matched against Revit's export on one
  save (`rme_basic` 2024); and foundations on saves before 2024 keep their old
  class. `[0.28.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what it
  does not.
- **v0.27.0** (2026-11-30): published on every channel, each checked from its
  published artifacts. It writes a Revit
  2024 ramp that Revit's export writes as a container as Revit's export does,
  with an `IfcRampFlight` carrying the ramp's body, its type's name, its width,
  its material and its volume (#2007, #2186; RE-499, RE-501, RE-502); in the GLB,
  a door, window or lamp whose saved parts are of glass and other materials
  draws its glass at that material's alpha (#2112); the coordinated join and
  the plane anchor are on in every export (#2085, RE-498); and research callers
  can choose saved-mesh recovery for each attachment (#2206, contributed by
  shifatrHtH). Against 0.26.0, 18 of the 127 measured exports differ, and no
  held-out export moves; on the twelve BIM4LCA files, scored against Revit's own
  exports, the 20 flights' `Reference`, `Width`, `NetVolume`, material,
  `PredefinedType` and name all equal Revit's, and 16 of them sit on a different
  storey from Revit's, as their ramps already do. What it does not measure: which
  ramps stay plain rests on one project, the plane anchor moves one body that no
  Revit export checks and the coordinated join fires on no measured model, and 7
  of the BIM4LCA housing's 17 doors stay boxes in the GLB. `[0.27.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each change
  measures and what it does not.
- **v0.26.0** (2026-11-27): published on every channel, each checked from its
  published artifacts. It draws more of the geometry Revit saves in the
  file: faces whose profile is a Hermite spline (#2094, RE-492) and cylinder
  faces bounded by two trim loops (#2102, RE-494) are drawn from the saved
  graphics, and two round faces that share an edge meet along it (#2104,
  #2111). A monolithic landing gets its family and type object (#2046); a
  ceiling in pieces takes the area of the piece Revit's export names (#1209,
  RE-486); a ceiling is written as a covering whatever its type says, as
  Revit's export writes it (#2074); a wall end whose join step names an omitted
  target stops flat at its partner's near face (#2068, RE-488); a beam whose
  record box is more than five times its saved mesh across its line is drawn
  from the mesh (#2164); the saved-graphics value limit can be raised from Rust
  and from `rvt-ifc --saved-mesh-graph-values` (#2157, #2166); and a research
  catalog reads a file's views, sheets and placed viewports (`rvt-views`, built
  only with `unstable-research`, #2159). Against 0.25.0, 38 of the 126 measured
  exports differ, and 35 of the 102 `diagnostics.json` files; 24 of the 38 have
  no Revit export on Measure, and on the other 14, scored against Revit's own
  exports, the property, quantity, element name and `PredefinedType` censuses
  lose no value equal to Revit's and gain none that differs. What it does not
  measure: most of the newly drawn bodies are on Autodesk's samples, which no
  Revit export checks; the BIM4LCA office's grab bars are drawn round where
  Revit's export draws their legs square (1.11 of its volume); the beam rule
  fires on no measured model; two rules rest on one building and one on one
  ceiling. `[0.26.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each change
  measures and what it does not.
- **v0.25.0** (2026-11-15): published on every channel, each checked from its
  published artifacts. It fixes a way to take unbounded memory with a
  crafted stream (`ScanOptions::default()` stops at 16,777,216 candidates and
  sets `PartitionScan::truncated`, #1833) and writes more of what Revit's own
  export writes: beams whose copies in several partitions disagree get `Length`,
  `Span`, `Slope` and `Roll` (#1719, RE-428); a hollow rectangular tube beam is
  drawn as that tube with its six base quantities (#1698, RE-470); a wall end
  that a joined wall's face lies inside is cut back (#1474); a door's opening in
  a second wall is written where the two walls span the same heights (#1165,
  RE-471); a door set in a curtain wall is placed on Revit's axes (#1494,
  RE-474); more walls get their side areas, `GrossVolume` and `Height` (#1046);
  a cut ceiling and a roof fitting Revit writes as a covering get `GrossArea`
  (#1209, RE-480, RE-484); a mullion beside an overlapped one gets its
  `NetSurfaceArea` (#1803); a door or window of Revit 2015 to 2023 that the
  reference-list join leaves untyped is typed from its native record (#1603,
  RE-477); a Revit 2023 curtain wall gets its `Length` and a wall record of
  Revit 2015 to 2023 is read with its control joins (#1584, RE-364); and the
  columns and footings of a Revit 2027 structural model reach their storeys
  (#1842, RE-469). Against 0.24.0, 44 of the 127 measured exports differ, and 57
  of the 102 `diagnostics.json` files; 29 of the 44 have no Revit export on
  Measure, and on the other 15, scored against Revit's own exports, no count
  that equals Revit's falls and none that differs from Revit's rises but the
  type objects of the spent Vitoria, which differ from Revit's in Name and
  GlobalId (#1603). What it does not measure: the Revit 2027 storeys rest on one
  reporter's model (counts only); the tube beams on the 8 of the BIM4LCA
  concrete office; a ceiling's or roof fitting's `GrossArea` on the BIM4LCA
  office and housing; a curtain wall's `Length` before Revit 2024 is held to the
  same project's 2024 save, and an ordinary wall's `Length` is written there on
  8 walls of one held-out Revit 2021 project, which no quantity of its IFC2X3
  export checks and the length of Revit's own `Axis` does (8 of 8 within
  1e-4 ft, #2069); the types of Revit 2015 to 2023 doors and windows are
  checked against three projects' exports, two of them IFC2X3 and counted
  apart, and their type objects' GlobalIds are not Revit's. `[0.25.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what it
  does not.
- **v0.24.0** (2026-11-14): published on every channel, each checked from its
  published artifacts. It closes #1713: on the 42 models with a public
  Revit export, every one of the 58,665 elements both exports hold has Revit's
  `PredefinedType` (railings, doors, proxies, ramps and geographic elements are
  new in this release), and a Revit 2024 or later file whose export parameters
  differ between its partitions gives each element its current copy's value. A
  ramp's railings are its parts (#1988); a gutter is an `IfcFlowSegment` typed
  by an `IfcPipeSegmentType` `GUTTER` (#1989); a multistory stair is written
  once on each storey it repeats on (#1977, RE-463); a ceiling in pieces has its
  piece's `GrossArea` (#1209, RE-465); and a wall under a roof drawn from its
  slopes is cut along the roof's underside (#1478). The export notes count the
  storeyless elements honestly (#1842), and the Semantic check finds its
  artifact on every Measure run (#2010). Against 0.23.0, 72 of the 126 measured
  exports differ, and 29 of the 102 `diagnostics.json` files; 28 of the 72 are
  Autodesk's sample projects, which no Revit export covers, and on the other 44,
  scored against Revit's own exports, no count that equals Revit's falls except
  those the changelog names (the saved-mesh `IfcCovering` row that the gutters
  leave, and the plan-outline and layer counts of the roofs now drawn from their
  saved meshes), and none that differs from Revit's rises but 4 floors of one
  held-out Revit 2020 file, whose layer sets leave out Revit's 0-wide membrane
  layers (#1805, RE-466). What it does not
  measure: `PredefinedType` stays unset on some held-out pairs of Revit 2023 and
  earlier (counts only: 4 of 12 roofs, 1 of 5 stairs, 1 of 5 stair flights, 12
  of 60 furniture and 2 of 10 railings; none differs); a ceiling's piece
  `GrossArea` rests on the one building that holds ceilings in pieces, and a
  multistory stair's copies are inferred from three groups of one building;
  `NOTDEFINED` on ramps and geographic elements is measured on Revit 2024 only
  (on railings 2024 to 2026); a wall under a roof is measured against Revit's
  exports on 2025; and the layers of a type whose copies disagree are measured
  on one Revit 2020 file. `[0.24.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives
  what each change measures and what it does not.
- **v0.23.0** (2026-11-14): published on every channel, each checked from its
  published artifacts. It writes more of what Revit's own export writes
  and narrows rules that audits found wider than their evidence: a wall of a
  curtain wall type is an `IfcCurtainWall` on Revit 2023 to 2027 whether or not
  a mullion names it, and a curtain wall that is the host panel of another is
  not one (#1960); a roof, stair, stair flight or building element proxy with no
  predefined type of its own gets Revit's `NOTDEFINED` (#1713); a sloped floor
  gets its `Qto_SlabBaseQuantities.Depth` and `GrossVolume` (#1208); a door's or
  window's `FireRating` is read from its saved parameter (#1507); a column whose
  saved mesh is a prism of another section than its type's rectangle is drawn
  from the mesh; the doors and windows of Revit 2015 to 2023 cut the outline
  their symbol cuts and carry its `OverallWidth` and `OverallHeight`; a
  material's colour reaches IFC viewers; and a file that stores no project GUID
  gets the project, building and site GlobalIds Revit's export gives them, from
  the GUID in its history header (RE-459). Against 0.22.0 all 146 measured
  exports differ, and 120 of the 121 `diagnostics.json` files; 79 of the 146
  have no Revit export (Autodesk's 59 sample projects, 19 families and
  Einhoven), and on the other 67, scored against Revit's own exports, no count
  that equals Revit's falls and none that differs rises. What it does not
  measure: a horizontal bracing's `BRACE` type is checked on a reporter's counts
  of one structural model (#1841); `NOTDEFINED` on stairs and flights is
  measured on Revit 2024 only (#1713); a multistory stair is written once where
  Revit's export writes it once per storey, so Snowdon Towers' three lack 53
  entities (#1977, RE-463); and no Revit export holds a curtain wall without a
  mullion, so what Revit writes for `rme_basic`'s two rests on the source of its
  exporter (#1960). `[0.23.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what
  each change measures and what it does not.
- **v0.22.0** (2026-11-13): published on every channel, each checked from its
  published artifacts. It limits what
  a crafted Revit file can make the MCP server, the command-line tools, the
  Python bindings and the viewer do: `rvt-rs-mcp` reads from and writes to one
  folder and bounds what an answer carries (#1883); `rvt-doc --redact`,
  `rvt-info -f csv`, `rvt-dump`, `rvt-ifc`, `rvt-write`, the Python bindings
  and the viewer each lose a way a hostile file reached a terminal, a
  spreadsheet, a log or a file they should not touch (#1884, #1885, #1887,
  #1919); and a wall profile of thousands of regions no longer builds a chain
  of boolean cuts too deep for a thread to walk (#1845). More elements are
  written the way Revit's export writes them: roofs by extrusion of Revit
  2024, 2026 and 2027, floors of the Structural Foundations category,
  horizontal bracing, the storeys of beams and braces, the corner mullions and
  the door of a curtain wall on Revit 2027, a lone non-ASCII name on Revit
  2023, and the doors, windows and walls of Revit 2015 to 2023 (#1479, #1841,
  #1842, #1865, #1899, #1912, RE-448, RE-456). Against 0.21.0, 72 of the 146
  measured exports differ and 74 are identical, and 37 of the 121
  `diagnostics.json` files differ; of the 72, 56 are Autodesk's sample
  projects, which no Revit export covers, and the other 16 are scored against
  Revit's own exports. What it does not measure: a foundation slab and a
  horizontal bracing (#1841) are checked on a reporter's counts of one Revit
  2027 structural model; a roof by extrusion is held to the same project's
  2025 save, which cannot catch an error both saves share (#1479); on the 2027
  `rac_advanced` 5 corner mullions whose wall nothing in the file names stand
  in no curtain wall (#1865); and the peak memory of concurrent `rvt-rs-mcp`
  opens, a crafted file with a very long name and the memory `rvt-dump` saves
  by releasing each partition it has written are not measured (#1883, #1885).
  `[0.22.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each change
  measures and what it does not.
- **v0.21.0** (2026-11-13): published on every channel, each checked from its
  published artifacts. The GlobalIds
  an export writes hold from one save of a project to the next: openings,
  voids, fills, property sets, quantity sets, material associations,
  containment, aggregation, type relationships, ports and the further pieces of
  a layered floor, a slab or a curtain wall were seeded from the document's
  `Unique Document GUID`, which changes on every save, and are now seeded from
  the GlobalId of the entity they belong to (#1840, #1854). They change once,
  in this release, which a clash or issue-tracking (BCF) workflow sees as those
  entities removed and added again. `rvt-diff --elements` lists what changed
  between two saves, keyed by GlobalId (#1843); `--redact` scrubs the user name
  of a Linux home folder and every path of a message (#1871); and the warning
  for element records of ElementIds the element table does not declare no
  longer calls the IFC incomplete for what a same-save comparison showed to be
  deleted elements (#1838). Against 0.20.0 all 146 measured exports move, and
  `diagnostics.json` is equal on all 121 that publish one; the line comparisons
  of the two GlobalId changes found only GlobalIds changed on the exports they
  kept, and this run compares hashes, not lines. Time and peak memory are 1.00
  times 0.20.0's in the median over 75 files (0.94 to 1.06 times the time).
  What it does not measure: what belongs to no entity still moves between
  saves (the project, site, building and storeys where Revit gives them no
  GlobalId, classifications, materials, MEP systems and some types, #1854);
  `rvt-diff --elements` compares what rvt-rs reads, so two saves are compared
  with one build (#1843); the 79 corner mullions of the 2027 `rac_advanced` get
  no `IsExternal` (#1865); and the reading of #1838 rests on one model compared
  with Revit's export of the same save, as counts. `[0.21.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what it
  does not.
- **v0.20.0** (2026-11-12): published on every channel, each checked from its
  published artifacts. It is mostly
  hardening against crafted files: such a file can no longer crash the browser
  viewer through a record's length or an overflow in a value it stores, make a
  read take exponential time or time that grows with the square of its element
  count, exhaust the stack through the chains it sets, or write its own text
  into an export's STEP, and a reader that stops at one of the new work budgets
  says so in a `work_budget_reached` item and a warning while the export is
  still written; no real file of the measured corpus reaches one. For real
  files, a wall, floor, ceiling or roof type edited since an earlier save keeps
  its layers on Revit 2024 and later (180 elements of the BIM4LCA files gain
  their type and its layers); the project's display units are read from its
  Project Units; Revit 2026 and 2027 walls, and the curtain parts on them, get
  the `IsExternal` the same project's 2025 save gives (4,643 on Autodesk's
  `rac_advanced` 2026); an element on a Level that is not a building story goes
  to the building story below it, as Revit's export places it, and a file whose
  Levels include no building story (Autodesk's `rst_basic`) is written with no
  storey instead of storeys made up from its elements' heights; and each GLB
  material says whether its colour and alpha are the file's. Against 0.19.0, 49
  of the 146 measured exports move, with no census regression and no body
  regression, and the default export of Autodesk's 29 samples of Revit 2023 to
  2027 takes a median 0.76 times 0.19.0's peak memory and 0.97 times its time.
  What got worse: the stair runs that read their own settings are drawn from
  their sketch where their saved mesh drew them (2.55% larger in volume on the
  five stairs of `rac_advanced` 2024, #1856), and an `IfcRoofType` is written
  on the terrain timber housing where Revit's export writes none. What it does
  not measure: the layer rule rests on one project (the BIM4LCA files), no
  held-out model has a Level that is not a building story, 79 curtain members
  of the 2027 `rac_advanced` still get no `IsExternal` (#1865), and the
  crafted-file bounds are exercised by crafted inputs, not by a real file.
  `[0.20.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each change
  measures and what it does not.
- **v0.19.0** (2026-11-12): published on every channel, each checked from its
  published artifacts. A default export of a Revit 2023 to 2027 project took
  much of the time and memory 0.18.0's saved-mesh default cost back (a median
  0.64 times its peak memory and 0.89 times its time, #1694), drew more
  elements from their saved meshes, which made the IFC of those files larger
  (the BIM4LCA office as built 87.5 to 113.7 MB) and of others smaller, and
  wrote more of what Revit's own export writes for the bodies it draws: the
  quantities of beams, columns, curtain mullions and walls, `LoadBearing` on
  walls, floors and stairs of Revit 2024 and later, and `PredefinedType` on
  furniture, railings, walls, ramps, light fixtures and pipe segments. The
  quantity rules were developed on, and are scored against, the one project
  with a Revit export that holds them (the BIM4LCA office and housing), so the
  beams, columns, mullions and walls of every other model gain them unscored;
  a mesh is not always Revit's (the 24 railings newly drawn read about 1.2
  times Revit's volume). `[0.19.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives
  what each change measures and what it does not.
- **v0.18.0** (2026-11-11): published on every channel, each checked from its
  published artifacts. A default export of a Revit 2023 to 2027 project drew
  every element that would be a bounding box from the mesh Revit saved for it,
  where all of the mesh decodes (#1191), at 1.1 to 1.9 times the time and 1.4
  to 4.4 times the peak memory of 0.17.0 on Autodesk's samples (0.19.0 takes
  much of that back, above), and a railing that belongs to a stair was
  aggregated under it, a wall with an edited elevation profile had the openings
  Revit's export writes, every type object had a GlobalId of its own, and a
  standalone Revit 2020 family with one revolution exported as an
  `IfcRevolvedAreaSolid` (experimental). Every record box that stays one says
  why (`SavedMeshRefusal`). No roof, beam, slab, footing or stair flight mesh
  was among the bodies scored against Revit's export on 31 models, a mesh was
  not always Revit's (doors 675 of 681, walls 14 of 18), and a stair that
  aggregates its railings has more volume than Revit's where a railing is
  still its record box (RE-303). `[0.18.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what it
  does not.
- **v0.17.0** (2026-11-09): published on every channel, each checked from its
  published artifacts. It reads more
  of Revit 2015 to 2023 projects: curtain walls are `IfcCurtainWall` with their
  mullions and panels under them, along their own axes, with their type,
  family, material, `Span`, `Length` and `IsExternal`; steel beams of 2017 to
  2023 are drawn as their type's I section; walls write their `Height` where
  their record names nothing joined to or cutting them; and ducts of Revit 2015
  to 2027 take their type, section, line and ports from their native records,
  with a port's `SystemType` and its joins. On Revit 2024 a room whose stored
  solid neither the walk nor the span closes takes its floor's outline from
  the solid's edges, a wall whose floor covers all of its plan but a stub
  inside another wall is cut whole, and a wall whose edited profile closes
  below its record box ends at the profile's highest point with the profile's
  `Height`; each of the last two rests on one wall. A Revit 2026 or 2027 save is
  written without an `ObjectType`, as Revit's own export of those releases
  writes none, and two claims every export made are now made only where they
  hold (#1598). No 2015 to 2023 curtain wall, curtain part, steel beam, duct or
  wall `Height` of Autodesk's samples is scored against a Revit IFC4 export:
  they are held to the same projects' 2024 saves, which cannot catch an error
  those saves share. `[0.17.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each change
  measures and what it does not.
- **v0.16.1** (2026-11-09): the first published release of 0.16: the
  `v0.16.0` tag was made and never published, because its publish run stopped
  at the viewer smoke test (#1569). It reads much more of Revit 2015 to 2023 projects, with
  beams along their location lines, walls joined by their join lists (and a
  wall at an angle along its line where its box closes on it), pipes drawn as
  their cylinders with their types, quantities and ports, `Constraints` Level
  parameters and `Phase Created`, and a Revit 2015 file that follows the export
  phase; and of Revit 2026 and 2027, with beams, stair runs, tread landings,
  sketch outlines, pipes, ports and door and window cuts read as on 2024 and
  2025. Areas of Revit 2025 to 2027 are written (`area_plan_topology_unchecked`:
  checked against no Revit export), every `IfcSpace` says whether it is a room,
  an Area or a family instance (`SpaceKind`), and a project whose last phase
  holds no room writes the rooms of the latest phase that holds any. A door or
  window set in a plain wall is placed on Revit's axes with both flips decoded,
  though its origin is still its record box's centre (RE-357). Exports hold the
  IFC4 EXPRESS rules IfcOpenShell's default validation leaves out and refuse a
  number that is not finite, the viewer's info panel lists an element's saved
  parameters, and release pages list and attest the wheels and the sdist. Most
  of the 2015 to 2023, 2026 and 2027 reads are held to the same Autodesk
  project's 2024 or 2025 save, not scored against a Revit export, which cannot
  catch an error that save shares. Since 0.16.0's notes: a roof drawn as its
  record box leaves the walls under it whole, which is a smaller error and not
  Revit's body (#1471); the two `rac_basic` 2027 doors have their Width and
  Height (#1489); and a sealed registry holds the 1.0 check's fresh held-out
  pairs (#1565). `[0.16.1]` and `[0.16.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) give what each change measures and what it
  does not.
- **v0.15.0** (2026-11-05): it says, on request, where each decoded element and the values
  its body took were read from, down to the byte, and why each element,
  body, opening or outline was left out (`rvt-ifc --element-provenance`,
  `--export-decisions`): the offsets are confirmed on the Revit 2023 to 2025
  models CI holds and the decisions on 2024 and 2025, not on earlier
  releases. The MCP server asks for both, gains `explain_element` and names
  elements and type objects as the IFC export does. Revit 2008 to 2023
  exports count where their element records stopped (not measured on 2008
  to 2014). Floors whose shape-edited corners lie in one plane are drawn
  along their sloped tops, and the walls on them start from that top (the
  refusals this adds on Snowdon Towers and `rac_advanced` have no Revit IFC4
  export to score them); more Areas are drawn to their boundary lines'
  joins, a rule read off the one IFC2X3 export it is scored against, so
  in-sample; rooms take off the round columns their solids hold; floor voids
  drawn clockwise take Revit's tag; and the opt-in `rvt-ifc
  --family-extrusions` draws family instances from their families' own
  extrusions (Revit 2024 to 2027, measured on 2024 and 2025). `[0.15.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what
  it does not.
- **v0.14.0** (2026-11-04): it adds `rvt-rs-mcp`, a local, read-only MCP
  server, and one export function every surface builds from; rooms follow the
  export phase, which `rvt-ifc`, Python, the viewer and `rvt-schedule` can
  name; Revit 2024 Areas get a body and proven Revit 2015 to 2023 Areas are
  written; the openings rectangular wall openings cut are written; walls a
  floor covers in part are drawn stepped; conduits, conduit fittings and
  gutters are exported; and every one of the 68 exports timed is faster than
  0.13.0's. `[0.14.0]` in [`CHANGELOG.md`](../CHANGELOG.md) gives what each
  change measures and what it does not.
- **v0.13.0** (2026-11-03): every `IfcSpace` says where its outline came
  from; rooms on Revit 2026 and 2027 take their outline, rooms whose stored
  solid the walk did not close are read from its faces, and family instances
  Revit's export leaves out are left out of the spaces. A Revit 2018 project
  that exported nothing exports 1,136 of Revit's 1,321 elements and its 73
  rooms, and Revit 2016 to 2023 exports leave out elements outside the export
  phase and in non-primary design options. `[0.13.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md) gives what each change measures and what
  it does not.
- **v0.12.2** (2026-11-03): in the default export it draws more doors from the meshes Revit
  saved for them (the BIM4LCA office as built 269, against 48 with 0.12.1,
  265 exact to 0.001 ft against Revit's export, in IfcOpenShell's default
  tessellation), and it no longer calls a
  Revit 2008 to 2014 file an unsupported version in the viewer (#1247,
  #1266). With `--saved-meshes` it draws more bodies, not all of them
  Revit's (RE1 Plumbing's new pipe fittings are 1.44 to 1.47 of Revit's
  volume; RE-311 found that figure the scorer's, taken about the file's
  origin, and the tees 1.14 about their own centre). Its door-type change measures on no file here. Not every case
  #1247 reported is fixed; `[0.12.2]` in [`CHANGELOG.md`](../CHANGELOG.md)
  says which are not.
- **v0.12.1** (2026-11-01) makes exports of Revit 2015 to
  2023 files faster than 0.12.0 made them (2015 to 2022 projects take 0.84
  to 0.97 of the time, 2023's 0.89 to 0.96), each the same as 0.12.0's but
  for the version its IFC header records (#1237). They still take 1.6 to 2.9
  times as long as with 0.11.0 (2023's 1.3 to 1.9 times).
- **v0.12.0** (2026-10-31) carries everything under `[0.12.0]` in
  [`CHANGELOG.md`](../CHANGELOG.md):
  - more of the base quantities and common property values Revit's IFC4
    export writes, each where the model's records decide it, and none where
    Revit's own exporters disagree. On the BIM4LCA office as built, counting
    the objects rvt-rs writes and leaving out what the census counts apart,
    29,262 of 39,388 quantities and, with `--revit-set-placement`, 45,235 of
    45,525 property values are equal, 1 different each;
  - native records read on Revit 2015 to 2022, saved parameters
    experimentally;
  - walls' and structural members' flags on Revit 2015 to 2023,
    experimentally;
  - native-record readers kept under the file's own limits (#1075, not yet
    measured on a model over them);
  - Python and the viewer drawing doors and windows from their saved
    meshes;
  - the public API nothing used removed.

  Exports of Revit 2015 to 2023 files take 1.6 to 3.9 times as long as
  with 0.11.0 (#1237). Its "Upgrading from 0.11" section lists what a 0.11
  user has to change.
- **v0.11.0** (2026-10-30) is the release before. A model over the reader's
  resource limits is reported, and `rvt-ifc` and `rvt-gltf` exit with
  status 3 instead of writing an empty model, with `--large-model` and a
  viewer retry (#1075). Files that kept an older release's schema are read
  as that release (#421). Neither fix is measured yet on the reporter's
  private files. It also brought:
  - elements outside the export phase left out (#328);
  - doors and windows drawn from their saved meshes by default in `rvt-ifc`;
  - Revit 2008 to 2014 exported experimentally.
- `main` has everything v0.31.0 has, and is ahead of it by the fragments
  under [`changelog.d/`](../changelog.d/README.md).

Open work is tracked as GitHub issues; [`docs/archive/TODO.md`](archive/TODO.md) is
the older task backlog.

## Supported MVP Definition

The first broadly useful release should let a non-technical AEC user:

1. Open a supported Revit file locally without uploading it.
2. See a clear status report that says what was decoded, what was skipped, and
   why.
3. Export IFC only when typed elements and geometry meet the supported profile.
4. Receive actionable diagnostics when a file is outside that profile.
5. Follow docs written for BIM users, not Rust developers.

Until those five conditions hold, rvt-rs should present itself as an
open-source Revit inspection and reverse-engineering toolkit, not as a complete
replacement for production Revit export workflows.

## Saved Hermite trim recovery (experimental)

Set `RVT_2085_HERMITE_RECOVERY` for bounded model-space and surface-parameter
joins on Saved parametric faces. A resolved owner graph needs a successful
Hermite perimeter repair before its Hermite meshes can form a complete Saved
body. The ordinary Saved graph limit is one million values per graph.
`rvt-ifc --saved-mesh-graph-values` can set an explicit limit for a run.
The plane–revolution endpoint and subdivision switches are independent of
recovery and can be combined with it.

## Standalone family revolutions (experimental)

The default exporter reads one visible positive revolution in a standalone
Revit 2020 RFA and writes an analytic `IfcRevolvedAreaSolid` from its saved
line/arc profile, directed axis and start/end angles. Four fixtures are supported:
REV-A, REV-B and REV-BT (line profiles, including partial and tilted sweeps),
and ARC-A (full torus), each confirmed by Revit's own IFC
(RE-391 through [RE-394](../reports/element-framing/RE-394-analytic-family-revolutions.md)).
The cleaned six-file fixture package has an offline replay in
[the runner README](../tools/oracle/runner/revolutions/README.md) and a pinned
archive entry in `research/family-revolutions-measure.tsv`.
The IFC Tag retains the source ElementId; the body
is unclassified and does not bypass mapped-type quality modes.

This is not general family support: project instances, nested/combined forms,
voids, other releases and unmeasured profile families remain outside this
coverage. The existing family-extrusion option is unchanged. Profiles containing
arcs are refused for partial sweeps: ARC-B contradicts Revit's IFC and ARC-BT
has no native IFC verdict. Their face captures remain research leads only. The fixed
acceptance limits are 0.3048 mm sampled distance and 0.01% volume error.

[kept-1]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/bb535399b1c1f5b7f1c520db07a1f29b573aac1f/head/sample-2026-racbasicsampleproject/bodies_across_saves.txt
[kept-2]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/bb535399b1c1f5b7f1c520db07a1f29b573aac1f/head/sample-2027-racbasicsampleproject/bodies_across_saves.txt
[kept-3]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/ee7352fa522eeed8eef5fee3a540193a4e48e22e/head/sample-2025-racadvancedsampleproject/bodies_across_saves.txt
[kept-4]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/ee7352fa522eeed8eef5fee3a540193a4e48e22e/head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt
[kept-5]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/ee7352fa522eeed8eef5fee3a540193a4e48e22e/head/sample-2025-racbasicsampleproject/bodies_across_saves.txt
[kept-6]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/30bad05bf2b72d10cea4c7fd6162da6084fa8ab8/head/sample-2026-rmeadvancedsampleproject/bodies_across_saves.txt
[kept-7]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/30bad05bf2b72d10cea4c7fd6162da6084fa8ab8/head/sample-2026-rmebasicsampleproject/bodies_across_saves.txt
[kept-8]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/30bad05bf2b72d10cea4c7fd6162da6084fa8ab8/base/sample-2026-rmeadvancedsampleproject/bodies_across_saves.txt
[kept-9]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/30bad05bf2b72d10cea4c7fd6162da6084fa8ab8?recursive=1
[kept-10]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/495803393bbe282852893ebf0d75c494bfa014a1?recursive=1
[kept-11]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/720a9a67bcaa94f9f096fcdc323ab325313744a8/head/sample-2024-snowdon_towers_sample_architectural/diagnostics.json
[kept-12]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/720a9a67bcaa94f9f096fcdc323ab325313744a8/head/sample-2024-snowdon_towers_sample_structural/diagnostics.json
[kept-13]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/495803393bbe282852893ebf0d75c494bfa014a1/head/sample-2024-snowdon_towers_sample_architectural/diagnostics.json
[kept-14]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/1af5ed6306795aaf951d303e2042b7a11e95c7c1?recursive=1
[kept-15]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/2977cf634d3326a52c1adfd7097ed5b231124c0d?recursive=1
[kept-16]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/830ab42e928997526fbcebbe64957d5747e98c3f?recursive=1
[kept-17]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/b0b423da0b49c4f21af6ca1a836af645bd75a4d0?recursive=1
[kept-18]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/2977cf634d3326a52c1adfd7097ed5b231124c0d/head/sample-2025-racadvancedsampleproject/bodies_across_saves.txt
[kept-19]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/2977cf634d3326a52c1adfd7097ed5b231124c0d/head/sample-2026-racadvancedsampleproject/bodies_across_saves.txt
[kept-20]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/2977cf634d3326a52c1adfd7097ed5b231124c0d/head/sample-2027-racadvancedsampleproject/bodies_across_saves.txt
[kept-21]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/67f4cdc23647fffcb1ab616013b7d169de77fc05?recursive=1
[kept-22]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/62735c2bf5e4aa633e4f05c62a010f3e7c5f1f70?recursive=1
[kept-23]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/f44968af85882bdf0ae7831f5e81638274bf8f1d?recursive=1
[kept-24]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/9b66140f210090ed34f9988d5dbd6a5d054a7249?recursive=1
[kept-25]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/eb124f242dfcd5058c0cd6e8236308089c2c9491?recursive=1
[kept-26]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/8f091648bc057074cc6547c2fe4fe669a5cff14c?recursive=1
[kept-27]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/2c8c73fc10ecd59cb4a7e92d07b148b2a32733e8?recursive=1
[kept-28]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/0f354e780db624abcf5d3b0dd0e8b3bcdb8e732c?recursive=1
[kept-29]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/52302f084af559ccb4a187ffe5c2c7909107f960/head/re1-architecture/family_extrusion_bodies_vs_ifc.txt
[kept-30]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/52302f084af559ccb4a187ffe5c2c7909107f960?recursive=1
[kept-31]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/cc1a09c6b324b739bd5709eb44273a37bd16a141?recursive=1
[kept-32]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/cffadffd9acfbc5d6a1ec287645ca4f771f627d1/head/sample-2024-snowdon_towers_sample_structural/probe.txt
[kept-33]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/c636faa7a6694b94234e05b79aeee5f155f57afd/head/sample-2023-rstbasicsampleproject/probe.txt
[kept-34]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/c636faa7a6694b94234e05b79aeee5f155f57afd/head/sample-2023-racbasicsampleproject/probe.txt
[kept-35]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/b979b8cfce303b87ac1e356bc1a36ca3922b4660/head/holdout-AA-SingleDwellingHouse-RVT-CIADD/counts.txt
[kept-36]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/b979b8cfce303b87ac1e356bc1a36ca3922b4660/base/holdout-AA-SingleDwellingHouse-RVT-CIADD/counts.txt
[kept-37]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/320903807c665d39e4acf7a83adcbce96d81a26e?recursive=1
[kept-38]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/68a42783041c94c1b73b6e4a4872075a2c85397d?recursive=1
[kept-39]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/c636faa7a6694b94234e05b79aeee5f155f57afd/head/sample-2023-racadvancedsampleproject/probe.txt
[kept-40]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/e4dee7a0d096743e78a904f20b1ca9dc51e08ebf?recursive=1
[kept-41]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/85fff80ddfdb56867adec0cd497daff060f5dfad/log/lines.txt
[kept-42]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/ed933f84fff1da6d9d96ad06f0c5d90c577fd2c3/log/lines.txt
[kept-43]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/0cd8b9c180475efa54ecafa75c0311d9d4b6ec8b?recursive=1
[kept-44]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/348187501f1f97da8a417acdf44b26784595a1c9?recursive=1
[kept-45]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/ee28453ad615df7b3de2f08e7d17d54079958f95?recursive=1
[kept-46]: https://api.github.com/repos/DrunkOnJava/rvt-rs/git/trees/ea5ae74efc0d43bb0eccd3879c1015b74a827afa?recursive=1
[kept-47]: https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/8486ca765b11077d9ad9482662c522cf8d1c1ad7/head/sample-2018-rac_basic_sample_project/spaces_by_globalid_vs_ifc.txt
