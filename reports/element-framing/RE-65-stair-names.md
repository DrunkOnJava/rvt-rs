# RE-65 — Stairs and their parts named as Revit names them

**Date:** 2026-09-24
**Result:**
- Stairs, runs, landings, stringers and carriages are named as Revit's own IFC export names them:
  - a stair `Family:Stair:ElementId`, for example "Assembled Stair:Stair:620883", with `ObjectType` "Assembled Stair:_Stair-Metal-Plate Stringer";
  - each part after its stair and its number, "Assembled Stair:Stair:620883 Run 1", with `ObjectType` such as "Non-Monolithic Run:1/4" Tread 1" Nosing 1/4" Riser" or "Carriage:Carriage - 24" Width".
- Measured against Revit's export of Snowdon Towers, matched by `Tag`:

| | before | after |
|---|---:|---:|
| stairs with Revit's `Name` and `ObjectType` | 0 of 26 | 26 of 26 |
| runs | 0 of 43 | 43 of 43 |
| landings | 0 of 17 | 17 of 17 |
| stringers and carriages | 0 of 170 | 170 of 170 |
| stair parts under Revit's parent stair | 229 | 230 |

- Revit writes a multistory stair once per storey under one `Tag`, and names the later copies with a `:2` suffix. rvt-rs writes each stair once. The table counts a name equal when it equals any of the copies (`names_vs_ifc.py --any-copy`). Compared with the last copy only, 23 of 26 stairs, 37 of 43 runs, 14 of 17 landings and 140 of 170 supports are equal, and every `ObjectType` is.
- No other element changes. Core Interior, RE1 Architecture and Einhoven, which have no stairs, export byte-identical IFC apart from the timestamp. On Snowdon, a per-element comparison of class, `Name`, `ObjectType`, storey and every property set finds only these 256 elements. The one new aggregation is carriage 1557841 (§3).
- Measured on Snowdon Towers only (Revit 2024). None of the other oracles has a stair. The MIT house's one stair names a type that does not read as a stair type (§4), and stays unnamed.

-----

## 1. Types and families

A stair type, a landing type and a support type are serialised as a run type is (RE-52): `01 00 00 00 · u64 id`, with tag `db 0f` 0x47 bytes past the id. RE-44's name read, which looks for the element-data header, finds none of them, so these elements had no `TypeName`. Each kind keeps its name and a flag giving its system family at offsets of its own (`partition_stairs::component_type_at`):

| kind | family flag | values | name |
|---|---|---|---|
| stair type | `u32` +0x129 | 0 on the types of all 23 stairs Revit names Assembled Stair; 1 on the 3 it names Cast-In-Place Stair; 2 on the unused type named "Precast Stair" | after the parameter entries at +0x13f (`u32` count; each an `i64` BuiltInParameter and a string, such as the Uniformat description "Interiors") |
| landing type | byte +0x95 | 0 on the one type Snowdon's 17 landings use, which Revit names Non-Monolithic Landing; 1 on two unused types | +0x98 |
| support type | byte +0x89 | 0 on the two types Revit names Stringer (164 supports), 1 on the two it names Carriage (6) | +0x92 |

A run's family is Monolithic Run or Non-Monolithic Run, by RE-52's monolithic flag: the 3 monolithic runs are Revit's 3 Monolithic Runs.

- **Unmeasured values stay unnamed.** A value not measured against Revit gives no family: construction 2, and a landing flag of 1. With no family the element keeps its `Class-ElementId` name. (Construction 2 was measured on 2026-12-06 as Precast Stair, §8.)
- **Stairs.** A stair's family comes from its type, and Revit names the stair `Family:Stair:ElementId`. The middle word is "Stair" on 29 of Revit's 30 stair entities, whatever the type. The 30th is family instance 1603717 (§4).
- **Provenance.** The property set records `FamilyNameSource` `system_family_by_type_kind`.

## 2. Numbers

Revit numbers a stair's runs, landings and supports separately: Run 1, Run 2, Stringer 1 and so on. The number is the part's rank by ElementId among every record of its category whose reference list names the stair, whether or not it is exported.

