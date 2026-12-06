- **A family file's types and their parameter values are read from its own
  records (#1189, RE-508).** The family's own `Family` record holds a
  `FamilyTypeTable` with each type's name and parameter slots; rvt-rs reads
  it, names each value by the family's definitions and gives a length its SI
  value, and `rvt-info` lists the types as `family_type_records` beside the
  `PartAtom` text (`rvt::elements::parameters::family_types_lossy` in the
  library). On Autodesk's sample family of every release 2016 to 2027 and,
  local only, 11 more families and templates of 2015, 2020 and 2025, all 59
  types PartAtom lists are read and all 279 values compared equal it.
  Built-in slots are not read.
