- **Derived MEP system properties keep a property set for every non-electrical
  domain a product belongs to** (RE-538, RE-530). A product on both a duct or
  pipe system and another mapped non-electrical system now gets each domain's
  set (`Mechanical`, `Plumbing`, `Fire Protection`), while `Electrical -
  Circuiting` is written only for products with no mapped non-electrical
  domain. On the RME basic sample this changes the counted `Electrical -
  Circuiting` products from 940 to 896; `revit_property_sets_systems` reports
  the suppressed electrical sets and counts a classification in
  `products_by_set_classification` only when a system of that classification
  contributes a property.
