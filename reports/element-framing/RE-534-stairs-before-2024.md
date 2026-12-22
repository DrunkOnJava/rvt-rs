# RE-534: before Revit 2024 a stair holds its runs, landings, supports and railings

**Date:** 2026-12-22
**Issues:** #2395 (WallanceLee's report: runs, landings and railings without a Level); follows RE-39 and RE-390 (a stair's parts and railings from 2024 on), RE-60 (a railing's Level), RE-65 (their names)
**Artefacts:** Autodesk's sample projects saved by Revit 2015 to 2023, as `research/autodesk-sample-projects.tsv` pins them, each held to the same project's 2024 save
**Probe:** `probes/examples/probe_re534_old_stairs.rs`
**Status:** RESULTSTATUS

## 1. What was wrong

On a file of Revit 2015 to 2023 rvt-rs wrote a stair and each of its runs, landings, supports and railings as elements of their own. Three things followed:

- **No whole.** On `rac_advanced`'s 2023 save its 5 stairs, 10 runs, 5 landings, 36 stringers and 13 stair railings were 69 elements standing on storeys. On its 2024 save they are 5 stairs with their parts.
- **A body twice.** A stair with parts has no body of its own in Revit's export. Without its parts it kept its record's box, over theirs.
- **A wrong storey, or none.** A landing took the storey its own top is on, and a stair's railing none at all. On WallanceLee's Revit 2019 project 81 runs, 31 landings and 74 railings had no Level, and 148 landings another than Revit's.

They were also named `StairsStringer-357445` and `Railing-354466`, without a type.

## 2. What the records name

All of it is in the parts' own native records, by member name, the same on 2015, 2019 and 2023:

| part | its stair | its type |
|---|---|---|
| run (`StairsRun`) | `m_stairsId` | the one run type its element record's list names |
| landing (`StairsLanding`) | `m_stairsId` | the one landing type its element record's list names |
| support (`StairsSupport`) | `StairsElementMembership.m_groupId` | `m_typeId` |
| railing (`BaseRailing`) | `m_stairsId` | `m_stairsRailingAttrId` |
| stair (`StairsElement`) | | `m_typeId`, whose `m_constructionMethod` says Assembled, Cast-In-Place or Precast |

## 3. The rule

That of 2024 and later:

- a run, landing or support goes under the stair it names, where that stair is exported;
- a railing goes under it too where the stair has parts, unless its record also names one component of it (`m_stairsComponentId`);
- a railing whose record names no Level has its stair's;
- names and types are given as in RE-65.

A stair drawn by a sketch, the only kind before Revit 2013 (`Stairs`), has no parts. Its railings stand beside it, on its Level.

## 4. What it gives

RESULT
