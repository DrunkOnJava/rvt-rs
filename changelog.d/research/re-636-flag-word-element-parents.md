- **Bit 12 of the element record's flag word is the record's own `m_hasNonDetermRegenChildren` (RE-636) (#223).** That
  field is the last byte of `ElementParents`, which runs into what was read as the record's trailer. The two agree on
  all 1,079,017 records read of 60 pinned files, Revit 2015 to 2027, whatever the class. Where bit 13 is set, every parent
  list but `m_deletion` is empty, with no exception; the reverse does not hold. Nothing reads the word yet.
