# Compatibility matrix

What rvt-rs can and cannot do today, grouped by Revit release, file type, decoded element class, and IFC4 export detail. Every row here is checked against current source code. If a claim in this file disagrees with the source, the source wins and this file is wrong. For the shorter user-facing status summary, see [`docs/status.md`](status.md).

Scope sources:

- Version gates: [`src/basic_file_info.rs`](../src/basic_file_info.rs), [`src/streams.rs`](../src/streams.rs), [`src/walker.rs`](../src/walker.rs), [`tests/common/mod.rs`](../tests/common/mod.rs).
- File-type support: [`src/reader.rs`](../src/reader.rs), [`src/lib.rs`](../src/lib.rs), [`src/bin/*.rs`](../src/bin/).
- Decoder registry: [`src/elements/mod.rs`](../src/elements/mod.rs) `all_decoders()`.
- IFC emission: [`src/ifc/category_map.rs`](../src/ifc/category_map.rs), [`src/ifc/from_decoded.rs`](../src/ifc/from_decoded.rs), [`src/ifc/entities.rs`](../src/ifc/entities.rs).

## 1. Format versions supported

Integration corpus: Autodesk's public `rac_basic_sample_family` RFA, one file per Revit release 2016 through 2027, exercised by [`tests/samples.rs`](../tests/samples.rs) via `ALL_YEARS = [2016..=2027]` in [`tests/common/mod.rs`](../tests/common/mod.rs). Revit 2015 has no file in it; it is read from Autodesk's six 2015 sample projects, as 2027 projects are from its five 2027 ones (pinned in [`research/autodesk-sample-projects.tsv`](../research/autodesk-sample-projects.tsv) and read by Measure).

| Revit release | `BasicFileInfo` year | `Partitions/NN` marker | OLE + schema + metadata | Schema-directed walker (ADocument) |
|---|---|---|---|---|
| 2008 to 2014 | 2010 to 2014 stated; 2008 and 2009 the build year plus one (RE-259) | none in the corpus | partial, outside the 1.0 range: the container, streams, schema (no GUID lists before 2014) and `BasicFileInfo` on local closed-source files only (RE-259) | not measured |
| 2015 | 2015 | none in the corpus | partial: the container, streams, schema and `BasicFileInfo` on the sample projects; PartAtom and the preview are not measured | not measured |
| 2016 | 2016 | Partitions/58 | full | partial |
| 2017 | 2017 | Partitions/60 | full | partial |
| 2018 | 2018 | Partitions/61 | full | partial |
| 2019 | 2019 | Partitions/62 | full | partial |
| 2020 | 2020 | Partitions/63 | full | partial |
| 2021 | 2021 | Partitions/64 | full | partial |
| 2022 | 2022 | Partitions/65 | full | partial |
| 2023 | 2023 | Partitions/66 | full | partial |
| 2024 | 2024 | Partitions/67 | full | full |
| 2025 | 2025 | Partitions/68 | full | full |
| 2026 | 2026 | Partitions/69 | full | full |
| 2027 | 2027 | Partitions/70 | full; 325 schema fields carry a flag whose meaning is not measured (RE-264) | not measured |

Column definitions:

