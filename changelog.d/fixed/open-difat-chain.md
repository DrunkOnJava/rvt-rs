- **A file whose DIFAT chain has no end mark opens.** The DIFAT lists where a
  file over about 7 MB, in 512-byte sectors, keeps its allocation table. When
  its last sector held leftover values in place of the end mark and named a next
  sector past the end of the file, rvt-rs refused the whole file. The header says
  how many sectors the list and the table have. Where the list has all of them,
  it is now ended there, and the file reads as it would with its end mark.
