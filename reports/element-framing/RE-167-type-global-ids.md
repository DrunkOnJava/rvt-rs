# RE-167: a type object's GlobalId comes from the instance's original symbol

**Backlog:** B60, B72, B73. **Status:** positive. **Shipped in:** #663 (family instance types) and #666 (door and window types), both 2026-10-04.

**Written:** 2026-10-23, from the record of #663 and #666, because the code cited RE-167 without a report. Nothing was re-measured for this report.

**Evidence:** red runs on draft #662 (run 37219969064) and draft #665, with the output in each PR's test commit; green Corpus health runs 37224351714 and 37225506986. The real-file targets are `tests/type_global_ids.rs` (`type_objects_take_revits_global_ids`) and `tests/door_type_global_ids.rs` (`door_and_window_types_take_revits_global_ids`). No probe: the targets are the check.

**Files:** the four RE1 models (`ifc-ecs-re1-*.rvt`) against Revit's IFC2X3 exports of them, and Core Interior (`magnetar-2024-core-interior.rvt`, sha256 `c805df44…`) against Revit's `2024_Core_Interior_slim.ifc` (`bfdf36ff…`). Full hashes are in `research/witness-registry.json`.

## 1. The original symbol

Revit gives a family instance's type object the GlobalId of the instance's original symbol (`ExporterIFCUtils.GetOriginalSymbol` in Revit's API), and writes one type object per original symbol, keeping the symbol's Tag. The instance's `GElement` data object holds that symbol's ElementId 20 bytes before its end: a `FamilySymbol`, `SysMullionFamSym` or `SysPanelFamSym`. Where an instance's copies disagree, the copy in the highest-numbered partition decides (Core Interior's doors).

An instance that uses its own geometry (`0xffffffff` in that slot) takes a sub-element GlobalId of itself, as revit-ifc's `InstanceAsType` does. A type Revit writes under several entities keeps its own GlobalId on the group holding its lowest ElementId, and the others are hashed from the entity and predefined type.

## 2. Doors and windows

