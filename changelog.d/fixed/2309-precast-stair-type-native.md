- **Stairs of a Precast Stair type that the type's record doesn't name are
  typed (#2309, RE-65 §9).** On `rac_basic`, two stairs of type 141749 had no
  type object and a name of `Stair-<id>` on every save from 2024 to 2027: on
  2024 the type's record holds its name where the read expects parameter
  entries, and on 2025 to 2027 the native read named only constructions 0 and
  1. The native read now names construction 2 `Precast Stair`, as Revit's
  export names the BIM4LCA housing's type 462868, and on 2024 a stair type the
  record read leaves out takes its family and name from its native record,
  which gives the same as the record read on every type both read.
