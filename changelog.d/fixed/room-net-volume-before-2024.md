- **Rooms on older Revit saves have their `Qto_SpaceBaseQuantities.NetVolume` (#1158).** Revit 2024 and
  later gave the prism rooms the area times the height of their stored solid, and the others the volume of
  the closed mesh it saved; both rules were gated to 2024 and later, or to 2023 and later. On Autodesk's
  `rac_basic` save of each release 2016 to 2023 all 14 rooms now have the value, each equal to the 2024
  save's, and 2023 gains it on five rooms that lacked it. The rooms keep their outlines and bodies, which
  still come from the stored solid; the 2024 to 2027 exports do not change.
