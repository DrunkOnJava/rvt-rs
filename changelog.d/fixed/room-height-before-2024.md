- **Rooms on Revit 2016 to 2023 saves have their `Qto_SpaceBaseQuantities.Height` (#1158).** The value
  came from the stored solid's `RoomElem.m_height` on Revit 2024 and later alone, and the old 32-bit
  element-record path never read it. On Autodesk's `rac_basic` save of each release 2016 to 2023 all 14
  rooms now have it, each equal to the 2024 save's value; the 2024 to 2027 exports do not change.
