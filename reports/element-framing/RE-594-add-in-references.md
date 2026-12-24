# RE-594: every ElementId that an add-in stored is read as Revit's API gives it

**Date:** 2026-12-24
**Issues:** #1197 (outputs only Revit can make); follows RE-527 (add-in data before Revit 2021)
**Files:** `research/es-remap/golden`, two runs of this project's oracle by @WallanceLee in Revit 2019 and Revit 2020 (Apache-2.0, #2498): a seed and ten files made from it by one change each, and beside each file what Revit's API reads back from it
**Reader:** `native_document` (`rvt::research`), unchanged
**Status:** positive, on two releases that save such data in its older form. `tests/addin_references.rs` holds rvt-rs to all of it. The default export writes none of it, as before

## 1. What the files hold

A Revit add-in can store its own data on an element (extensible storage), and that data can name other elements by ElementId. The oracle stores one entity on a wall and one on an element that only holds data. Each names elements in every way there is: in a field, in a list, as the key of a map, as the value of a map, and in an entity within the entity. A text stands beside them as a control.

Then each file changes one thing: a plain save, one after a regeneration, a compact one, an id set to another element or to none, a copy of the wall with or without the element it names, within the project and into another.

## 2. Measured

| | files | elements | ids that name an element | ids that name none | texts |
|---|---:|---:|---:|---:|---:|
| Revit 2019 | 11 | 22 | 153 of 153 | 17 of 17 | 22 of 22 |
| Revit 2020 | 11 | 22 | 153 of 153 | 17 of 17 | 22 of 22 |

rvt-rs reads each as the API does, at the same place in the entity, and nothing that the API hasn't. That holds for the maps as well, which lose an entry where its key would be none.

The truth also shows what Revit does with such ids. A copy of the wall without the elements it names has none of the ids any more, even within the same project, and its maps lose the entries that had them as keys. Where one of the elements is copied along, the ids name that copy.

## 3. What stays open

- Revit 2021 and later save a field's spec where these save a unit type (RE-527). No run on those releases exists yet.
- The runs' files are small. What an add-in stores in a real project was read on one contributor's project only (RE-527, section 4).
- Remapping such ids is research and nothing more. This says that they're read.

## Reproduce

```bash
cargo test --profile ci --test integration addin_references
```
