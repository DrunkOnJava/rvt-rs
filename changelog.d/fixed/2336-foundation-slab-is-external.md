- **A foundation slab on a Revit 2015 to 2023 save writes
  `Pset_SlabCommon.IsExternal`, as from 2024 (#2336).** A family instance of
  the Structural Foundations category takes the calculated value, false where
  no parameter says otherwise; a wall foundation, which Revit's exports leave
  without one, doesn't. On the held-out project whose export is Revit 2023's
  own, its 4 foundation slabs equal Revit's; on `rst_advanced`'s 2019 save all
  294 equal Revit 24.3's and 26.5's exports of it by Tag.
