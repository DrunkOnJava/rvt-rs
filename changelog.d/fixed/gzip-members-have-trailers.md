- **The format documentation no longer says that Revit leaves out gzip's closing
  checksum and length (RE-518).** Every member has them. A general gzip reader
  fails on Revit's streams because a long one is stored in pages, with bytes
  between its data, and because more bytes follow the last member.