Revit hashes a door's or window's type GlobalId from its original symbol's GlobalId and the door's flip: the MD5 of `<symbol GlobalId>Sub-element:Flipped: <True|False>`, followed by ` InAssembly: False` from revit-ifc 25.4 on (a Revit 2025 or later file; Core Interior's 2024 export has no suffix). The flip comes from the door's box centre and facing against its host wall's axis, as revit-ifc's `DoorWindowInfo` does; a door with no host is not flipped. A door type is written once per flip.

## 3. Measured

Both targets pass on RE1 Architecture, Electrical, Mechanical and Plumbing and on Core Interior: every element typed in both rvt-rs's export and Revit's has its type object's GlobalId equal to Revit's. The targets compare only elements typed in both, so they do not show that rvt-rs types every element Revit types. Core Interior's witness observation changed with them, from IfcColumnType 1 to 175, IfcSlabType 5 to 7 and IfcDoorType 3 to 10, and IfcOpenShell validates the export with no issues.

## 4. Not established

- At #666 the typed-no-geometry export mode wrote no type objects, so no flip-dependent GlobalId was written there (B74). #694 changed that: the mode keeps each element's type object, entity, GlobalId and name, as `tests/typed_no_geometry_types.rs` checks.

## 5. Addendum (2026-12-06): instances whose slot is elsewhere (#2299)

**Status: positive.** On the BIM4LCA files (Revit 2024 saves), Revit writes 1,543 family instances as their own type (1,426 columns, 116 beams and 1 casework element written as `IfcFurniture`, counted once per file): their type GlobalId is their own with index 2048 XORed into bytes 10 and 11, revit-ifc's `InstanceAsType`. rvt-rs gave them their symbol's shared type, because the slot §1 reads 20 bytes before the object's end holds 0 or a value that is no ElementId there: their `GElement` objects are 7,648 to 58,198 bytes long, against at most 868 for the agreeing columns, beams and furniture, and the slot sits inside other data.

After its ElementId, a stamp and its class word, a `GElement` object holds a counted list of sub-objects with class tags (`04 80` at +34, the count at +38, entries of a u32 index and a u16 tag from +42). Named from the file's schema (`probe_2299_original_symbols`, [run 47677637245](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47677637245)), on every model Measure reads with a Revit export, held-out ones aside:

- all 1,543 hold both a `GInstance` and a `Geometry` sub-object, and so do Core Interior's 164 columns whose slot holds `0xffffffff`;
- on those models, counted by IFC class, no other element of a family-instance class holds both (a mass the BIM4LCA office writes as a space, `IfcSpace`, does, and the class-free rule changed its space type's GlobalId away from Revit's): the family instances whose type GlobalId agrees with a shared type hold `GInstance` without `Geometry` (beams, columns, furniture, doors, windows, plates, fixtures and members), and the proxies, members, shading devices, solar devices and geographic elements that hold `Geometry` hold no `GInstance`;
- slabs, stair flights, ramps and one railing hold both, none of them family instances.

**Both sub-objects are necessary, not enough.** revit-ifc gives an instance its own type only where its geometry is not just a reference to its symbol's and its solids, faces and edges also differ from its symbol's (`GeometryUtil.UsesInstanceGeometry`, CLEANROOM.md source 5); the sub-objects answer only the first. On Autodesk's `rst_basic` 2024 save, against two of Revit's cloud exports (24.3 and 26.5, kept local) by Tag, the rule fixed 24 beams and a column and broke 26 structural foundation family instances (piles and pile caps), which hold both while Revit shares their type. Neither the slot, nor the objects' length, nor their sub-object lists beside their symbols' tell the two groups apart. So the rule is held to the classes Revit's exports back, by the category of every element whose type changes: structural columns (278 on the office as built, 1 on `rst_basic` 2024, 4 on `rme_basic` 2024), structural framing (21 on the concrete housing, 24 on `rst_basic`), columns (4 on the concrete housing) and casework (1, on the concrete housing only), each agreeing with Revit's export where one is held. Held to those, it also leaves the BIM4LCA office's mass written as a space with the type GlobalId Revit gives it, which the unheld rule changed. On `rme_basic` 2024's cloud export it fixes four columns and breaks none. An instance of those classes whose copies in the highest partition all hold both now uses its own geometry, whatever its slot holds; any other keeps §1's slot. On Autodesk's samples (Snowdon left out), every element's outcome is the same on its 2024 to 2027 saves ([run 47680727826](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47680727826)), so the rule applies from 2024, as §1 does; only the 2024 files have Revit's export behind it. The class word's high half does not separate the two kinds of object, and `GElement` declares no members in the schema (field count 0, [run 47679297667](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47679297667)). The list is not read on about two thirds of the elements' highest copies on the housing files and a third to two fifths on the office files; none of them is a family instance typed in both exports.

Measured at `4128f2cd` against `main` ([run 47696727916](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47696727916), exports kept): the four office files' exports equal the build held to furniture ([run 47690976352](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47690976352)), so the mass keeps Revit's space type, and the six housing files' equal the class-free build's ([run 47675059886](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47675059886)), so every own type it gave there is in these classes. With ids left out, the concrete housing as built and the office as built change only in column, beam and furniture types and their sets and relations, and the property census (`psets_vs_ifc`) does not move. Against the furniture build, only `rac_basic`'s 2024 to 2027 saves move: its Kitchen Island casework (type 692863) takes its own type GlobalId, which no Revit export Measure holds checks. The same-project gates pass; held out, 25 of 25 exports are identical ([run 47696737534](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47696737534)).

```bash
gh workflow run measure.yml --ref main -f ref=4128f2cdc16e7c528085f1d34d3542f7abba5124 -f base=main \
  -f nordic=true -f r2025=true -f samples=true -f keep_ifc=true
```

Not established: 18 of #2299's 44 type GlobalIds on the concrete housing differ for other reasons (14 ladders, coverings and windows of one type, and four windows), not read here.

To reproduce the census (the probe at the commit named; the scorer is on `research/2299-type-globalids`, kept for it):

```bash
gh workflow run measure.yml --ref research/2299-type-globalids -f ref=c41dee148c2d7bca2a78cb4e527296247e86b760 -f base=none -f nordic=true -f r2025=true \
  -f models="nordic-* r2025-* core-interior einhoven re1-*" \
  -f probe=probe_2299_original_symbols -f probe_scorer=- -f scorers="type_global_id_sources_vs_ifc"
```
