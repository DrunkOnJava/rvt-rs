- **More floors, landings, stair flights and bodies of several solids have their volume (RE-603) (#2213) (#1208).** An
  element that's drawn from a closed mesh of flat faces has Revit's `NetVolume`. That holds now where several solids
  touch along an edge, which @WallanceLee worked out, and for slabs and stair flights as well. A landing whose
  underside follows its flights has it, too, and one that's a single tread. On six files that's 114 more volumes, and
  all of them are Revit's.
