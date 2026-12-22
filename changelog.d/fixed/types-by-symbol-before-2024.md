- **On Revit 2015 to 2023 a family's type is split as Revit splits it (RE-545).** Its export
  writes one type object for each variant of a family's shape, a door's two sides among
  them, and one for each column or beam that something cuts. rvt-rs wrote one for all. On
  `rst_advanced`'s 2019 save all 905 typed elements now have the type object, and its
  GlobalId, that Revit 2024's export gives them, where 305 had. Which way a door opens is
  written on these files too.
