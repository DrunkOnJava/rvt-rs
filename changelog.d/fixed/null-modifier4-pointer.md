- **Revit 2015 to 2017 `VarSketch` records decode (#2618).** The native graph
  decoder refused every record holding `VarParam::m_pSubst` (`0e 04 00 00`),
  1,125 `VarSketch` records of the 12 Autodesk sample projects of 2015 to
  2017. All 31,705 instances are null tokens, which the owning and the
  external pointer layouts write alike (RE-323 §5), so a null token now reads
  as a null pointer and a token that is not 0 is still refused. Complete
  records of those projects go from 198,852 to 199,977 of 199,983; the 6 left
  are `ARasterImage` records over the size budget. The committed Revit 2013
  family fixture decodes 2,858 of 2,858 records, where it decoded 2,842.
  `FieldType` keeps the field `Unknown`, since the bytes still choose no
  layout.