- **OLE + schema + metadata**: opens the CFB container, reads all 13 invariant streams, decompresses `Formats/Latest`, parses the whole page-stripped class schema (4,126 classes and 11,562 fields on the 2024 sample, all but 2 or 3 fields per release type-classified, #410, RE-323; 2027's flagged fields by their base type, RE-264, and as zero-width in instances, RE-323), extracts `BasicFileInfo` (version / build / GUID / path / locale), parses `PartAtom` XML, extracts the `RevitPreview4.0` PNG thumbnail, decodes `Contents`, and decodes the 167-byte `Global/PartitionTable` invariant. This column is `full` on every release from 2016 to 2027; on 2015 it is partial, as its row says.
- **Schema-directed walker**: `walker::read_adocument` locates the `ADocument` entry point in `Global/Latest` and walks all declared fields. Reliable on Revit 2024–2026. Returns `Ok(None)` on 2016–2023 when the entry-point detector can't find a high-confidence offset (see `walker.rs` §1236–1239 and `docs/rvt-phase4c-session-2026-04-19.md`). This is also the bridge the Layer-5b per-class decoders depend on at runtime against real files.

The same releases, with the support-matrix rows that rate their projects and family files, are the `releases` table of [`docs/support-matrix.json`](support-matrix.json), which `tests/support_matrix.rs` pins to `rvt::capability` and the family corpus.

On the 2015 and 2027 sample projects `rvt-info` reads every file, and their elements export experimentally ([`docs/status.md`](status.md), RE-179, RE-181); 2015 has no family in the corpus, so its family-corpus columns are not measured. Before 2015, a public 2014 family is measured, and Revit 2008 to 2014 files open on local closed-source files only, outside the 1.0 range (2024 to 2027) (RE-259, see the limitations below); after 2027 nothing is. The schema parser and compression path are likely to still work on near-future releases because the gzip and `Formats/Latest` framing have not changed in a decade, but nothing is claimed outside `[2015, 2027]` beyond that 2014 family.

## 2. File type support

All four extensions share the same Microsoft Compound File Binary container, the same stream layout, and the same schema. [`RevitFile::open`](../src/reader.rs) dispatches purely on the CFB magic `D0 CF 11 E0 A1 B1 1A E1`, not on the extension, so the same code path handles all four.

| Type | Extension | Read | IFC4 export |
|---|---|---|---|
| Project | `.rvt` | yes | partial: spatial tree/diagnostics; typed elements depend on decoded coverage |
| Family | `.rfa` | yes | a valid scaffold (IfcProject and spatial tree); a supported standalone Revit 2020 family's one visible positive revolution exports as an analytic solid, confirmed against Revit's own IFC (RE-394); no other family geometry is exported or measured |
| Project template | `.rte` | same code, not measured: no `.rte` is in any corpus | not measured |
| Family template | `.rft` | same code, not measured: no `.rft` is in any corpus | not measured |

Notes:

- The 12-release family corpus is `.rfa` only. Project files are the synthetic `corpus/tier1/` projects, the licensed models of [`reference-models.md`](reference-models.md) and Autodesk's sample projects; no `.rte` or `.rft` file is measured, and nothing is claimed about `.rvt`-specific streams that do not appear in families (worksharing metadata, linked-model tables, transmission data beyond the already-decoded `TransmissionData`).
- The CLI binaries (`rvt-info`, `rvt-analyze`, `rvt-schema`, `rvt-history`, `rvt-diff`, `rvt-corpus`, `rvt-dump`, `rvt-doc`, `rvt-ifc`) accept any of the four extensions without special-casing.

## 3. Element class decode coverage

**81 classes are registered today, each through `SimpleDecoder`.** Counted directly from [`src/elements/mod.rs`](../src/elements/mod.rs) `all_decoders()` (81 entries; nothing pins the number since #573 deleted the decoders' synthesized-byte tests, and the per-class decoder structs went with the unused typed views). Production `walker::iter_elements` prefers typed decoders for `MVP_TYPED_CLASSES`, merges ArcWall partition recovers, and merges partition MVP Level/Material / 2024/2025 element-record Wall/Door/Window/Column/Floor/BuildingPad instances and the RE-33 product categories (furniture, casework, plumbing fixtures, specialty equipment, ceilings, curtain-wall mullions and panels, railings, wall sweeps, ducts, pipes and their fittings), plus site families and toposolids (2024+, RE-524), cable trays and their fittings, flexible ducts, pipe and duct accessories, plumbing equipment and communication devices (RE-526), MEP spaces (RE-528), beam systems and trusses (RE-537), grid lines (RE-539), HVAC zones (RE-541) and pipe and duct insulation (#2392); other registered classes still use generic `decode_instance`. On the 76 files Measure reads (the family corpus, then 2016 to 2026, the reference models and Autodesk's sample projects 2015 to 2027), the `Global/Latest` schema path yields no production row: every element comes from `Partitions/*` records (#852, Measure run [39367864281](https://github.com/DrunkOnJava/rvt-rs/actions/runs/39367864281)). Grouped by domain below.

**Partial on real project files:** ArcWall, Level and Material can surface from `Partitions/*` via fail-closed recovers. The 2024 rows RE-15 read as an `ArcWallRectOpening` index do not: they name system elements, not openings (RE-376). Schema-field Wall instances and typed Door/Window host binding from arbitrary projects remain unsolved (RE-19 negative on magnetar corpora). Floor/Room storey bind via Level ElementIds is idle (RE-20 negative). See [`docs/status.md`](status.md), `reports/element-framing/RE-19-door-window-wall-negative.md`, and `reports/element-framing/RE-20-level-elementid-negative.md`.

Each decoder takes schema-directed instance bytes (from `walker::decode_instance`) and refuses a schema entry for any other class. Typed Rust views over the decoded fields exist for `Level` ([`level.rs`](../src/elements/level.rs)), `Wall` and `WallType` ([`wall.rs`](../src/elements/wall.rs)), `Floor` ([`floor.rs`](../src/elements/floor.rs)), `Door` and `Window` ([`openings.rs`](../src/elements/openings.rs)), `Room`, `Area` and `Space` as one `Zone` ([`zones.rs`](../src/elements/zones.rs)) and `Material` ([`styling.rs`](../src/elements/styling.rs)); `ParameterValue` reads the `AProperty*` carriers ([`parameters.rs`](../src/elements/parameters.rs)). Every other registered class decodes to the generic field list with no typed view. No test exercises the views' projections on synthesized bytes: those suites were deleted in #573. Community-corpus open/scaffold checks (`docs/corpus-hunt-2026-04-21.md`) do not exercise these typed projections on real project instance data.

### Structural (7)

`Column`, `StructuralColumn`, `Beam`, `StructuralFraming`, `StructuralFoundation`, `Rebar`, `ReferencePlane`.

### Architectural — host + opening (14)

`Wall`, `WallType`, `Floor`, `FloorType`, `Roof`, `RoofType`, `Ceiling`, `CeilingType`, `Door`, `Window`, `CurtainWall`, `CurtainGrid`, `CurtainMullion`, `CurtainPanel`.

### Architectural — circulation + zoning (7)

`Stair`, `StairType`, `Railing`, `RailingType`, `Room`, `Area`, `Space`.

### Furnishings + generic (6)

`Furniture`, `FurnitureSystem`, `Casework`, `Mass`, `GenericModel`, `FamilyInstance`.

### Datum + site + levels (6)

`Level`, `Grid`, `GridType`, `BasePoint`, `SurveyPoint`, `ProjectPosition`.

A project's active site is read from its `ActiveGeoLocationTrackingElement`, `GeoLocation` and `GeoSite` records
(RE-505): its latitude and longitude, and where its internal coordinates sit in its shared ones, each equal to
Revit's own IFC export on the models measured. `rvt-info --site` reports it (`RevitFile::site_location`), and
`rvt-ifc --site` writes its latitude and longitude on `IfcSite` and turns the site's placement as Revit's export
does, each equal to Revit's own IFC export on the 17 reference models (four sites, two of them turned) and on the 11
held-out models whose site it reads. The placement stays at the internal origin, and that is not compared: on a
project whose internal origin sits away from its shared one (three of Autodesk's five sample projects in their Revit
2025 to 2027 saves, 17 to 27 m, Measure run 46568211324), the building lands that far from where Revit's
shared-coordinates export places it, which moves the site by that offset (measured on two local files).

### Styling (4)

`Material`, `FillPattern`, `LinePattern`, `LineStyle`.

### Project organization (7)

`Category`, `Subcategory`, `Phase`, `DesignOption`, `Workset`, `Revision`, `Symbol`.

### Drafting + views (4)

`View`, `Sheet`, `Schedule`, `ScheduleView`. (ReferencePlane is counted under Structural above because its primary consumer is layout, not drafting views.)

### Annotations (4)

`Dimension`, `Tag`, `TextNote`, `Annotation`.

### Parameters and value carriers (11)

- `ParameterElement`, `SharedParameter`.
- `AProperty`, `APropertyBoolean`, `APropertyInteger`, `APropertyEnum`, `APropertyDouble1`, `APropertyDouble3`, `APropertyFloat`, `APropertyFloat3`, `APropertyString` ([`parameters.rs`](../src/elements/parameters.rs)).
- The value-carrier classes are building blocks for parameter extraction: `ParameterValue` types a carrier's value and `StorageType` names its storage kind. Real-file parameter recovery still depends on the object-graph and partition-record linkage described in [`docs/status.md`](status.md). The Global/Latest AProperty carriers are still not joined to host elements (#35); `rvt-elements` and Python's `decoded_elements()` list each element's saved parameters from its native record instead, on Revit 2023 to 2027 files (RE-207), and experimentally on 2011 to 2022 files (RE-281, RE-510; 2008 to 2010 still have none), with built-in parameters carrying their id only (#255).

### MEP — mechanical / electrical / plumbing (11)

- Electrical: `ElectricalEquipment`, `ElectricalFixture`, `LightingFixture`, `LightingDevice`.
- Mechanical: `Duct`, `DuctFitting`, `MechanicalEquipment`.
- Plumbing: `Pipe`, `PipeFitting`, `PlumbingFixture`.
- Generic MEP: `SpecialtyEquipment`.

Group sum: 7 + 14 + 7 + 6 + 6 + 4 + 7 + 4 + 4 + 11 + 11 = **81**, matching `all_decoders().len()`.

## 4. IFC4 export coverage

The bridge [`ifc::build_ifc_model`](../src/ifc/from_decoded.rs) maps each decoded element to an `IfcEntity::BuildingElement`, and [`ifc::write_step`](../src/ifc/step_writer.rs) serialises the model as an IFC4 STEP file. A fixed spatial hierarchy (`IfcProject` → `IfcSite` → `IfcBuilding` → `IfcBuildingStorey`) always ships; per-element shape / material / property-set emission is per-class.

Column definitions:

- **IFC entity + placement**: a valid `IfcWall` / `IfcSlab` / … is constructed and wired to the storey via `IfcRelContainedInSpatialStructure`. Always yes for every Revit class that has a mapping in [`category_map.rs`](../src/ifc/category_map.rs); unknown classes fall back to `IfcBuildingElementProxy` rather than being dropped.
- **Extruded geometry**: an `IfcRectangleProfileDef` + `IfcExtrudedAreaSolid` + `IfcShapeRepresentation` + `IfcProductDefinitionShape` chain is emitted and attached to the element's `Representation` slot, iff the caller supplies an `Extrusion` via one of the helpers in [`from_decoded.rs`](../src/ifc/from_decoded.rs) (`wall_extrusion`, `slab_extrusion`). The helpers exist for the classes marked "yes"; they do not exist for the classes marked "no helper". The solid's `Position` is the project-level identity placement: the element translation is carried once, by the element's own `IfcLocalPlacement`, so a consumer composing `ObjectPlacement × Position` lands on the element instead of twice past it (#232).
- **Material association**: an `IfcMaterial` + `IfcRelAssociatesMaterial` is emitted iff the caller populates `BuilderOptions.materials` and sets `ElementInput.material_index`. For compound hosts, `ElementInput.material_layer_set_index` routes through an `IfcMaterialLayerSet` + `IfcMaterialLayerSetUsage` chain; for profile-driven members, `material_profile_set_index` routes through `IfcMaterialProfileSet` + `IfcMaterialProfileSetUsage`. Precedence order is `profile_set > layer_set > single material` — whichever is set wins.
- **Property set**: an `IfcPropertySet` + `IfcPropertySingleValue` + `IfcRelDefinesByProperties` is emitted for each `PropertySet` the caller puts in `ElementInput.property_sets`, typically from a dedicated helper (`wall_property_set`, `window_property_set`). Both helpers write a set of rvt-rs's naming (`RvtWall`, `RvtWindow`): IFC reserves the `Pset_` prefix and each standard set's properties for buildingSMART's definitions (#827). Quantity-typed properties route through `IfcQuantityArea` / `IfcQuantityVolume` / `IfcQuantityCount` / `IfcQuantityTime` / `IfcQuantityWeight`, with Imperial-to-SI conversion done at emission time (square-feet → m², cubic-feet → m³, pounds → kg).
- **Opening / fill**: for doors / windows, iff the caller sets `host_element_index` and `extrusion` on the opening, the writer emits `IfcOpeningElement` + `IfcRelVoidsElement` (host → opening) + `IfcRelFillsElement` (opening → door/window).

| Revit class | IFC entity | Placement + storey | Extrusion helper | Material assoc | Property set | Opening / fill |
|---|---|---|---|---|---|---|
| Level | IfcBuildingStorey | built-in | n/a | n/a | n/a | n/a |
| Grid | IfcGrid, curved lines too (RE-539) | yes | no helper | n/a | n/a | n/a |
| Wall | IfcWall (NOTDEFINED) | yes | yes (`wall_extrusion`) | yes | yes (`wall_property_set`) | n/a |
| CurtainWall | IfcCurtainWall | yes | no helper | no helper | no helper | n/a |
| Door | IfcDoor (DOOR) | yes | caller-supplied | yes | no helper | yes |
| Window | IfcWindow (WINDOW) | yes | caller-supplied | yes | yes (`window_property_set`) | yes |
| Floor | IfcSlab (FLOOR) | yes | yes (`slab_extrusion`) | yes | no helper | n/a |
| Roof | IfcRoof | yes | no helper | yes | no helper | n/a |
| Ceiling | IfcCovering (CEILING) | yes | no helper | yes | no helper | n/a |
| Stair | IfcStair | yes | no helper | yes | no helper | n/a |
| Railing | IfcRailing | yes | no helper | yes | no helper | n/a |
| Ramp | IfcRamp | yes | no helper | yes | no helper | n/a |
| Column | IfcColumn (COLUMN) | yes | no helper | yes | no helper | n/a |
| StructuralColumn | IfcColumn (COLUMN) | yes | no helper | yes | no helper | n/a |
| StructuralFraming | IfcBeam (BEAM); of stored usage 8 or 12, IfcMember (12 with BRACE: #2283, RE-507); on a Revit 2025 to 2027 save, of usage 4 JOIST, of usage 5 IfcMember PURLIN and of usage 11 IfcMember CHORD (RE-507) | yes | no helper | yes | no helper | n/a |
| StructuralFoundation | IfcFooting; a floor or a family instance of the category is `IfcSlab` (`BASESLAB`, #1841, RE-457; #2281, RE-512), and a wall foundation `IfcFooting` `STRIP_FOOTING` (RE-512), on saves of 2015 to 2027 (BIMcollab's Revit 2015 export writes its 16 foundation family instances as `IfcFooting`, and Revit 2018 and 2020 wrote such slabs as `FLOOR`: RE-514) | yes | no helper | yes | no helper | n/a |
| Rebar | IfcReinforcingBar | yes | no helper | yes | no helper | n/a |
| Room | IfcSpace (SPACE) | yes | no helper | n/a | no helper | n/a |
| Area | IfcSpace | yes | no helper | n/a | no helper | n/a |
| Space | IfcSpace | yes | no helper | n/a | no helper | n/a |
| Furniture | IfcFurniture | yes | no helper | yes | no helper | n/a |
| FurnitureSystem | IfcSystemFurnitureElement | yes | no helper | yes | no helper | n/a |
| Casework | IfcFurniture | yes | no helper | yes | no helper | n/a |
| LightingFixture | IfcLightFixture | yes | no helper | yes | no helper | n/a |
| LightingDevice | IfcBuildingElementProxy | yes | no helper | yes | no helper | n/a |
| ElectricalEquipment | IfcBuildingElementProxy | yes | no helper | yes | no helper | n/a |
| ElectricalFixture | IfcBuildingElementProxy | yes | no helper | yes | no helper | n/a |
| MechanicalEquipment | IfcBuildingElementProxy | yes | no helper | yes | no helper | n/a |
| Duct | IfcDuctSegment | yes | no helper | yes | no helper | n/a |
| DuctFitting | IfcDuctFitting | yes | no helper | yes | no helper | n/a |
| Pipe | IfcPipeSegment | yes | no helper | yes | no helper | n/a |
| PipeFitting | IfcPipeFitting | yes | no helper | yes | no helper | n/a |
| PipeInsulation, DuctInsulation | IfcCovering (INSULATION), tied to what it covers by an `IfcRelCoversBldgElements` (#2392) | yes | no helper | n/a | no helper | n/a |
| PlumbingFixture | IfcFlowTerminal | yes | no helper | yes | no helper | n/a |
| SpecialtyEquipment | IfcBuildingElementProxy | yes | no helper | yes | no helper | n/a |
| Every other category a loadable family can have, bridge parts and nurse call devices among them (RE-641) | Revit's own class for it, `IfcMedicalDevice` or `IfcSwitchingDevice` for example, and `IfcBuildingElementProxy` for most | yes | no helper | yes | no helper | n/a |
| Mass | IfcBuildingElementProxy | only with an "Export to IFC As" value | no helper | n/a | no helper | n/a |
| GenericModel | IfcBuildingElementProxy | yes | no helper | n/a | no helper | n/a |
| (unknown class) | IfcBuildingElementProxy | yes | n/a | n/a | n/a | n/a |

Notes:

- The `PredefinedType` values in the IFC-entity column are the mapping's, not the IFC4 enum's closest reading. Where a recorded edge shows what the authoring witness chose, the table follows it (#220): Revit's own export of the 2024 Core Interior project writes `.NOTDEFINED.` on all 360 walls, `.SPACE.` on all 116 spaces, `.DOOR.` on all 132 doors and `.WINDOW.` on all 6 windows, so those are the values rvt-rs writes, but for a wall and a door, which take their own or their type's "IFC Predefined Type" where that is an `IfcWallTypeEnum` or `IfcDoorTypeEnum` enumerator (#1713; the 52 wall hatches of the BIM4LCA files are `TRAPDOOR` in Revit's export). On Revit 2024 and later an element whose partitions hold different values for one of Revit's export parameters takes its current copy's (#1713: the BIM4LCA permit files edit a wall's, a wall type's or a space's value after the first save). `Space` / `GenericModel` stay `$` — no edge records the witness's answer for them, and inventing one would be a claim.
- Assemblies are written since RE-600, each as an `IfcElementAssembly` with its members under it, as structural beam systems and trusses are (RE-537).
- Model groups are written since RE-599, each as an `IfcGroup` of what it holds. Detail groups, which belong to one view, aren't, as in Revit's export.
- Reinforcing bars are read since RE-543, from Revit 2023 on: each is an `IfcReinforcingBar` along the centre line Revit saves for it, in the form of the file's own release, held to Revit's exports of two projects (local only). Files from before Revit 2023 save no line, and their bars are left out and counted. Path and fabric reinforcement and rebar couplers are in no file at hand. Structural beam systems and trusses (RvtIO's "Structural Framing Systems") are read since RE-537 and written as `IfcElementAssembly`, `BEAM_GRID` or `TRUSS`, holding their beams, as in Revit's IFC4 exports of four projects (local only). Furniture Systems are read since RE-352 and written as `IfcSystemFurnitureElement` with no `PredefinedType`, the class of Revit's own IFC4 export of the 2018 `rac_basic`, on the evidence of one project and 3 elements. Additional native/record exports not listed as rows above: site families (`IfcGeographicElement` unless an "Export to IFC As" override names another class) and 2024+ toposolids (`IfcGeographicElement` `TERRAIN`, no body when the saved mesh does not decode whole, RE-524); conduits (`IfcCableCarrierSegment` `CONDUITSEGMENT`), cable trays (`IfcCableCarrierSegment` `CABLETRAYSEGMENT`), conduit and cable-tray fittings (`IfcCableCarrierFitting`), flexible ducts (`IfcDuctSegment` `FLEXIBLESEGMENT`), pipe accessories (`IfcValve`), and duct accessories, plumbing equipment and communication devices (`IfcBuildingElementProxy`, RE-526); and HVAC zones (`ZoneElement`, written as `IfcZone` grouping their MEP spaces, one building, RE-541).
- The units slot is populated via `BuilderOptions.units` (typically from the project's own display units, read from its `UnitsElem` by the document exporter, RE-445) and emits as `IfcUnitAssignment`. Classifications (OmniClass / Uniformat from `PartAtom`) emit as `IfcClassification` + `IfcClassificationReference`.
- The STEP writer is deterministic under `write_step_with_options(model, StepOptions { timestamp })` — a fixed `timestamp` produces byte-identical output across runs. Unicode escaping is ISO-10303-21-correct (BMP `\X2\HHHH\X0\`, supplementary `\X4\HHHHHHHH\X0\`, backslash doubled, control chars `\X\HH`).
- A committed sample IFC output lives at [`tests/fixtures/synthetic-project.ifc`](../tests/fixtures/synthetic-project.ifc), built from synthesized inputs by [`tests/ifc_synthetic_project.rs`](../tests/ifc_synthetic_project.rs) (`DUMP_IFC=1` regenerates it). No IFC schema check runs on the committed file itself: `tests/json_schema_contracts.rs` only compares it with the structural fixture through `rvt-ifc-compare` and validates that report against its schema. `tools/check-local.sh --ifcopenshell` runs the schema-arity check on fresh exports of the tier-1 projects, and CI validates fresh exports of the tier-1 and real projects ([`validation-evidence.md`](validation-evidence.md)).

## 5. Known limitations

- **Typed elements come from the partition element records only.** Revit 2023 to 2025 projects export typed elements from their element records, measured against Revit's own exports, and 2015 to 2022, 2026 and 2027 ones do experimentally ([`docs/status.md`](status.md)). No test exercises the 81 registered schema decoders or their typed views on synthesized bytes (those suites were deleted in #573), and schema-field walls and opening-index doors and windows stay unsupported (RE-19).
- **A file that kept an older release's schema is read as that release, unmeasured here.** A project saved by Revit 2024 to 2027 can carry the schema of a release it passed through (#421). The readers take that release when the file's schema matches one measured (a 2024 to 2027 element-record marker, or a 2015 to 2023 release's class tags) and it is older than the saving release (`RevitFile::layout_release`); a schema that matches none still reads nothing. No local file carries an older release's schema, so the counts are a field report's, not this repository's.
- **No semantic write path for Revit files**. Stream-level patching ([`writer::write_with_patches`](../src/writer.rs)) can replace the bytes of a named stream, re-compress with gzip, and re-embed into a byte-preserving sibling file (13/13 streams identical on the 2024 sample round-trip). It refuses a patch over 64,896 stored bytes (was 65,248; RE-518). Field-level semantic writes (edit a specific Wall's unconnected height and round-trip back to a Revit-openable `.rvt`) are not implemented.
- **Before Revit 2015, only local closed-source files, outside the 1.0 range (2024 to 2027)**. Revit 2015 is read from Autodesk's six 2015 sample projects, and their elements export experimentally (RE-181). Of Revit 2014, a public family file (Stertil, pinned in `research/public-families.tsv`) opens and its schema and ElemTable read (RE-147). Revit 2008 to 2013 files open, and 2011 to 2014 projects export their elements experimentally (RE-259), measured on local files that are closed source and cannot be published: the only same-model pair is a 2013 copy of Autodesk's `rac_advanced` sample against its 2015 copy. Revit 2008 to 2010 projects export their elements experimentally too (RE-260), with no copy of the same model to check them against.
- **No IFC2X3 or IFC4.3 export**. The STEP writer targets IFC4 only. The category map is structured to make a future IFC2X3 / IFC4.3 swap a table replacement, but it has not been swapped.
- **No encrypted or password-protected files**. Revit's "Protected" models use a wrapper format this library does not attempt to strip. CFB open will succeed on the outer container but inner streams will be gibberish.
- **A DIFAT chain without its end mark opens.** Where the last DIFAT sector names a next one past the end of the file, and the header's counts of DIFAT and FAT sectors agree with the chain, `RevitFile` ends the chain there. `metadata::read_metadata` opens the container itself and still refuses such a file, so `rvt-info` over several files and `rvt.read_metadata` in Python do too. So does `write_with_patches` when it writes a patch to another file.
- **Truncated files open and report `stream_cut_short`.** With `cfb 0.17`, a `.rvt` or `.rfa` whose end is missing opens and reports `stream_cut_short` / `Error::StreamCutShort`; `rvt-ifc`, `rvt-gltf` and `rvt-dump` exit with status 3 unless `--allow-partial`, and the viewer warns that the file is incomplete.
- **Linked files on request, Revit's alone.** An export has the project's own model and nothing of what it links, unless `rvt-ifc --link-dir DIR` names the folder with the linked files. Then each `.rvt` that the project links is in the IFC, too, as in Revit's own export with linked files "In same project": a site of its own with its building and storeys, where the project places it ([RE-607](../reports/element-framing/RE-607-linked-files-in-one-ifc.md)). A link that's attached to a linked file is there as well, where the host sees it. One that's only overlaid in it isn't, and neither is a link that's unloaded or mirrored: Revit's export leaves out the same (#2530). Links to other kinds of file aren't followed. `rvt::research::native_linked_models` lists the linked Revit and IFC models with the name and path Revit saved for each, where the host places it, which link holds it and whether it's unloaded (experimental, #2290; checked on links that are moved and turned in RE-605).
- **MEP geometry**. Pipes are drawn as their cylinders where both ends are proven (RE-131: all 69 of RE1's, Revit 2025, and all 12 of the BIM4LCA office's, Revit 2024, are Revit's, radius, axis ends and length to 0.00001 ft). Ducts are swept along their record's line on Revit 2015 to 2027 (RE-371; oval ducts keep their box, and a flexible duct is drawn from its saved mesh or as its box, RE-526), measured against Revit's own export on Revit 2025 and held to the same Autodesk samples' 2024 saves on 2015, 2019, 2026 and 2027, and a fitting is drawn from its saved mesh where the mesh decodes whole (#1191; on Revit 2015 to 2022 since #1158). The remaining fittings and the other MEP elements keep their element record's bounding box, and the export diagnostics say so ([evidence page, "What does not work yet"](evidence.md#what-does-not-work-yet)).
- **Annotation geometry**. The 4 annotation classes (`Dimension`, `Tag`, `TextNote`, `Annotation`) decode as generic field lists, with no typed view, and do not yet render 2D annotation graphics into IFC presentation layers. Drawn sheets therefore add nothing to the IFC export: no `IfcAnnotation` shell, and none of the witness-line / leader / dimension-string geometry that a plotted sheet would need; `rvt-sheet` draws a plan as SVG instead ([`src/bin/rvt_sheet.rs`](../src/bin/rvt_sheet.rs)).
- **Schema-directed walker is partial on 2016–2023**. See §1. The stream layout and entry-point heuristics differ pre-2024; `read_adocument` returns `Ok(None)` when it can't find a high-confidence offset instead of returning possibly-wrong fields.
- **Geometry is exact only where its bytes are decoded**. On Revit 2024 and 2025 projects, walls, floors, columns, roofs, ceilings, stairs, rooms and pipes are drawn from their records, measured against Revit's own exports ([evidence page, "What rvt-rs reads from real projects"](evidence.md#what-rvt-rs-reads-from-real-projects)). On Revit 2015 to 2027 a straight wall follows its line, its layers end one by one at a corner, and roofs, floors and openings cut it as they cut the shape Revit saved for it (RE-520, RE-584 to RE-588, RE-593). On Revit 2023 to 2027, beam ends come from their saved mesh where complete (RE-517), and rooms under ceilings that step or slope take their saved mesh and `NetVolume` (RE-529); rolled steel I sections carry `FilletRadius` (RE-519); on Revit 2024 (four BIM4LCA office files), walls cut by joined columns stop at the column (RE-522) and monolithic stair landings met by two straight flights take the flights' soffit planes (RE-214, #2258). Beams, tread landings (a monolithic landing stays its box) and a sketch's arcs on Revit 2025 are drawn from their records too (RE-345), but held to the same project's 2024 save alone, which cannot catch an error that save shares: none of the 28 Revit 2025 models read (puzzbobb's 24 and RE1's four) holds a beam or a tread landing, and none of the 25 that RE-345 counts with Revit's own 2025 exports (puzzbobb's 24 and RE1 Architecture) holds a floor, ceiling or roof sketch with an arc, so no Revit export checks them. On Revit 2026 and 2027 projects beams, stair runs, tread landings (a monolithic landing stays its box) and the floors, ceilings and slabs drawn from sketch lines (with no shaft opening cut: those stay whole and the export counts the shafts, RE-345) are drawn from their records too (RE-341, held to the same project's 2024 and 2025 saves, which cannot catch an error those saves share, and not scored against Revit's export of a 2026 or 2027 file, except one stair flight); roofs keep the record-box solve as on `main`, without their slope, so a sloped roof can still be a level block. Elsewhere a body is the element record's bounding box, except railings (RE-509) and toposolids (RE-524), which have no body when their saved mesh is not drawn, and the export diagnostics say so. Every family instance that would be a box is drawn from the mesh Revit saved for display by default on Revit 2023 to 2027, where the whole mesh decodes (`--no-saved-meshes` keeps the boxes; doors and windows alone were until #1191), and so, on Revit 2024 to 2027, is a wall that embeds a curtain wall where Revit has raised its base (RE-340); on Revit 2015 to 2022 `--saved-meshes` draws them the same way (RE-78, #2396); `--family-extrusions` (opt-in, implies `--saved-meshes`) then draws an instance whose family's extrusions reproduce its mesh as extruded profiles, writing every arc as the arc, whatever its radius (RE-327, #1366). The Extrusion helpers in [`from_decoded.rs`](../src/ifc/from_decoded.rs) remain the bridge for caller-supplied dimensions.
- **Saved graphics resource budget**. IFC export uses up to 8,000,000 field values per Saved graph by default, and up to 1,000,000 in a 32-bit build, the browser viewer's among them (#2373). Use a positive `rvt-ifc --saved-mesh-graph-values <count>` or `ExportOptions::with_saved_mesh_limits` to set the per-graph limit for that export. A graph over the limit keeps its usual fallback. The selected Saved scope and the other reading limits still apply.
- **Parcel of unparsed streams**. `Global/DocumentIncrementTable`, `Global/History`, `Global/ContentDocuments`, and `Partitions/NN` chunks beyond the first are enumerated and decompressed but their internal framing is only partially reverse-engineered (see recon report §Q6 and §Q7).
