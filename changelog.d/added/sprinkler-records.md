- **Sprinklers are read from their element records** (`OST_Sprinklers`)
  and written as `IfcFireSuppressionTerminal`, with the same RE-21 instance
  rule as the other MEP family categories. On `rme_basic` and `rme_advanced`
  (2015 to 2027) six sprinklers are exported that were missing before; on
  `rme_basic` 2024 all six match Revit 2024's own export in class, Tag and
  body. Contributed by oguzhanakk.