- Stair 1240635's supports are numbered 1 to 4 and 6 to 8. Its record 1240922, Stringer 5, is in neither export, but counts.
- Ranked over the parts RE-39 aggregated, 4 supports were numbered wrong.

## 3. Choosing between two types or two stairs

A stair type lists its run type, landing type and support types in seven `u64` slots from +0xc9. `examples/probe_re65_stair_names.rs` prints them: 613998 lists run type 613941, landing type 168811 and support type 613997.

- **Two candidate types.** Eight supports name two support types, 168812 and 613997. For all seven that Revit exports, its `ObjectType` gives the one their stair's type lists (168812).
- **Two candidate stairs.** Carriage 1557841 names two stairs: 746421 and 1603717, a stairs-category family instance with no stair type. Only 746421's type lists the carriage's type (1557293), and 746421 is Revit's parent for it. RE-39 left the carriage standalone, and now it joins 746421.

So when a part names several types of its category, or several stairs, the one (stair, type) pair its stair's type lists decides.

## 4. What does not read

- **Type 54873, on Snowdon and on the MIT house.** It holds f64 values where a stair type holds its component slots, and a parameter count of 2.7 billion. The MIT house's one stair names it, and has no runs, landings or supports. `component_type_at` refuses a slot that is neither an ElementId nor unset, so the stair keeps `Stair-268838`.
- **Stair 1603717,** "Residential Lobby Stair Landing Support", is a family instance named by RE-38 already.

## 5. End-to-end measurement

| file | sha256 |
|---|---|
| Snowdon Towers Sample Architectural.rvt (local only) | `33271010919acb2a0d0d040851393a511d86ea7fd9a1f4c054797ae03e5e44a1` |
| Snowdon Towers Sample Architectural_IFC4.ifc (local only) | `ecfcb04e3e818090cf818873fe76fba8b447742bbf4d19dad6d590f09cbb985a` |
| 2024_Core_Interior.rvt | `c805df445d613b408e37337765572021265e3f5dfdc7d1fa53b22ba1600b8014` |
| RE1-Architecture.rvt | `4a78bdd68e7f4dd7806060db07c222da9a810e20b3f303c17a443294b91c8ce4` |

```bash
cargo run --profile ci --example probe_re65_stair_names -- MODEL.rvt
./target/ci/rvt-ifc MODEL.rvt -o model.ifc
python3 tools/re/names_vs_ifc.py --any-copy model.ifc REVIT_EXPORT.ifc
```

The witness observations do not change.

## 6. Addendum (2026-10-25): Revit 2025, from the native records (#323)

RE-65's type flags sit at byte offsets measured on Revit 2024 (`partition_stairs::STAIR_DIMENSIONS_SUPPORTED_REVIT_VERSIONS`), so on Revit 2025 stairs, runs and stringers kept no name and no type object. Their native records, read by member name (`native_document::extract_graphs`), hold everything the names are made of. On puzzbobb's five R2025 stair models (`examples/probe_323_stair_names_2025.rs` with `tools/re/stair_names_list.py`, Measure run [40177908506](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40177908506)):

- a `StairsElement`'s `m_typeId` names its `StairsType`, whose `m_constructionMethod` is 0 on the three models Revit names `Assembled Stair:Stair:<id>` (13, 14, 15) and 1 on the two it names `Cast-In-Place Stair:Stair:<id>` (16, 17), RE-65's encoding;
- each type's name is its `SymbolInfo.m_name` ("Stairs 1", "Cast-In-Place Stair", "50 mm Tread 10 mm Riser", "Stringer - 50 mm Width"), the part after the family in Revit's `ObjectType`;
- a `StairsRun` names its stair (`m_stairsId`) and its run type's `m_hasMonolithicSupport` its family, `Monolithic Run` or `Non-Monolithic Run`; its type is the one `OST_StairsRuns` type definition its element record names (RE-28), as RE-217 reads it;
- a `StairsSupport` names the run it carries (`m_hostCompId`) and its type (`m_typeId`); the stair type's `m_leftSideSupportTypeId` and `m_rightSideSupportTypeId` both name that type with `m_leftSupportStyle` and `m_rightSupportStyle` 1 on the three Assembled models, whose supports Revit names `Stringer`. The two Cast-In-Place models have no supports (styles 0).

