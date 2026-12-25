- **Walls that their type writes as another class are drawn as walls (RE-608).** Thin walls that line others are often
  written as `IfcCovering`. Their openings weren't cut, and they had no `Axis`. Now they follow every rule that a wall does,
  as in Revit's exports, and their openings have their quantities.
- **A rectangular hole in a wall's edited profile has its `Height` and `Width`, as in Revit's exports, and no `Area`
  (RE-608).** One of any other shape keeps its `Area`.
