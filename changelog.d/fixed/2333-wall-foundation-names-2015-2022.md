- **A wall foundation on a Revit 2015 to 2022 save is named from its native
  record too (#2333).** The native type reader reads every native release for
  wall foundations alone; Levels keep 2023 to 2027. On `rst_basic`'s 2016 to
  2022 saves the 4 wall foundations' name, type and `Reference` equal Revit
  24.3's export of the project's 2024 save by Tag. On the held-out project
  saved in Revit 2021 all 11 take Revit's type and `Reference`, and their
  family is Revit's localized name there, as for every system family in a file
  saved in a locale other than `ENU` and `PTB`.
