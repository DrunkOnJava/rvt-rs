- **Bits 1, 6 and 15 of the flag word nest, and each is read per class (RE-633) (#223).** On the 25 pinned 2024 to
  2027 Autodesk samples and Core Interior, 536,461 records, bit 15 is set only with bit 6 and bit 6 only with bit 1.
  A group has bit 1 exactly when every member has it (635 of 635). Otherwise bit 1 is an inactive or non-model type, an
  unloaded link, or an element owned by a view or a sketch; bit 6 a line owned by a view, in a sketch or an area
  boundary, a detail group, a view-owned instance or import, a room that is not a load area; bit 15 that less
  view-owned instances, areas and zones. Nothing reads the word yet.
