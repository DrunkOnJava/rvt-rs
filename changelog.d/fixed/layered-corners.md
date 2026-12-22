- **Each layer of two walls ends at their corner where Revit ends it (RE-521) (#1194).** Two
  walls with the same layers and height were right already. Now it's so where the layers or
  the heights differ: the layers pair up around the core, strongest first, and a wall that
  goes on above or below the other ends flat there. On the eight BIM4LCA buildings 134 more
  walls have Revit's body, 2,672 of 3,829, and none that had it loses it. The wall's record
  says `LayerJoinHeightSource` where its end differs by height. Measured on files of Revit 2024.
