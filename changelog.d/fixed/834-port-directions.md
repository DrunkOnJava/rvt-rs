- **A port flows the way Revit's export says (RE-533, #834).** Every Exhaust Air port was
  `SOURCEANDSINK`, and a duct's end took its fitting's direction where the duct had none.
  Now the element Revit exports first decides, and a port has no direction only where no
  air flows through it. On four MEP files 96 of 31,684 duct and pipe ports have another
  direction than Revit's, down from 1,608.
