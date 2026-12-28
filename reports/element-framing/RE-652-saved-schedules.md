# RE-652: the schedules saved in a project

**Date:** 2026-12-27. **Status:** positive.

**Result:** a project holds every schedule twice: as its definition, and as the table that Revit last drew. rvt-rs works the rows out again from the definition and the elements, and writes a schedule only where they are the rows of Revit's own table. RESULTLINE

## 1. The record

A schedule is a `DBViewSchedule` record. It decodes whole on Revit 2015 to 2027. Two objects in it matter.

**`ScheduleSchema`, the definition:**

- `m_categoryId`, the category of its elements, and `m_bInstanceSchedule`, whether each element has a row;
- `m_pFields`, a `ScheduleField` for each column: its heading, the ElementId of its parameter (negative for a built-in one), where the value comes from, whether it is hidden or added up, and the unit it is shown in;
- `m_filterArr` and `m_sortFieldArr`, what the rows are filtered and sorted by, and which lines are drawn around a group;
- the lines at the end (`m_showGrandTotal`).

**Sheets.** A sheet is a `DBViewDrafting` record with a sheet number (`m_sheetNumber`), its name (`m_viewName`), who drew and who checked it, and a flag for the sheet lists (`m_bScheduled`). One that belongs to a definition that isn't placed (`m_unplacedOwnerId`) has no row. On the five Snowdon Towers files, that gives 48, 26, 17, 27 and 12 sheets, as many as the rows of their `Sheet Index`.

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
4. The rows that come out are those of the table: as many, of the same kinds, in the same order.
5. No saved text says something else: no name of a group, no count, no total and no value.

All values of a row come from its own element. A saved text fills a cell only where the element's value isn't read and no other element has the same sort values, so that the row can't be another one's.

## 4. Measured

CENSUS

## 5. Not covered

- Schedules of views, levels, grids and other elements that have no place in the model. Sheet lists are covered.
- Fields with a formula or a percentage, and those of a room or a space that an element is in. Their text is written where Revit saved it.
- The unit of a file from before Revit 2021, where no saved text shows it.

## 6. Reproduce

```bash
gh workflow run probe-binaries.yml --ref COMMIT -f probe=probe_re652_saved_schedules
probe_re652_saved_schedules 2025-racadvancedsampleproject.rvt schedules.xlsx
```
