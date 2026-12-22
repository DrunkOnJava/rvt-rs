- **On Revit 2015 to 2023 a family's type is split as Revit splits it (RE-545).** Its export
  writes one type object for each variant of a family's shape, a door's two sides among
  them, and one for each column or beam that something cuts. rvt-rs wrote one for all. A
  Revit 2018 project has 353 type objects now, as in Revit 2018's own export, where it
  had 107. Which way a door opens is written on these files too.
