# RE-630: bits of the element record's flag word against the element's own fields

**Date:** 2026-12-25
**Issue:** #223 (the flag word at `+0x46`). Follows RE-128 (bit 7 on type records), RE-261 (bits 7 and 12 against Revit's exports) and puzzbobb's table on #223 (2026-10-26).
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`:
- `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced` and `rst_basic`, each saved by 2024, 2025, 2026 and 2027;
- the five Snowdon Towers 2024 models;
- Core Interior (Revit 2024).

None is committed.
**Probe:** `probes/examples/probe_re630_flag_word_fields.rs`
**Result:** positive. Six readings hold on every record of these files: bits 0, 5, 14, 20 and 21, and bit 7 on a `WallSweep`. Two RE-261 readings are refined:
- bit 7 is a symbol with a geometry table, not any type record;
- bit 12 on a room is "placed and not in a group type".

Bit 4 is carried unchanged from 2024 to 2026 and cleared by 2027. Bits 11 and 1 do not hold as puzzbobb read them. Nothing ships: no reader uses the word.

## 1. What the probe reads

**Header.**
- The probe walks each partition's leading record chain (RE-35): a header, a body, and a trailer that repeats the size. The chain holds the project's own records, not those of the loaded families' documents, whose ElementIds can repeat a project's.
- The `u16` at `+0x0e` of a record's header counts 22-byte modification-history blocks before the record's core. The word is therefore at `+0x46 + 22 × count`, the class tag 4 bytes after it, and the header's ElementIds (category, family, owner view, design option, owner, misc) from `+0x12 + 22 × count`.
- RE-128 and RE-261 read `+0x46` behind the bbox marker. That finds only the records with no history block.

| | records |
|---|---:|
| on the 26 files | 536,461 |
| with a history block | 109,342 |

A history block is common from 2027 on: 10,275 of `rac_advanced` 2027's 17,247 records. On the 2024 Snowdon models, 35,337 of Architectural's 47,233.

**Fields.** Each record's own fields are read with `native_document::extract_graphs`, for `FamilyInstance`, `FamilySymbol`, `WallSweep`, `ElementGroup` and `RoomElem`. The two are paired by ElementId.

## 2. Readings that hold on every record

Each count is over the 26 files. "Set" and "clear" are the bit; the reading is the field.

| bit | class | reading | reading true, set | true, clear | false, set | false, clear |
|---|---|---|---:|---:|---:|---:|
| 0 (`0x1`) | `FamilyInstance` | has a curve driver (`m_pCurveDriver` set) | 2,660 | 0 | 0 | 96,093 |
| 5 (`0x20`) | `FamilySymbol` | `m_active` | 9,550 | 0 | 0 | 1,667 |
| 7 (`0x80`) | `WallSweep` | `m_typeId` -1 | 41 | 0 | 0 | 338 |
| 14 (`0x4000`) | `ElementGroup` | not nested (`m_unplacedOwnerId` -1) | 579 | 0 | 0 | 56 |
| 20 (`0x100000`) | `FamilyInstance` | `m_structType` 1 (beam) | 2,570 | 0 | 0 | 96,183 |
| 21 (`0x200000`) | `FamilySymbol` | `m_partitionSurrogateId` -1 | 5,605 | 0 | 0 | 5,612 |
| 12 (`0x1000`) | `RoomElem` | placed (`m_bIsLocationless` false) and not a member of a group type | 2,342 | 0 | 0 | 309 |

Notes on the rows:
- **Bit 7, wall sweeps:** this is the row RE-261 could not test. Of the 379 `WallSweep` records, 41 have no type.
  - In the wider local corpus, the Snowdon Towers 2025 Facades and Architectural models (not pinned) have typed sweeps of the same category, `OST_Cornices`, as the untyped ones: 17 and 306. All are clear.
  - So the bit follows the missing type, not the category.
- **Bit 14:** the nested groups are the ones whose `m_unplacedOwnerId` names the outer group's `ElementGroupType`.

## 3. Bit 7 on symbols, and bit 5 beside it

| `m_active` | `m_pGeomTable` | bit 5 | bit 7 | `FamilySymbol`s |
|---|---|---:|---:|---:|
| true | set | 1 | 1 | 9,550 |
| false | set | 0 | 1 | 1,139 |
| false | set | 0 | 0 | 8 |
| false | null | 0 | 0 | 520 |

- **Bit 5:** it is `m_active` (§2).
- **Bit 7 needs a geometry table:** no symbol without one has bit 7 (520 of 520).
- **The table alone isn't enough:** the 8 are all `0x80a` and inactive. They are 7 `OST_SpecialityEquipment` symbols on Snowdon Architectural 2024 and 1 `OST_Coupler` on Snowdon Structural 2024. No top-level field sets them apart.

RE-128 and RE-261 read bit 7 as "a type record". These files say it is narrower:

| class | records with bit 7 |
|---|---|
| `FamilySymbol` | 10,695 of 11,223 |
| `SysMullionFamSym` | 4,119 of 4,119 |
| `SysPanelFamSym` | 2,643 of 2,643 |
| `BaseRailingSym` | 413 of 413 |
| `ContinuousRailSymbol` | 315 of 315 |
| `StairsTriserSymbol` | 154 of 154 |
| `NestedFamSymRefElem` | 84 of 108 |
| `StairsSym` | 64 of 64 |
| `LegendComponentGRepHolder` | 61 of 61 |
| `WallSweep` | 41 of 379 |
| `RvtLinkSymbol` | 30 of 34 |
| `MasterImportSymbol`, `SlaveImportSymbol` | 16 of 18, 8 of 14 |
| `RampSym`, `DirectShapeType` | 2 of 2, 1 of 1 |

**Corrected 2026-12-28:** the table first had 102, 30, 16 and 8 as the totals of the nested, link and import symbols. It left out the files where no record of the class has bit 7, as the probe printed no line for them. It prints one now.

No other class has it: 18,646 records with bit 7, out of 536,461. That leaves out the system types: wall, floor, roof, duct, pipe and view types, and the sweep and reveal types (`CorniceAttr`, `RevealAttr`).

## 4. Bit 12 on rooms: the 88

RE-261 found bit 12 on exactly the rooms Revit exports as spaces. puzzbobb found 88 placed rooms with it clear.

| `RoomElem` | set | clear |
|---|---:|---:|
| placed | 2,342 | 88 |
| not placed | 0 | 221 |

The 88 are all on Core Interior. Each is a member of a model group's definition: its `m_unplacedOwnerId` names an `ElementGroupType` (four group types), and its design option is -4. Counting them as not placed makes the row exact (§2). It also explains RE-261's export result, since Revit doesn't export a group type's member as a space.

## 5. Bit 4 (`0x10`) across releases

The probe prints the records with bit 4 and an FNV-1a hash of their ascending ElementIds.

| project | 2024 | 2025 | 2026 | 2027 |
|---|---:|---:|---:|---:|
| `rac_basic` | 1,555 | 1,555 | 1,555 | 0 |
| `rac_advanced` | 13,765 | 13,765 | 13,765 | 0 |
| `rme_basic` | 18,342 | 18,342 | 18,342 | 0 |
| `rme_advanced` | 18,588 | 18,588 | 18,588 | 0 |
| `rst_basic` | 1,510 | 1,510 | 1,510 | 0 |

- **Same records:** within each project the 2024, 2025 and 2026 hashes are equal, so the same ElementIds carry it.
- **Not on new records:** records added between saves don't take it. For example, `rac_basic` has 8,288, 8,327 and 8,401 records.
- **Cleared:** no 2027 save has it.
- **Elsewhere:** the Snowdon 2024 models carry it on 1,827 to 2,860 records each, and Core Interior on none.

This is puzzbobb's "not rewritten since an older release", with 2027 the release that clears it.

## 6. What does not hold

- **Bit 11 (`0x800`) as a room's `m_dCalculatedSupplyAirflow` == 0.** Only the `rac_advanced` and `rme` saves have a room with the bit. There:
  - `rac_advanced`: 91 rooms with zero airflow are set and 25 are clear.
  - `rme_basic` and `rme_advanced`: 78 with zero airflow are set, and 87 with non-zero airflow are set too.

  No top-level field of the room separates it.
- **Bit 1 (`0x2`) on a group as "owned by a view".** It holds on 634 of 635 groups. The exception is a nested model group on Snowdon Architectural 2024 (word `0x102a`) that has the bit and no owner view. The wider local corpus has 31 more such group records, on files not pinned here. A reading that covers them is not found.

## 7. Not done

- Bit 12 on walls and pipes needs the wall's joins and the pipe's connectors, which are not top-level fields. RE-261 checks walls against one export.
- Bits 16 and 22: no top-level field of `FamilySymbol` or `FamilyInstance` separates them.
- The 8 symbols of §3, and bit 11.
- Revit 2023 and earlier: their records use 4-byte ElementIds and another header layout, and the probe reads 2024 to 2027 only.

## 8. Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2024 2027
for f in samples/*.rvt; do
  cargo run --profile ci -p rvt-probes --example probe_re630_flag_word_fields -- "$f"
done
```

Each run prints, per reading, the four counts and the first ten records that break it, and the symbol and bit-7 tables and the bit-4 line above. It prints counts, ElementIds and words, no coordinate.
