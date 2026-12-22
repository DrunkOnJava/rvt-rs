- **A family's own IFC class is read (RE-536).** A family can hold "Export Type to IFC
  As" and its predefined type among its own parameters, which are stored apart from a
  type's other values, and rvt-rs didn't read them there. Its elements now take that class
  and predefined type, as in Revit's export.
