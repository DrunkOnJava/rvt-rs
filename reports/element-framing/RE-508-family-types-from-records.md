# RE-508: A family file's types and their parameter values, read from its records

**Date:** 2026-12-06
**Issues:** #1189 (W3: types and parameters; geometry not touched); follows RE-281 §6 (a family file is not read) and RE-395 (a family type table inside a project's `Family` element)
**Probes and scripts:** `probes/examples/probe_1189_increment_rows.rs` (a file's increment table, §1); `probes/examples/probe_1189_family_census.rs` (a family's record classes and, filtered, their objects, §2); `probes/examples/probe_1189_family_types.rs` (the types this reads beside the `PartAtom` table, §3); `tools/re/family_types_vs_partatom.py` compares them.
**Artefacts:**
- Autodesk's sample family of 2016 to 2026 as the phi-ag corpus holds it (`RVT_SAMPLES_DIR`, fetched by CI), and Autodesk's 2027 sample family (`rac_basic_sample_family.rfa`, sha256 `2df5452e0a46…`, local only here; CI's corpus holds a 2027 copy).
- Local only, never committed: a Revit 2015 family template (`Metric_Casework.rft`), Revit 2015 and 2025 project templates (`DefaultMetric.rte`, `Structural_Analysis-DefaultMetric.rte`, two 2025 blanks), four Revit 2020 families of a contributor's project corpus and six Revit 2025 families (§3 lists them with their hashes).

**Status:** positive, partial. On all 23 family files read (22 families and a family template, Revit 2015 to 2027), every type the `PartAtom` stream lists is read from the family's own records, 59 types, under PartAtom's names, and every one of the 279 values compared equals PartAtom's at the precision it prints; 8 voltages are not compared and 194 values are not read, 178 of them built-ins (§3, §5). The native preamble no longer refuses those families (§1), so their elements' saved parameters are read too; no IFC changes. Not measured against Revit's export of the family placed in a project, which W3 asks for.

## 1. Why every family was refused

`native_document` reads a file through its `Global/DocumentIncrementTable`. `probe_1189_increment_rows` prints its rows. On Autodesk's sample family of every release, 2016 to 2026, the table opens with 34 rows that store no element, count no episode (`m_totalEpisodes` 0) and have one version, caused by row 34, the first that stores elements; and one of them has a greatest episode below the row before it (43, then 42). The reader required of every row that it count at least its greatest episode plus one and that greatest episodes never go down, hence `invalid increment episode range` (RE-281 §6).

These rows are the increments of the template the family was made from. Routing an element's revision (`route_episode`) takes the first row whose greatest episode reaches it and follows the row's last version to a later row until one stores elements, so such a row forwards every episode it is reached by to row 34. A row is now accepted without counting its episodes where it stores no element, counts none and has one version, with no element, caused by a later row; and a row whose greatest episode is below an earlier one's is accepted only where both are such rows and forward to the same row, so the route is the same whichever is taken. Every other row is held to the old checks.

One file needed more: a 2015 structural project template of 424 increments whose first stored row is reached through 236 redirects, beyond the fixed bound of 128 the route kept. Each redirect goes to a later row (already checked), so the bound is now the table's length.

With both, every family and template file of 2015 to 2027 read opens, and the readers built on the preamble read them. `rvt-elements` gives the materials of each Autodesk sample family their saved parameters, where each said `saved-parameters-unread: invalid increment episode range` (2016 to 2027, and the 2015 template). The IFC that `rvt-ifc` writes is unchanged on all 28 files read (the families, the templates and a 2013 fixture), apart from its timestamp.

## 2. Where a family keeps its types

`probe_1189_family_census` counts a family's record classes. A family's `FamilySymbol` records are not its types: the 2024 sample family has one, `6.35 mm`, the type of the nested `Level Head - Upgrade` family that a `FamilySurrogate` names. Its types are in the `Family` record of the family itself, the one no `FamilySurrogate` names, whose `Family.m_name` is empty (id 17 on every sample family; the nested families' records are named). Its graph holds a `FamilyTypeTable`:

- `m_pairs`: one `{name, params}` per type, `params` a `FamilyParams` whose `m_params` are slots as a `FamilyInstance`'s (`m_paramId`, `m_value`, `m_int`, `m_str`, `m_elemId`, `m_instance`, `m_reporting`, `m_oExpression`);
- one more entry named `" "`, whose slots equal those of the type `m_idx` indexes in `m_pairs` (on the 2024 sample, `m_idx` 2 is `0762 x 0762mm`): the type the family was saved with, as the `Family`'s own `FamilyParams` holds it too;
- a family with no named type (`Beam.rfa`, `Test_Furniture.rfa`, the 2015 template) holds the `" "` entry alone. PartAtom lists one type there, named after the family: the file's name.

The slots follow the order PartAtom lists the parameters in. A slot's value is in the field its definition's storage type names, as for a family instance (`Registry::resolve_slot`): on the 2024 sample, `0610 x 0915mm`'s Height is `m_value` 2.5 ft (762 mm), its Width 3.0020 ft (915 mm), its Base Material `m_elemId` 5264 (`Wood - Birch`).

`native_family_types::read` takes that record, reads each named type (or the lone blank one, with no name) and each slot whose definition the file holds, through the same `parameter` projection RE-207 uses (name, kind, storage type, spec, group, SI value), with level `type`, or `instance` for an instance parameter's default; an ElementId gets the name of the material, or the `Family : Type` of the nested type, it names. `rvt::elements::parameters::family_types_lossy` gives them as JSON and `rvt-info` lists them as `family_type_records` where the file's PartAtom lists types (a project's records are not read for it).

## 3. Against PartAtom

`tools/re/family_types_vs_partatom.py` pairs each PartAtom type with the type of the same name (the lone unnamed one where PartAtom lists one) and each parameter PartAtom prints with the record's value of the same name: a length in mm or feet and inches, an angle in degrees and a number at PartAtom's precision (feet and inches to 1/512 inch), a material or family type by name (PartAtom writes a nested type `Family : Type`, or the name alone where the two are the same), a text equal, a Yes/No as Yes or No.

| file | release | sha256 | types | equal | different | not compared | not read |
|---|---|---|---:|---:|---:|---:|---:|
| `Metric_Casework.rft` | 2015 | `150b47b34278…` | 1 | 0 | 0 | 0 | 3 |
| `rac_basic_sample_family-2016.rfa` | 2016 | `fde80383b9ba…` | 3 | 15 | 0 | 0 | 0 |
| `rac_basic_sample_family-2017.rfa` | 2017 | `fce912633160…` | 3 | 15 | 0 | 0 | 0 |
| `rac_basic_sample_family-2018.rfa` | 2018 | `301fd82d5ee4…` | 3 | 15 | 0 | 0 | 0 |
| `rac_basic_sample_family-2019.rfa` | 2019 | `163824383cce…` | 3 | 15 | 0 | 0 | 0 |
| `racbasicsamplefamily-2020.rfa` | 2020 | `a16624fa9e2a…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2021.rfa` | 2021 | `acbf8b0532f0…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2022.rfa` | 2022 | `e6373e7632a7…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2023.rfa` | 2023 | `1cdff09b3fcf…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2024.rfa` | 2024 | `fe9ffd26cec4…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2025.rfa` | 2025 | `609b370aaa6b…` | 3 | 15 | 0 | 0 | 3 |
| `racbasicsamplefamily-2026.rfa` | 2026 | `00425e9d0766…` | 3 | 15 | 0 | 0 | 3 |
| `rac_basic_sample_family.rfa` | 2027 | `2df5452e0a46…` | 3 | 15 | 0 | 0 | 3 |
| `Column_Sqaure.rfa` | 2020 | `0660610efb4b…` | 2 | 4 | 0 | 0 | 0 |
| `I_Single-Flush.rfa` | 2020 | `66ae731f8541…` | 3 | 15 | 0 | 0 | 23 |
| `Mullion_Rectangle.rfa` | 2020 | `745e6c9bc4e3…` | 1 | 1 | 0 | 0 | 0 |
| `Column_Square_Tollerance.rfa` | 2020 | `7fc2c31851d2…` | 2 | 6 | 0 | 0 | 0 |
| `Beam.rfa` | 2025 | `bacb71719b9a…` | 1 | 0 | 0 | 0 | 0 |
| `Ceiling Light - Linear Box.rfa` | 2025 | `1b86806d085c…` | 8 | 48 | 0 | 8 | 104 |
| `Door-Single-Panel.rfa` | 2025 | `fdc23c92e8b6…` | 2 | 10 | 0 | 0 | 26 |
| `Test_Furniture.rfa` | 2025 | `7711e96c8a30…` | 1 | 2 | 0 | 0 | 1 |
| `Window-Fixed.rfa` | 2025 | `437de27f7271…` | 1 | 11 | 0 | 0 | 12 |
| `Test_Furniture.rfa` (another save) | 2025 | `d3f4b5f26f67…` | 1 | 2 | 0 | 0 | 1 |
| **all** | | | **59** | **279** | **0** | **8** | **194** |

The 8 not compared are a lighting fixture's voltages (120 V and 277 V), whose internal unit this does not convert. `Window-Fixed`'s Muntin Pattern is `Muntin Pattern_2x2 : Muntin Pattern_2x2` in the records and `Muntin Pattern_2x2` in PartAtom, the one nested type named as its family; the comparison takes them as equal, and the reader keeps both names.

`tests/family_types.rs` holds the sample family of every release 2016 to 2027 to this (`RVT_SAMPLES_DIR`): its three type names in PartAtom's order, one current type, Height, Length, Width and both materials on each type equal at PartAtom's precision, 15 values per file, the saved parameters read with no warning, and `rvt-info --json` listing the same types under `family_type_records` and meeting `docs/schemas/summary.schema.json`.

## 4. A length before Revit 2021

A definition saved before Revit 2021 holds no spec id (`m_specTypeId`), so RE-207's projection gives no SI value. Such a `ParamDefValue` holds `m_unitType`, an integer. Paired by caption with PartAtom's `typeOfParameter` on every 2015 to 2020 file above, each of the 66 parameters PartAtom prints as a Length is saved with `m_unitType` 0, and no other code occurs. The family-type reader gives a Double whose definition is a `ParamDefValue` with no spec and `m_unitType` 0 its SI length; no other code is read. RE-207's element reader is not changed: a project's other codes are not measured.

## 5. What is not read

- **Built-in slots.** 178 of the values PartAtom prints are built-ins (`type="system"`: Default Elevation, a door's Width and Height, a lighting fixture's photometrics), whose ids are negative and which have no definition in the file, so the field holding the value is not known (RE-207 §7; #1962 names some from Revit's IFC export). The reader lists their ids as `unresolved_parameter_ids`. PartAtom lists them in the slots' order, so its names could pair with their ids; that is not done here.
- **Two electrical definitions.** A lighting fixture's Load Classification and Ballast Number of Poles (16 values) have definitions that give no storage type.
- **Formulas.** A slot's saved value is read, not its formula.
- **Revit's export of the family placed in a project**, which W3 asks for: none was measured.
- **Geometry.** Not touched here (RE-327, RE-394, RE-490 read a family's forms).
- **Project templates** (`.rte`) hold no family of their own; their records are read as a project's, and are not measured.

## 6. Reproduce

```bash
cargo build --profile ci -p rvt-probes --example probe_1189_family_types
for f in FAMILY.rfa ...; do target/ci/examples/probe_1189_family_types "$f" > "$(basename "$f").jsonl"; done
python3 tools/re/family_types_vs_partatom.py *.jsonl
RVT_SAMPLES_DIR=... RVT_REQUIRE_CORPUS=1 cargo test --profile ci --test integration -- family_types
```

## 7. Sources

The changes in this report are based on public byte observations of the files above and on the `PartAtom` text Revit writes into each family (CLEANROOM.md source 1). No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, and no code was copied or translated from another implementation.
