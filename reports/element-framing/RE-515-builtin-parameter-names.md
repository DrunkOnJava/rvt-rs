# RE-515: Built-in parameter names and family slot fields, measured against Revit's own export

**Date:** 2026-12-05
**Issues:** #1962 (both parts); follows RE-207 §7 and RE-210; #255 (the catalog closed unmerged)
**Probe and scripts:** `probes/examples/probe_re515_builtin_parameter_values.rs` (with `--slots` for §4); `tools/re/builtin_parameter_labels.py` pairs the probe's lines with Revit's export and prints the rows of `src/research/builtin_parameter_names.rs` (`--rust`); `tools/re/revit_property_sets_vs_ifc.py` (RE-210) scores the export in §6.
**Artefacts:**
- puzzbobb's Revit 2025 models (`R2025_Models.zip`, sha256 `8673d803fb0b9b6aa20d08448eeed16eb34222566bfaf7a2dc761c064dc30d6a`, Apache-2.0, #356) and their exports with Revit's property sets (`R2025_Models_wRVTSets.zip`, sha256 `ff9b3946eddcaff52ba42e28d77ea556aa5df905a13402d7f25692758bf59559`), as `research/r2025-models.tsv` fetches them for Measure: the 19 models that have both.
- Autodesk's Snowdon Towers Sample HVAC and Architectural, 2025 edition (sha256 `a1756cfd451dc8ec7b68de4b4cf6decfb466e77fd815a1198c8f888731d31bfe` and `8ac90a85bc3e2f3677b9978850bc90c50f79e488ab58b54e6da0efd53150d334`), with Revit 2025's IFC4 exports with "Export Revit property sets" (`3505ed9e8dd51a9afb63a72829c2b169d99f7e63f8e924ba5a62582d694af6d8` and `18df1f114cf9921959567bba2668636a8c8165d1280b251aa3dbd9d7ce8df466`): the files RE-210 measures, local only and never committed.

**Status:** positive, partial. 46 built-in ids are named (§3; 49 matched, 3 left out, §6), 28 of them with the field of a family slot that holds their value (§4): a window type's Width (−1001301) and Height (−1001300) are its slot's `m_value`, matched with Revit's value on 88 and 93 types and contradicted on none. `rvt-elements`, Python and the viewer list them by name; `rvt-ifc --revit-property-sets` writes them, and on Snowdon Architectural 76,364 properties are Revit's, against 59,625 on `main` (§6), with no value Revit's export contradicts or leaves out that `main` does not. The default export is unchanged. Of the 81 built-in ids rvt-rs reads and the 468 slot fields, the rest are not named, for the reasons in §5.

## 1. Before

A saved value whose parameter id is negative is a built-in parameter (`BuiltInParameter`). The file holds no definition for it, so RE-207 listed it by its id with no name (§7 there). A family type's own `FamilyParams` holds its built-in slots too, with every field (`m_value`, `m_int`, `m_str`, `m_elemId`) filled, and nothing in the file says which one is the value: a window type's Width and Height were not read. #255 carried a catalog of names, which was closed unmerged because its origin was not recorded as a file's bytes.

## 2. Method

Revit's IFC export with "Export Revit property sets" writes an element's visible parameters by name, one set per parameter group, on the product whose Tag is the element's id, and its type's on the type object whose Tag is the type's id, or on the element in sets named with `(Type)` where the type has none (RE-210 §2). That names the built-ins the export holds, from files anyone can fetch (the R2025 models) and from the Snowdon files RE-210 already measures.

