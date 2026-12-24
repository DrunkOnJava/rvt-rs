- **A storey has the GlobalId of an ordinary Revit export, whatever id its Level stores (RE-595) (#1984).** rvt-rs took
  a stored one first, as Revit does for an element. For a Level Revit's exporter makes the id anew, unless an
  environment variable says otherwise, as @WallanceLee showed with two files of Revit 2019. It only shows where
  someone set a Level's `IfcGUID` by hand.
