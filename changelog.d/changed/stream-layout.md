- **Breaking: the code that reads a stream's stored pages is written again
  (RE-518, #151).** Revit puts 353 bytes that are not data after every 64,896 of
  a long stream. The code that left them out, from August, was written with
  another project's analysis of ODA's loader at hand, which is not an accepted
  source. A separate AI agent has now worked the layout out from the stored bytes
  of 15 public files alone and written `rvt::stream_layout`, and `CLEANROOM.md`
  holds the correction. In 45 files, every
  long stream reads byte for byte as before. Gone from
  `rvt::compression` are the three page constants, `is_checksum_paged_stream`,
  `is_revit_paged_loader_candidate` and `strip_revit_page_checksums`. In their
  place are `stream_layout::{DATA_LEN, GAP_LEN, UNIT_LEN}`, `uses_chunked_layout`
  and `strip_layout_gaps`. `rvt-write` refuses a patch of more than 64,896 stored
  bytes, where it took up to 65,248.