`probe_re515_builtin_parameter_values MODEL.rvt` prints each built-in value rvt-rs reads for the elements the walker decodes (RE-207's reader): the element, its walker class, the id, the storage type, the value, its level, the record it was read from and, for an ElementId, the name of what it names. To pair levels and phases as well, RE-207's reader now names an ElementId that names a `Level` (its `m_text`) or a project `ProjectPhase` (its `m_name`, an embedded family's skipped), as it already named materials and family types.

`builtin_parameter_labels.py OUT.json MODEL.jsonl REVIT.ifc …` pairs each value with the properties of the record it was read from that hold the same value: a Double against a length, area or volume (feet to metres to the power 1, 2 or 3, or a length at 1/304.8² of that, as Revit 2025 writes some type lengths, RE-210 §9), an angle or a number; an Integer against an integer, or 0 and 1 against a Boolean; a String against a non-empty text; an ElementId against the label of what it names. Every property a value matched is a candidate for its id, contradicted where the record holds both and the values differ. An id is named when:

1. one candidate has the most matches less contradictions, at least 2 matches, and at most 5% of its pairings contradicted;
2. at least one record where it matched and the runner-up did not;
3. unless it is a text or an element, at least two distinct values matched (a length always 0 matches every other zero length);
4. every walker class that names the id on its own names it alike;
5. no other id is named alike from the same records (their values agree on every one, and the export cannot say which of the two Revit shows).

Revit writes only the parameters an element shows, and a category can hide one: a curtain wall shows no Base Extension Distance. Each id named therefore also lists the IFC classes of the elements it matched on whose records show the property at least 90% of the times they hold a value.

## 3. Names

| outcome over the 81 ids and 468 slot fields read | count |
|---|---:|
| named | 52 |
| no record of it in Revit's export (materials, a room's texts) | 203 |
| no property holds its value | 172 |
| one value only (rule 3) | 64 |
| too few matches | 41 |
| tied | 7 |
| same values as another id (rule 5) | 6 |
| contradicted | 3 |
| not told apart from the runner-up | 1 |

The 52 merge into 49 ids: Assembly Code (−1002500), Description (−1010103) and Fire Rating (−1001206) are named alike as a value and as a slot's `m_str`. Three of the 49 are left out (below and §6), so 46 are named. 18 of the 46 match on at least one R2025 model as well as on Snowdon (the `local_only` column of `src/research/builtin_parameter_names.rs` is false for them); 28 match on Snowdon alone. Among them: Base and Top Extension Distance (−1012829, −1012828, told apart on 6 walls), Mark (−1001203, 1,286), Type Mark (−1001405), Type Name (−1002001), Phase Created (−1012100, 6,703, read from the phase it names), the roof's Base Offset From Level, Fascia Depth and Maximum Ridge Height, a railing's Base Offset (−1008621, 141).

Not named, for example:

- −1001108 and −1001111 both match Base Offset on 1,228 walls with no contradiction, and their values agree on every wall (rule 5). So do −1002062 and −1001352 for Level, on 4,994 elements.
- −1002000 and the three ids after it, an instance's type, match Family and Type and Type alike on 3,726 elements: Revit writes both from the one id (tied).
- −1001105 matches Height on 14 walls; Unconnected Height, its runner-up, contradicts it on 670.
- −1001954 matches Related to Mass, Has Association and Structural on 176 floors, all false (rule 3).

Unconnected Height (−1001101), Top Offset (−1001109) and Calculate Coefficient of Utilization (−1140040) pass these rules and are still left out (`LEFT_OUT` in the script, §6): on some elements their saved value is not what Revit's export shows, or Revit's export shows none, which pairing one record at a time does not catch.

## 4. Family slot fields

`probe_re515_builtin_parameter_values --slots` prints, for each family instance and family type, each slot of a built-in id that no definition resolves, once per field, with the storage type the field would hold. The same pairing then names the field Revit's export shows (rule 4's per-class check and a rule that two fields of one slot cannot both be named apply).

| id | field | name | types matched | contradicted |
|---|---|---|---:|---:|
| −1001300 | `m_value` | Height | 93 | 0 |
| −1001301 | `m_value` | Width | 88 | 0 |
| −1001304 | `m_value` | Rough Height | 145 | 0 |
| −1001305 | `m_value` | Rough Width | 145 | 0 |
| −1001302 | `m_value` | Thickness | 26 | 0 |

