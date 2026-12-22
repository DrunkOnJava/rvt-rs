# RE-534: before Revit 2024 a stair holds its runs, landings, supports and railings

**Date:** 2026-12-22
**Issues:** #2395 (WallanceLee's report: runs, landings and railings without a Level); follows RE-39 and RE-390 (a stair's parts and railings from 2024 on), RE-60 (a railing's Level), RE-65 (their names)
**Artefacts:** Autodesk's sample projects saved by Revit 2015 to 2023, as `research/autodesk-sample-projects.tsv` pins them, each held to the same project's 2024 save
**Probe:** `probes/examples/probe_re534_old_stairs.rs`
**Status:** positive. On every save from 2015 to 2023 each stair part stands in the stair it has on the 2024 save, with its name and type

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
- a run, landing or support is on its stair's storey in the model as well (`StoreyBindSource` `aggregate_whole`), not on the one its base or top is at;
- any other element whose element record lists no Level is on the one its own record names, and a beam is on that one whatever the list says (RE-369);
- names and types are given as in RE-65, with one gap closed for every release: a support hung on a landing takes its stair from the landing, where only a run's was read. On `rac_advanced` those are 16 of 36 stringers, which Revit 2025 to 2027 saves left as `StairsStringer-354444` too;
- the words `Stair`, `Run`, `Landing` and `Stringer`, and the family `Assembled Stair`, are an English Revit's. The file doesn't hold them, so a Revit in another language writes its own (RE-491).

A stair drawn by a sketch, the only kind before Revit 2013 (`Stairs`), has no parts. Its railings stand beside it, on its Level.

A building pad's type was missing on the same saves, and is in its record too (`BuildingPad.m_buildingPadTypeId`): 1 pad on `rac_advanced` and 2 on `rac_basic`, `Pad:Pad 1` and `Pad:Pad 2`.

## 4. What it gives

Every stair, flight, landing, slab, railing, stringer and mullion of an older save that the same project's 2024 save also holds, and how many agree with it, before and after:

| save | compared | in the same whole | same name and type | on the same storey |
|---|---:|---:|---:|---:|
| `rac_advanced` 2023 | 3,371 | 3,298, then 3,362 | 3,292, then 3,371 | 3,298, then 3,362 |
| `rac_basic` 2015 and 2019 | 193 | 186, then 193 | 174, then 193 | 186, then 193 |
| `rst_basic` 2019 | 41 | 38, then 41 | 37, then 41 | 38, then 41 |

What is left on `rac_advanced` is no part of a stair: 9 mullions of one curtain wall that aren't under it on the 2023 save.

On five held-out projects of Revit 2018 to 2022 the elements on no storey go from 111 to 27. On four of them the type name of 60 stairs, flights, railings and landings (`Reference`) equals Revit's where it was missing; the fifth's export holds no stair. One project has 23 more elements on another storey than Revit's: the flights, stringers and railings of two stairs that were on it already. They had no storey before.

## 5. The same from the element records' lists (#2414)

WallanceLee read the same stair, and the Levels of hosted elements, from the reference list in each part's element record. On their Revit 2019 project, 15,068 elements held to Revit's own export, that alone takes the elements on Revit's Level from 10,414 to 10,748 and those on another from 200 to 52.

A part's own native record comes first here, and the list is read for a part whose own can't be. On four of Autodesk's older samples nothing is left for it to add. On a held-out project it gives 2 railings the storey Revit's export has them on, where they had none.

The full measurements of both ([this](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50999479655) with six other changes, and [the list](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51010894527) with two more) have no more property values that differ from Revit's than before, 33, and pass the gates between saves of one project. So does [a third](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51022992094), with the storeys of a stair's parts.
