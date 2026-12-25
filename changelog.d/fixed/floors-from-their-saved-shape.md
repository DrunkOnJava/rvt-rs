- **Floors and ceilings are drawn as Revit saved them where their sketch isn't their shape (RE-609).** A floor that slopes
  no longer fills its whole box, and a deck that goes on past its sketch ends where Revit's does. Their area and volumes
  are that shape's.
- **A floor whose sketch isn't read no longer has the area of its box (RE-609).** On files from before Revit 2024 that
  could be twice too much. It has the area of its saved shape now, or none where that shape can't say.
