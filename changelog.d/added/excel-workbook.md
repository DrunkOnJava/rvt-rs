- **The model as an Excel workbook.** The browser viewer has a button for it, made
  in the tab, `rvt-schedule model.rvt -o model.xlsx` writes it, and Python has
  `RevitFile.workbook_xlsx()`. An overview comes first, then a sheet for each kind
  of element with every element's quantities and the parameters saved on it and on
  its type, in feet or in metres as the project shows them. A value that was not
  read is an empty cell.
