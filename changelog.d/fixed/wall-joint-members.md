- **Two more causes of wrong wall ends are gone (RE-567, RE-568) (#1194) (#408).** Where a wall stops at the side of
  another, a layer outside its core no longer runs into the other wall's core. And where two walls make a corner, a
  third that only happens to end at the same point no longer keeps both from being read. 38 more walls of the BIM4LCA
  timber office and 31 more on three projects have Revit's body. No wall that had it loses it.
- **A wall that a floor cuts whole at its end has its `Height` again (RE-565).** Its body was right, but it was marked as
  stepped, and a stepped wall gets no height.
