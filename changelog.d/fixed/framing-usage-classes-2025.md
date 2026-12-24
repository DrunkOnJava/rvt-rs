- **Joists and purlins on Revit 2025 and 2027 saves are written as on 2026 saves (RE-507 §8).** Framing of
  structural usage 4 is an `IfcBeam` `JOIST` and of usage 5 an `IfcMember` `PURLIN` on a 2025, 2026 or 2027 save,
  where only a 2026 save had them. Revit 25.4's own export of Snowdon Towers Structural's 2025 save writes its 602 and
  its 25 so, by Tag; rvt-rs now has Revit's class, `PredefinedType` and type on all 942 of its framing elements, where it
  had 315. On a 2027 save the type takes the `PredefinedType`, as for every member. Revit 2027's own exports of three of
  Autodesk's 2027 samples have the same classes on all their joists and purlins.
