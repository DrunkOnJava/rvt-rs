- **A workshared local save whose own save table ends with one empty row more
  than the central model's is read (#421).** Every native reader refused such
  a file, so its bodies stayed boxes. One pair in the table's episode map, from
  the newest save to an earlier one, no longer refuses it either. On two
  Revit 2017 local saves, all 939 and 406 candidate bodies are drawn from
  their saved graphics, from none. Any other difference between the two
  tables, and any other map on a table of several rows, is still refused.
