- **Revit 2015 to 2023 elements carry their `RevitClass` (#2430).** The
  32-bit path returned before the class was attached, so `RevitClass` was
  absent on every old save. On Autodesk's 2019 sample it is written 470 times
  (0 before); a 2019 model reaches 15,069 elements (0 before). Rooms contain
  no element on these releases: measured on the 2019 model against Revit's
  own IFC4 export, `IFCFURNITURE` and `IFCBUILDINGELEMENTPROXY` each put
  elements in another room (311 and 2, against 798 and 239 in the same room),
  and a wrong room counts for more than a missing one. From 2024 the class
  permits the location rule and the plan-box rule, as before.
