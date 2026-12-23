- **`rvt-ifc --no-reinforcement` leaves the reinforcing bars out (#1829).** A structural model can have more bars than
  everything else together, and a clash check or a search for missing elements needs none of them. On Autodesk's
  `rst_basic` 2023, with 3,680 bars, the IFC goes from 13.8 to 3.1 MB. Nothing but the bars, their groups and their
  types goes, and the summary and the diagnostics say how many elements were left out. Off by default. In Rust it's
  `ExportOptions::with_no_reinforcement`. Asked for by @HWT-25.