and 23 more (lighting fixtures' photometrics, Default Elevation, duct fittings' Half W0 and Half H0, a window's Solar Heat Gain Coefficient and Visual Light Transmittance, which Revit shows on no Snowdon door, so the writer writes them on no class). Height and Width match on 6 R2025 models and Snowdon Architectural; on the R2025 models, at 1/304.8² of the saved value (RE-210 §9).

`Registry::resolve_slot` reads a built-in slot from the field its row names, where the field is the one its kind's storage type uses, so RE-207's reader now lists a window type's Width and Height with their values.

## 5. What is not named

Built-ins rvt-rs does not read are not named: the reader takes a record's typed parameter sets, its family slots and the native fields validated as built-ins, and Revit's export writes many more (Area, Volume, Length, which Revit computes). A material's values (−1002550 and the rest) and a room's texts are in no set of Revit's export. The names are Revit's English (ENU) ones; the exports measured are all ENU.

## 6. The export

`rvt-ifc --revit-property-sets` (RE-210) writes a named built-in in its row's set, as a value of its row's kind (a length in metres, a Yes/No as a Boolean), on an element whose IFC class its row lists. Scored with `tools/re/revit_property_sets_vs_ifc.py` against Revit's exports, `main` at `2d5128ed` against this change, both built with `--profile ci`:

| models | equal, before | equal, after | other set | differ | not written by Revit | Revit's, not written |
|---|---:|---:|---:|---:|---:|---:|
| Snowdon Architectural | 59,625 | 76,364 | 369 → 562 | 18 | 471 | 117,153 → 100,414 |
| Snowdon HVAC | 50,173 | 53,842 | 0 | 0 | 0 | 59,911 → 56,242 |
| the 19 R2025 models | 2,502 | 3,086 | 0 | 126 → 210 | 18 | 4,403 → 3,735 |

- On the R2025 models every property that differs, before and after, is a length Revit's export writes at 1/304.8² of its value (the scorer counts them: 126 and 210). [Measure run 51394009022](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51394009022) on the merge with `main` gives the same row.
- On Snowdon Architectural the 193 more in another set are all in Revit's `(Type)` sets on the element, where its type has a type object that rvt-rs writes them on, as RE-210 §5 records for 13 type objects: Type Mark, Fire Rating and Assembly Code on 61 walls of one type (183), Default Elevation on 9 family types and one Description. Nothing more differs, and nothing more is written that Revit's export does not hold.

Three names the rules of §2 give are left out, because on some elements the value read is not what Revit's export shows, where §3's pairing cannot see it (an earlier draft wrote them, and Snowdon Architectural then had 11 more that differ and 18 more not written by Revit):

- **Unconnected Height (−1001101).** Revit's export differs on 7 walls: on 5 whose top is attached to a level it writes the height the wall reaches, not the height saved; on 2 unconnected ones (908754 and 2059181) the reason is not found. Leaving out only the walls attached to a level (their `m_upToLevelId`) would also drop 673 attached walls whose value equals Revit's, and keep the other 2.
- **Top Offset (−1001109).** Revit's export holds none on 18 walls it writes as curtain panels (`IfcPlate`, category Curtain Panels), which rvt-rs writes as curtain walls. It writes Top Offset on every other wall, an unconnected one included (425 walls, which Revit writes with no Top Constraint). Nothing here yet tells a wall that is a curtain panel apart.
- **Calculate Coefficient of Utilization (−1140040).** Revit's export differs on 4 lighting fixtures.

Each id named, by the values the reader names and the property of that name it matched most (`builtin_parameter_labels.py --table`, on this change's reader, so a slot named in §4 counts as a value), on the R2025 models and on Snowdon:

| id | name | R2025 matched | R2025 contradicted | Snowdon matched | Snowdon contradicted |
|---|---|---:|---:|---:|---:|
| −1001203 | Mark | 18 | 0 | 1,268 | 0 |
| −1001206 | Fire Rating | 0 | 0 | 41 | 0 |
| −1001210 | Frame Material | 0 | 0 | 124 | 0 |
| −1001300 | Height | 12 | 0 | 81 | 0 |
| −1001301 | Width | 12 | 0 | 76 | 0 |
| −1001302 | Thickness | 6 | 0 | 20 | 0 |
| −1001304 | Rough Height | 12 | 0 | 133 | 0 |
| −1001305 | Rough Width | 12 | 0 | 133 | 0 |
| −1001306 | Length | 0 | 0 | 21 | 0 |
| −1001320 | Default Elevation | 12 | 0 | 28 | 0 |
| −1001405 | Type Mark | 12 | 0 | 72 | 0 |
| −1001701 | Base Offset From Level | 16 | 0 | 20 | 0 |
| −1001705 | Maximum Ridge Height | 16 | 0 | 20 | 0 |
| −1001711 | Fascia Depth | 17 | 0 | 20 | 0 |
| −1001951 | Height Offset From Level | 0 | 0 | 176 | 0 |
| −1002001 | Type Name | 66 | 0 | 270 | 0 |
| −1002300 | Height Offset From Level | 0 | 0 | 68 | 0 |
| −1002500 | Assembly Code | 12 | 0 | 177 | 0 |
| −1005193 | Height | 0 | 0 | 33 | 0 |
| −1005195 | Render Appearance | 0 | 0 | 16 | 0 |
| −1005198 | Render Appearance Properties | 0 | 0 | 15 | 0 |
| −1005432 | Solar Heat Gain Coefficient | 0 | 0 | 5 | 0 |
| −1005433 | Visual Light Transmittance | 0 | 0 | 5 | 0 |
| −1007219 | Top Offset | 0 | 0 | 2 | 0 |
| −1007272 | Up text | 0 | 0 | 2 | 0 |
| −1007275 | Down text | 0 | 0 | 2 | 0 |
| −1008621 | Base Offset | 10 | 0 | 131 | 0 |
| −1010003 | Depth | 0 | 0 | 14 | 0 |
| −1010103 | Description | 0 | 0 | 42 | 0 |
| −1010105 | Type Comments | 0 | 0 | 5 | 0 |
| −1010500 | Wattage Comments | 0 | 0 | 5 | 0 |
| −1010501 | Lamp | 0 | 0 | 15 | 0 |
| −1010505 | Tilt Angle | 0 | 0 | 14 | 0 |
| −1012100 | Phase Created | 185 | 0 | 6,518 | 0 |
| −1012825 | Horizontal Profile Offset | 0 | 0 | 59 | 0 |
| −1012827 | Vertical Profile Offset | 0 | 0 | 59 | 0 |
| −1012828 | Top Extension Distance | 107 | 0 | 1,079 | 0 |
| −1012829 | Base Extension Distance | 107 | 0 | 1,079 | 0 |
| −1114211 | Half W0 | 0 | 0 | 32 | 0 |
| −1114212 | Half H0 | 0 | 0 | 32 | 0 |
| −1140034 | Photometric Web File | 0 | 0 | 14 | 0 |
| −1140252 | WFU | 0 | 0 | 5 | 0 |
| −1150107 | Initial Color Temperature | 0 | 0 | 17 | 0 |
| −1150126 | Emit from Line Length | 0 | 0 | 2 | 0 |
| −1150130 | Light Source Symbol Size | 0 | 0 | 3 | 0 |
| −1154647 | Default Elevation | 6 | 0 | 114 | 0 |

None is contradicted. The 18 ids with a match on an R2025 model are the rows whose `local_only` is false; the other 28 match on Snowdon alone and are `local_only`. With `--revit-property-sets`, the export's diagnostics count the values written under a `local_only` name (`revit_property_sets_local_only_values`): 753 on Snowdon Architectural, 1 on Snowdon HVAC, 0 on each R2025 model.

Without the option the export is unchanged: on Core Interior, Snowdon HVAC and Architectural, and the 19 R2025 models, the IFC of this change equals `main`'s line for line apart from the export timestamp, and the diagnostics byte for byte.

## 7. Reproduce

```bash
cargo build --profile ci -p rvt-probes --example probe_re515_builtin_parameter_values
P=target/ci/examples/probe_re515_builtin_parameter_values
for m in MODEL ...; do $P $m.rvt > $m.jsonl; $P --slots $m.rvt >> $m.jsonl; done
python3 tools/re/builtin_parameter_labels.py --rust out.json \
  MODEL.jsonl REVIT_EXPORT_WITH_REVIT_SETS.ifc ...
```

With the 19 R2025 models (each `<model>.rvt` with its `<model>_rvt.ifc` from the Revit-sets archive) and the two Snowdon models with their exports, the script prints the 46 rows of `NAMES` on `main`'s reader as it was before this change (`a408cb34`): 49 pass §2's rules, and the three of §6 are in its `LEFT_OUT`. Run on this change's reader, `--rust` no longer reproduces them, since the reader already resolves the slots it names; `--table` prints §6's table. IfcOpenShell 0.9.0.post1, as `tools/ci/requirements-ifc.txt` pins.

## 8. Sources

The changes in this report are based on public byte observations of the files above and on Revit's own IFC exports of them (CLEANROOM.md sources 1 and, for what the export writes, 5: revit-ifc's `Release_25.x.x` branch as RE-210 cites it, read and not copied). No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, no code was copied or translated from revit-ifc, and no catalog of built-in names from any other source was read: every name is one Revit's export wrote.
