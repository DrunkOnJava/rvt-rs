- **An upright wall is no longer read as a leaning one (RE-566) (#1194) (#408).** The bytes that say how a wall stands
  are found by the ones before them, and those can occur twice. Ten walls of the BIM4LCA housing were read at the wrong
  place, so they had no centreline and the joints that list them weren't read. A wall's own record says it now. All ten
  have Revit's body, and with the walls that meet them ten more different walls do. No wall that had it loses it.
