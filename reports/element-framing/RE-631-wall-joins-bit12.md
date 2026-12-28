# RE-631: bit 12 of a wall's flag word against the wall's own joins

**Date:** 2026-12-26
**Issue:** #223 (the flag word at `+0x46`). Follows RE-261 (bit 12 against the wall joins of one Revit export) and RE-630 (the word read behind the modification-history blocks).
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, Core Interior (Revit 2024) and RE1 Architecture (Revit 2025, `Drshelden/IFC-ECS`). None is committed.
**Probe:** `probes/examples/probe_re631_wall_joins_bit12.rs`
**Result:** positive. On every wall of these files, bit 12 is set exactly when the wall has an end joined (its own `VWallDriver.m_controlJoinsSet` is not empty) or another wall is embedded in it (`WallEmbedWallGStep`, RE-335). A wall that another wall only meets along its length has it clear. RE-261's reading on one export's 8 walls, with that one addition, holds on 4,813 walls, read from each wall's own record. Nothing ships: no reader uses the word.

## 1. What the probe reads

- **The word:** as RE-630 reads it, behind the record's modification-history blocks, from each partition's leading record chain (RE-35).
- **The joins:** each `SWall` record's graph, read with `native_document::extract_graphs`.
  - The wall's `VWallDriver` holds `m_controlJoinsSet`, one entry per joined end. `m_index` is the wall's end. `m_JoinInfo.m_info` lists the elements at that join, the wall itself among them, with the end of each that meets it (`m_joinedEnd`).
  - An end code of 0 or 1 is an end. On RE1 Architecture, wall 415431's join lists wall 462510 with code 3: that is RE-261's wall whose only join is another wall's end meeting its middle (`ATPATH` in Revit's export).
- **What else is in the graph:** whether it holds a `WallEmbedWallGStep` (another wall is embedded in this one, and the step's `m_instId` names it, RE-335 §2), a `StructVWallUserData` (a structural wall) or a `HostPanelInfo` (a wall that is a curtain wall's panel), and the wall's `m_designOptionId`.

## 2. Bit 12 against the joins

Over the 26 pinned files, 4,805 walls:

| reading | true, set | true, clear | false, set | false, clear |
|---|---:|---:|---:|---:|
| an end joined | 4,551 | 0 | 3 | 251 |
| an end joined, or another wall embedded in it | 4,554 | 0 | 0 | 251 |

RE1 Architecture adds 8 walls: 5 set and joined, 3 clear and not, as in RE-261.

- **Exact on every file.** The 3 walls set with no end joined are on Snowdon Towers Architectural 2024, and each has another wall embedded in it.
- **No wall is missing.** The 4,805 are the `SWall` records that RE-360 counts on the same files. The probe prints how many it could not read (`unread`).
- **The same in every release:** `rac_basic` 59 set and 1 clear, `rac_advanced` 179 and 1, `rme_basic` and `rme_advanced` 151 and 15, `rst_basic` 9 and 0, in 2024, 2025, 2026 and 2027 alike. Core Interior: 1,188 and 21.

**An end join, not any join.** 65 walls are named by another wall's join with an end code other than 0 or 1, and have no join of their own: all 65 are clear. One each on `rac_basic` and `rac_advanced` in every release, seven on each `rme` save, one on Core Interior.

**The clear walls**, 251:

| kind | walls |
|---|---:|
| a curtain wall's panel (`HostPanelInfo`) | 23 |
| in a design option, not a panel | 19 |
| other | 209 |

On Snowdon Architectural 101 of 1,215 are clear, more than its panels and design options account for.

## 3. The wider local corpus

On the 103 2024 to 2027 saves of puzzbobb's local corpus (some of them saves of the pinned projects, the rest their own models and the Snowdon Towers 2025 models; not shareable), 7,034 walls:

| reading | true, set | true, clear | false, set | false, clear |
|---|---:|---:|---:|---:|
| an end joined | 6,367 | 0 | 59 | 608 |
| an end joined, or another wall embedded in it | 6,383 | 2 | 43 | 606 |
| the same, or structural | 6,424 | 2 | 2 | 606 |

- **An end joined always sets it** (6,367 of 6,367).
- **Structural walls:** 41 are set with no join and no wall embedded in them. All 41 are structural (`StructVWallUserData`), 40 on one model. No structural wall in any file is clear (on the pinned files, 160 of 160 are set). But every structural wall of the pinned files has a join, so the structural part of the reading is not shown on public files.
- **Four exceptions, on one 2025 model:** 2 walls that have another wall embedded in them and are clear, and 2 curtain walls set with no join, no wall embedded in them and no structural data. Whether another wall's step names those 2 was not looked at. Neither `m_noJoinAtEnd`, `m_bCutSomething` on the embedding step, nor the walls' design option separates them.

## 4. Not done

- Bit 12 on pipes, and on other classes than `SWall`.
- The four walls of §3, and whether "structural" is the field or stands for another one: the public files have no case.
- Revit 2023 and earlier, as RE-630.

## 5. Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2024 2027
for f in samples/*.rvt; do
  cargo run --profile ci -p rvt-probes --example probe_re631_wall_joins_bit12 -- "$f"
done
```

Each run prints `walls N`, a `claim` line per reading with its four counts and the first ten walls that break it, the set walls by what makes the reading true, the clear walls by kind, and the walls met only along their length. It prints counts, ElementIds and words, no coordinate.
