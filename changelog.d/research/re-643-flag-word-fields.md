- **Six bits of the element record's flag word are tied to the element's own fields (RE-643) (#223).** Read behind
  each record's modification-history blocks, on the 25 pinned 2024 to 2027 Autodesk samples and Core Interior: bit 0
  is a curve driver, bit 5 an active symbol, bit 7 a wall sweep with no type or a symbol with a geometry table, bit 14
  a group not nested, bit 20 a beam and bit 21 a type with no partition surrogate. Bit 12 on a room means placed and not
  in a group type, and bit 4 is carried unchanged from 2024 to 2026 and cleared by 2027. Nothing reads the word yet.
