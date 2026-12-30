- **On Revit 2027 files, a stair of straight runs that Revit's exporter can't
  name has a `USERDEFINED` type (#2110).** That is a stair of two to four
  straight runs without exactly one landing fewer than runs, or of more than
  four. It was `NOTDEFINED`. On five Revit 2024 files the rule finds the six
  stairs that Revit's own exports leave unnamed, and none that they name. No
  Revit 2027 file with such a stair has been measured yet.
