# RE-636: bits 12 and 13 of the flag word against the record's own `ElementParents`

**Date:** 2026-12-27
**Issue:** #223 (the flag word at `+0x46`). Follows RE-630, which read the word behind the modification-history blocks and bit 12 on rooms, and RE-631 (#2583), RE-632 (#2584) and RE-635 (#2585), which read bits 12 and 13 class by class.
**Files:** the 34 rows for 2015 to 2023 and the 25 for 2024 to 2027 of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, and Core Interior (Revit 2024). None is committed.
**Probe:** `probes/examples/probe_re636_flag_word_element_parents.rs`
**Result:** positive for bit 12, one way for bit 13. Bit 12 (`0x1000`) equals `ElementParents.m_hasNonDetermRegenChildren` on all 1,079,017 records read, of every class and release from 2015 to 2027. Where bit 13 (`0x2000`) is set, every parent list but `m_deletion` is empty; the lists can be empty with the bit clear. What was read as the start of the record's trailer is the end of `ElementParents`. Nothing ships: no reader uses the word.

## 1. Where the lead came from

It came from comparing files saved with small changes, which tied bit 12 to this field and bit 13 to the lists. Those comparisons were made outside this work and are not reproduced here. The evidence is the files, below.

## 2. `ElementParents` runs into the trailer

After the flag word and the class tag, a record holds an optional `Outline` (its box) and an `ElementParents` (RE-80). The file's own schema gives the fields of the latter: counted lists, then one byte.

| lists | releases | fields |
|---:|---|---|
| 8 | 2015 to 2023 | `m_deletion`, `m_regenOnly`, `m_regenWildcards`, `m_nonDetermRegenChildren`, `m_dependencyParents`, `m_appearanceParents`, `m_deferredParents`, `m_deferredPropagationParents` |
| 9 | 2024 to 2027 | the same, and `m_computedParametersParents` |

The byte after them is `m_hasNonDetermRegenChildren`. Each list is a `u32` count and its entries. The entries are ElementIds, 8 bytes from 2024 and 4 before, except in `m_regenWildcards`, whose entries are `ClassDefinitionRef`s: a `u16` class tag each.

RE-35 (2024 on) and RE-315 (2023 and earlier) end the record's body before a trailer of an unread field, a flag word that is `0` or `0x01000000`, and the record size again. Read with the schema's lists, the object goes on past that point:

- **From 2024** it takes the trailer's first 12 bytes, and **before 2024** its first 8. Only the repeated size is left.
- **The trailer's `0x01000000`** is `m_hasNonDetermRegenChildren`, with the last three bytes of an empty list's count before it.
- **It fits exactly:** the lists and the byte end where the repeated size starts on 1,079,017 of 1,079,018 records. The other, on a 2019 file, is too short to hold a flag word.

`partition_record_chain` stops at a trailer whose flag word is neither value. A record whose last list held an entry could stop it. None was seen: on the 26 files of 2024 to 2027, a walk that checks only the header and the repeated size finds the same records.

## 3. Bit 12

| releases | files | records read | bit set, byte 1 | set, 0 | clear, 1 | clear, 0 |
|---|---:|---:|---:|---:|---:|---:|
| 2015 | 6 | 121,147 | 29,454 | 0 | 0 | 91,693 |
| 2016 | 3 | 39,364 | 7,473 | 0 | 0 | 31,891 |
| 2017 | 3 | 39,575 | 7,481 | 0 | 0 | 32,094 |
| 2018 | 3 | 39,668 | 7,481 | 0 | 0 | 32,187 |
| 2019 | 6 | 109,174 | 26,821 | 0 | 0 | 82,353 |
| 2020 | 3 | 39,101 | 7,080 | 0 | 0 | 32,021 |
| 2021 | 3 | 42,988 | 7,420 | 0 | 0 | 35,568 |
| 2022 | 3 | 39,208 | 7,054 | 0 | 0 | 32,154 |
| 2023 | 4 | 66,953 | 15,276 | 0 | 0 | 51,677 |
| 2024 | 11 | 250,803 | 56,532 | 0 | 0 | 194,271 |
| 2025 | 5 | 96,842 | 23,502 | 0 | 0 | 73,340 |
| 2026 | 5 | 97,189 | 23,502 | 0 | 0 | 73,687 |
| 2027 | 5 | 97,005 | 23,506 | 0 | 0 | 73,499 |

- **One reading for every class.** It holds beside the readings by class: a joined wall (RE-631), a connected pipe (RE-632), a placed room (RE-630), and the lines and family instances of RE-635. Those say what kind of element has the bit; this says which field it repeats.
- **It is a second copy, not a cause.** Why Revit sets the field is not measured. By its name it marks elements with children whose regeneration is not deterministic.
- **`m_nonDetermRegenChildren` is a different field:** a list, and not what the bit follows.

## 4. Bit 13

| releases | set, a list after `m_deletion` filled | set, all empty | clear, a list filled | clear, all empty |
|---|---:|---:|---:|---:|
| 2015 to 2023 | 0 | 141,624 | 251,554 | 144,000 |
| 2024 to 2027 | 0 | 140,979 | 294,347 | 106,513 |

- **One way:** the bit is set only on an element whose parents, if any, are deletion parents.
- **The reverse fails:** 250,513 records have the lists empty and the bit clear. On 2024 to 2027 the most common are lines (25,145), styles (`GStyleElem`, 11,991) and sketch planes (6,824). No other single bit of the word completes the rule there. On a style, RE-635 reads the bit as "no pattern cell", with "no material" on a `GStyleElem`.

## 5. The wider local corpus

119 other project saves of 2009 to 2027 that cannot be shared, some of them saves of one project:

| releases | files | records read | bit 12 differs from the byte | bit 13 set with a list filled |
|---|---:|---:|---:|---:|
| 2009 to 2012 | 9 | 206,445 | 52,573 | 0 |
| 2013 to 2023 | 22 | 220,318 | 0 | 0 |
| 2024 to 2027 | 88 | 667,785 | 0 | 0 |

- **2013 and 2014** are only here, one file each.
- **2009 to 2012 are different.** The bit is set with the byte 0 on 52,556 records and clear with it 1 on 17. The breaks of 2011 and 2012 are mostly view types, dimension strings, leader styles and dimension styles. The lists read exactly there (4 in 2009, 6 in 2010, 8 in 2011 and 2012), so the layout is not the reason. What the bit meant then is open.

## 6. Not done

- What sets `m_hasNonDetermRegenChildren`, and what keeps bit 13 clear on an element with no other parents.
- Bit 12 before 2013.
- Revit 2008, whose header is 4 bytes shorter (RE-260): one local file, not read.
- The lists themselves: only whether each is empty is used here.

## Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2015 2027
cargo run --profile ci -p rvt-probes --example probe_re636_flag_word_element_parents -- MODEL.rvt
```

It prints counts and class names only.
