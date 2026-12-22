- **Revit 2015 to 2023 elements carry their `RevitClass` (#2430).** The
  32-bit path returned before the class was attached, so `RevitClass` was
  absent on every old save. On Autodesk's 2019 and 2023 `rac_basic` samples it
  is written 470 times (0 before); a 2019 model reaches 15,069 elements (0
  before).
