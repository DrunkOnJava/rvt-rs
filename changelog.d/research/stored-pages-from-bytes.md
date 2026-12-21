- **The size of a stored page is derived from file bytes alone (RE-518).** Of
  5.7 million places and lengths tried in each of two public files, only one
  gives the stream's own CRC32 and length: 353 bytes after every 64,896, the
  layout @STE1200 reported in Discussion #112 and rvt-rs has read since August.
  A code comment and four notes had cited another project's analysis of ODA's
  loader as support for it, which is not an accepted source. They no longer do,
  and `CLEANROOM.md` holds the correction. Nothing rvt-rs writes changes.
