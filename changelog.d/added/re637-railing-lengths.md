- **Every railing gets its `Length` (RE-637) (#1016).** `Qto_RailingBaseQuantities.Length` is read from
  the railing's own symbol, on Revit 2015 to 2027. Before, only a stair railing with one straight
  path had it, on 2024 to 2027. It equals Revit's on all 96 railings of the nine models compared.
