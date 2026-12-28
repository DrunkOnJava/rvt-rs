# RE-652: the schedules saved in a project

**Date:** 2026-12-27. **Status:** positive.

**Result:** a project holds the definition of every schedule, and on most the table that Revit last drew as well. rvt-rs works the rows out again from the definition and the elements, and writes a schedule only where they are the rows of Revit's own table. On the 13 projects measured here (Autodesk's sample projects, Core Interior and RE1), that is 35 of 92 schedules. 16 of them were held against 445 texts that Revit saved, and each matches (a schedule whose text disagrees isn't written). The other 19 rest on the number and the kinds of their rows.

## 1. The record

A schedule is a `DBViewSchedule` record. It decodes whole on Revit 2015 to 2027. Two objects in it matter.

**`ScheduleSchema`, the definition:**

- `m_categoryId`, the category of its elements, and `m_bInstanceSchedule`, whether each element has a row;
- `m_pFields`, a `ScheduleField` for each column: its heading, the ElementId of its parameter (negative for a built-in one), where the value comes from, whether it is hidden or added up, and the unit it is shown in;
- `m_filterArr` and `m_sortFieldArr`, what the rows are filtered and sorted by, and which lines are drawn around a group;
- the lines at the end (`m_showGrandTotal`).

**Sheets.** A sheet is a `DBViewDrafting` record with a sheet number (`m_sheetNumber`), its name (`m_viewName`), who drew and who checked it, and a flag for the sheet lists (`m_bScheduled`). One that belongs to a definition that isn't placed (`m_unplacedOwnerId`) has no row. On the five Snowdon Towers files, that gives 48, 26, 17, 27 and 12 sheets, as many as the rows of their `Sheet Index`. The number and the name of the sheet that a view is on are saved as text in two view lists: all 127 pairs are among these sheets. Who drew and who checked a sheet has no such text and is as the record has it.

The view's phase and phase filter are among its own parameters (-1012102, -1012103). What a phase filter shows is `PhaseFilterElem.m_phaseStatusPresentation`, seven numbers in the order of `ElementOnPhaseStatus`.

**`ScheduleData`, the table:** two `ScheduleSectionData`, the title and the body, each with its rows and their cells. `TableCellData.m_cellType` says what a cell is:

| type | what it is | text |
|---:|---|---|
| 0 | text of the table: a heading, the name of a group, a total | saved |
| 2 | a parameter that can be edited | not saved |
| 3 | nothing | |
| 6 | a value that can't be edited: a count, an area, a type's width in a curtain wall | saved |

So the saved table alone isn't enough, since Revit reads the editable cells from their elements each time. But it says how many rows there are, of what kind and in which order, and it has thousands of values to check against.

## 2. What the codes mean

Read off the saved tables, and in the order of the enumerations of Revit's public API:

- **Lines of a group** (`m_groupingFlags`): 2 a header, 4 a footer, 16 a blank line between groups, 32 the group's name in the footer, 64 its count.
- **Filters** (`m_filterType`, `ScheduleFilterType`): 2 equals, 3 doesn't equal, 4 to 7 the four comparisons, 8 and 9 contains or not, 10 and 11 begins or not, 12 and 13 ends or not, 16 has a value.
- **Order.** Levels go by their elevation: Snowdon Towers' tables run from `Parking` over `L1` and `L5` to `Green Roof Hardscape`. Texts go by their letters and the value of the numbers in them: `16K6`, `18LH04`, `W8x10`, `W14X30`. In plain order `W14X30` would come first.

## 3. The rule

A schedule is written where all of this holds, and named on the overview with the reason where it doesn't:

1. It is a plain list of the file's elements: no key schedule, no material takeoff, nothing of linked files, no schedule in it, and not limited to a sheet.
2. The elements of its category are read, and so is every field that it is filtered or sorted by. A value that isn't read is never taken for an empty one.
3. Revit saved a table with rows.
4. The rows that come out are as many as those of the table and of the same kinds, in the same order.
5. No saved text says something else: no name of a group, no count, no total and no value. On a schedule with a row for each element, a `Count` of `1` still rejects a mismatch, but isn't counted as an agreeing text.

Where a table has no text at all, as most sheet lists, it rests on the number and the kinds of its rows alone. The sheet says so.

**Elements added since.** Revit draws the table again only when someone opens the schedule. Three wall schedules of Snowdon Towers' architecture count 181 walls of one type where the file has 186. The five are the newest walls of the file, and all were made in one session, the 1,142nd of 1,148. The last session that made any of the other 181 is the 968th. So a table is accepted, too, where the rows agree without the newest elements, provided that these were made in other sessions than all the rest, and that every remaining row has a text that says the same. The sheet has all elements, and says how many aren't in the table. (`WV_Wall Schedule` is accepted this way; `WV_Wall Schedule (Top Constraint)` has a row per wall and no saved text other than `Count` = `1`, so it is left out.)

**What a value rests on.** All values of a row come from its own element. A built-in parameter is written only where its saved value is known to be the one that Revit shows, or where a text in the same column says the same: a wall's saved Top Offset isn't always the one shown (RE-515). An element without a saved level has one in Revit all the same, so that is a value not read. A saved text fills an unread cell only where the row's agreeing saved texts (excluding itemized `Count`) are unique in the whole table — never by row position alone.

**Alike.** Elements share a row only where their values are the same letter by letter. A text that was filled in once and emptied counts as another value than one never filled in: on Snowdon Towers, Revit's `WV_Room Schedule` table has 23 rows against 22 groups unless an emptied text counts apart (two rows for its storage rooms, which differ in nothing else).

## 4. Measured

Each project is counted once, by its newest save here. Snowdon Towers is local only.

| project | schedules | written | with texts to compare | texts compared | by their rows alone |
|---|---:|---:|---:|---:|---:|
| `rac_advanced` 2025 | 8 | 6 | 4 | 21 | 2 |
| `rac_basic` 2024 | 1 | 1 | 1 | 7 | 0 |
| `rme_advanced` 2025 | 7 | 2 | 1 | 87 | 1 |
| `rst_advanced` 2025 | 1 | 1 | 0 | 0 | 1 |
| Core Interior and RE1 (four files) | 5 | 0 | 0 | 0 | 0 |
| Snowdon Towers, architecture | 34 | 12 | 8 | 208 | 4 |
| Snowdon Towers, ventilation | 5 | 4 | 2 | 122 | 2 |
| Snowdon Towers, electrical | 13 | 4 | 0 | 0 | 4 |
| Snowdon Towers, structure | 12 | 3 | 0 | 0 | 3 |
| Snowdon Towers, plumbing | 6 | 2 | 0 | 0 | 2 |
| all | 92 | 35 | 16 | 445 | 19 |

The Planting Schedule of `rac_basic` is the same on its eleven saves from 2017 to 2027, and the six of `rac_advanced` come out on its 2017 and 2020 saves as on that of 2025.

**On held-out models** (counts only) there are 16 schedules on two files. Eight are written, by their rows alone. Five have no saved table, and three are material takeoffs. None came out with other rows than Revit's.

**Why the other 57 are left out:** the elements aren't read (18), a field that they're filtered or sorted by isn't read (18), Revit saved no table (8), other rows than Revit's (4), elements of linked files (3), only what is on the sheet (3), and a key schedule, a material takeoff and one of which no value is read (1 each).

Of the four with other rows, two are sheet lists that Revit probably drew when the project had fewer sheets (26 vs 18 and 12 vs 9 rows; their tables have no text, so nothing shows that the rest is right). One is `WV_Wall Schedule (Top Constraint)` (1,125 vs 1,120 rows), an itemized schedule whose only saved column is `Count` = `1`, so it doesn't qualify under the newest-elements rule. The fourth is `WV_Area Schedule (Rentable)`, where five Parking shaft areas (`E10`, `E20`, `S10`, `S20`, `S30`) sit after `E16`..`S36` in Revit's saved table while pure numbers with a trailing zero (`20`, `30`, `40`, `50`) sit before `21`..`51`, showing those shaft areas were renumbered after Revit last drew the table.

**What rests on Snowdon Towers alone:** sheets, elements added since, and texts that were emptied. No public file at hand has such a schedule with a saved table.

## 5. Not covered

- Schedules of views, levels, grids and other elements that have no place in the model. Sheet lists are covered.
- Fields with a formula or a percentage, and those of a room or a space that an element is in. Their text is written only where Revit saved it and the row's agreeing saved texts uniquely identify it in the whole table.
- The unit of a file from before Revit 2021, where no saved text shows it.

## 6. Reproduce

```bash
gh workflow run probe-binaries.yml --ref COMMIT -f probe=probe_re652_saved_schedules
probe_re652_saved_schedules 2025-racadvancedsampleproject.rvt schedules.xlsx
```
