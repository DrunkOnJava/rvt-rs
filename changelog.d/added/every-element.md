- **Every element saved in a file, by its class and `UniqueId` (#2468).** `rvt-elements --all`,
  `elements::saved_elements_lossy` and `_strict` and Python's `saved_elements()` list all of them on Revit 2015 to 2027,
  also those that become nothing in an export: curtain grid lines, top rails, groups, views and types, each with its
  level, phases, owner and design option where it has them. It's the list to match a file with another program's by. On
  49 files it has each of the 1,024,934 elements they declare, and an element it can't read is counted in a warning.
- **`rvt-elements --large-model` (#2468).** It raises the limits a file is opened with, as `rvt-ifc --large-model` does.