The same rule holds on the BIM4LCA office (Revit 2024, Measure run [40178166596](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40178166596)): `m_constructionMethod` 1 on its 13 stairs Revit names Cast-In-Place and 0 on the one it names Assembled, every stair type's `SymbolInfo.m_name` its `ObjectType`'s. RE-65's byte path keeps naming Revit 2024 files.

`native_stairs::native_stair_parts` reads those records on Revit 2025 (`NATIVE_STAIR_NAME_REVIT_VERSIONS`), and `partition_schema_mvp::attach_native_stair_names` gives each stair, run and stringer its type, its type's name and its family, a stair the name `Family:Stair:ElementId` and a part `<stair> Run 1` or `<stair> Stringer 2`, numbered in ElementId order among the exported parts of its kind on its stair. Another construction (2, precast) or support style, and landings, are not measured on Revit 2025 and stay unnamed.

Measure run [40179287273](https://github.com/DrunkOnJava/rvt-rs/actions/runs/40179287273), this change against `main`, `-f r2025=true -f nordic=true`, `names_vs_ifc` and `type_objects_vs_ifc`:

| R2025 model | stair, flight and stringers with Revit's `Name` and `ObjectType` | elements typed as Revit types them | type objects with Revit's GlobalId |
|---|---|---|---|
| 13, 14, 15 (Assembled) | 0 → 4 of 4 each | 21 → 25 of 25 each | 17 of 21 → 21 of 25 each |
| 16, 17 (Cast-In-Place, no supports) | 0 → 2 of 2 each | 21 → 23 of 23 each | 17 of 21 → 19 of 23 each |

Each model gains its `IfcStairType`, `IfcStairFlightType` (with #962's `STRAIGHT` or `SPIRAL`) and, on 13 to 15, its `IfcMemberType`, each with Revit's name and GlobalId (RE-167). No other R2025 model changes, nor Core Interior, Einhoven or the RE1 models; the office's door sizes differ in that run only because the branch predated #972.

## 8. Precast stairs and project-parameter entries (2026-12-06, #2297)

On the four BIM4LCA housing files (Revit 2024, exported by Revit 24.0.5), Revit's export types the half-turn stairs (4 on the concrete files, 1 on the timber ones) by `IfcStairType` Tag 462868 and names them `Precast Stair:Stair:<ElementId>`, with `ObjectType` `Precast Stair:POR-1` (concrete) or `Precast Stair:POR-4.kellari` (timber). rvt-rs gave them no type: their reference lists name exactly 462868 and their native `StairsElement` records hold `m_typeId` 462868, but `component_type_at` did not read the type.

- **Construction 2 is Precast Stair.** Type 462868's tagged record holds construction 2, the value this report left unnamed when it was seen only on Snowdon's unused type named "Precast Stair". It is now read as Precast Stair, measured on this one type across the four housing files.
- **A parameter entry can name a project parameter.** The record's two parameter entries are `-1140422` (a BuiltInParameter, text "1237") and `403070`, a positive id that fits an ElementId (taken to be a project or shared parameter's, not traced further), with an empty string. The name read stopped at any parameter that was not negative. Walked past such an entry, the name is "POR-1" on the concrete files and "POR-4.kellari" on the timber ones, Revit's type Names for Tag 462868. A positive value too large for an ElementId still stops the read: type 460352's first entry is one, and that record is already rejected at its component slots.

**Releases.** This is the partition record read, which reads stair types on Revit 2024 saves (`partition_stairs::STAIR_DIMENSIONS_SUPPORTED_REVIT_VERSIONS`). On Revit 2025 to 2027 a stair type's family comes from its native `StairsType.m_constructionMethod` (§6), which still names only 0 and 1: no Revit export of a precast stair on those releases is held, so construction 2 stays unnamed there.

Probes: `probe_2297_stair_types` (each stair's reference list, the stair types it names and its native `m_typeId`) and `probe_2297_stair_type_records` (each copy of each stair type record, which of `component_type_at`'s checks it passes, and its parameter entries walked as `stair_type_name` walks them), which land with this change. Measured before it on a research branch, with the same reads: runs [47633769516](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47633769516) and [47636183073](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47636183073), with Revit's names from a lister of the housing's stair types and their occurrences' `Name` and `ObjectType`. To reproduce on the change itself:

```bash
gh workflow run measure.yml --ref main -f ref=e92c32bdc1e9998f04b9b84697cb5bd2793b28ef -f base=none -f nordic=true \
  -f models="nordic-housing-concrete-as-built nordic-housing-timber-as-built" \
  -f probe="probe_2297_stair_types probe_2297_stair_type_records" -f scorers=none
```

The change's measurement against `main` is in the pull request.

## 9. A Precast Stair type whose record the read can't name (2026-12-06, #2309)

On Autodesk's `rac_basic` sample project, stairs 513254 and 725045 had no type object, and the name `Stair-<id>`, on every save from 2024 to 2027. `probe_2297_stair_types` shows the join is right: both name type 141749, in their element record's reference list and in their native record's `m_typeId`, on every save ([run 47666312092](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47666312092)).

- **Revit 2024, the record read.** `probe_2297_stair_type_records` now prints, for each type record copy with the object tag, the bytes from its construction word (+0x129) to its parameter area (+0x13f), the area read as one string where its parameter walk stops, and the bytes after a name ([run 47668251732](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47668251732)). Type 141749's record has two component slots (171672, 171671) and construction 2, and the 18 bytes between them match those of 141734 and 141748, which read. At +0x13f, where those two hold an entry count of 2, two entries (−1002501 and −1002500, empty) and then their names, 141749 holds 13 and the UTF-16 text `Precast Stair`. After it come a word under 0x200, a second word (here 171672, one of its components) and four zero bytes, as after the names of 141734 and 141748, whose second words are not components. So the string sits where a name sits, with no entry count before it; the native record (below) gives the same name. No field seen marks that layout: #2297's type 462868, on the BIM4LCA housing, also has construction 2 and holds its count where the read expects it.
- **The native records.** `probe_2297_stair_types` now prints each stair's own `StairsType` record. Type 141749's has `m_constructionMethod` 2 and `SymbolInfo.m_name` `Precast Stair` on the 2024 and 2027 saves. On every type both reads give, the native record gives the record read's construction and name: 141734 (0, `190mm max riser 250mm going`) on `rac_basic`, and 461551 (0, `POR-3.ulkoporras`), 461554 (1, `POR-2.ulkoporras`) and 462868 (2, `POR-1`) on the BIM4LCA housing, the last of which Revit's export names `Precast Stair:POR-1`.
- **Revit 2025 to 2027.** `native_stair_parts` gave a stair a family only for constructions 0 and 1, and left a stair with no family untyped, so 141749's stairs were untyped there too.

The fix: `native_stairs::stair_family` names construction 2 `Precast Stair`, measured on 462868; and on Revit 2024 a stair type a stair names that the record read leaves out takes its family and name from `native_stairs::native_stair_types`, with no components, so its runs, landings and supports are typed as before. Any other construction stays unnamed. No Revit export of `rac_basic` is read by Measure, so the new types are checked against each other across the four saves.

To reproduce the reads (the probes as extended, at the fix's commit; Snowdon is never probed):

```bash
gh workflow run measure.yml --ref main -f ref=4a66f29e4d0fadb6c11d51b5ab3e854771416035 -f base=none -f samples=true -f sample_years="2024 2027" -f nordic=true \
  -f models="sample-2024-racbasicsampleproject sample-2027-racbasicsampleproject nordic-housing-concrete-as-built" \
  -f probe="probe_2297_stair_types probe_2297_stair_type_records" -f probe_scorer="- -" -f scorers=none
```
