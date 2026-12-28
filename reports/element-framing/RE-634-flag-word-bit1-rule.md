# RE-634: bit 1 of the flag word follows from bits 5, 6 and 8

**Date:** 2026-12-27
**Issue:** #223 (the flag word at `+0x46`). Follows RE-633, which read bit 1 class by class and left 4 lines and 23 sketch grids unexplained.
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, and Core Interior (Revit 2024). None is committed.
**Probe:** `probes/examples/probe_re634_flag_word_bit1_rule.rs`
**Result:** positive. Bit 1 (`0x2`) is clear exactly when bits 5 (`0x20`) and 8 (`0x100`) are set and bit 6 (`0x40`) is clear, on all 541,839 records. It is the only exact rule of its shape. Nothing ships: no reader uses the word.

## 1. Where the rule came from

The lead came from comparing files saved with small changes, which tied bit 1 to bits 6 and 8. Those comparisons were made outside this work and are not reproduced here. That lead alone misses 1,236 records here; the bit 5 term was added from these files and removes every miss. The evidence for the rule is the files, below.

## 2. The rule

The word is read as RE-630 reads it. Counts are of chain records; RE-633's 536,461 are distinct ElementIds.

| bit 5 | bit 6 | bit 8 | bit 1 set | bit 1 clear |
|---:|---:|---:|---:|---:|
| 0 | 0 | 0 | 282,675 | 0 |
| 0 | 0 | 1 | 1,236 | 0 |
| 0 | 1 | 0 | 2,288 | 0 |
| 1 | 0 | 0 | 6,137 | 0 |
| 1 | 0 | 1 | 0 | 184,374 |
| 1 | 1 | 0 | 25,957 | 0 |
| 1 | 1 | 1 | 39,172 | 0 |

No record has bits 6 and 8 set and bit 5 clear. Every one of the 26 files has records on both sides of bit 1, and none has a miss.

- **The bit 5 term:** the 1,236 records it decides are 1,139 `FamilySymbol`, 33 `SysPanelFamSym`, 31 `SysMullionFamSym`, 25 `GeoLocation` and 8 `NestedFamSymRefElem`. RE-630 read bit 5 on a `FamilySymbol` as `m_active`, and RE-633 found every inactive symbol with bit 1.
- **RE-633's nesting:** bit 6 only with bit 1 is part of the rule.
- **RE-633's leftovers:** the 4 family lines and the 23 sketch grids have bits 5 and 8 set and bit 6 clear, so the rule has them clear of bit 1, as they are. What gives them those bits is still open.

## 3. Other rules of the same shape

22 other bits vary over these files. Of the 13,288 rules "bit 1 is clear exactly when these one to three bits have these values", one is exact:

| bit 1 clear when | misses |
|---|---:|
| bit 5 set, bit 6 clear, bit 8 set | 0 |
| bit 5 set, bit 8 set, bit 15 clear | 8 |
| bit 6 clear, bit 8 set, bit 13 clear | 1,228 |
| bit 6 clear, bit 8 set | 1,236 |

## 4. The wider local corpus

On 106 2024 to 2027 saves of puzzbobb's local corpus (some of them saves of the pinned projects; not shareable), 1,003,079 records. They are the 103 saves of RE-632 and RE-633 and 3 damaged ones, whose record chains read and whose fields don't. On them the rule has no miss, and is again the only exact one. Without the bit 5 term it misses 1,341.

## 5. Not done

- What bit 8 means, and bits 5 and 6 beyond the classes RE-630 and RE-633 read. The rule relates bits; it does not say what bit 1 is for.
- Revit 2023 and earlier, as RE-630.

## 6. Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2024 2027
cargo run --profile ci -p rvt-probes --example probe_re634_flag_word_bit1_rule -- samples/*.rvt CORE_INTERIOR.rvt
```

`CORE_INTERIOR.rvt` is the path of Core Interior, which isn't one of the fetched samples. The rules of §3 are scored over all the files of one run, so it has to be in the same one.

It prints counts and class names only.
