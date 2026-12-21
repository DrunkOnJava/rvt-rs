- **How streams are stored in pages is derived from file bytes alone
  (RE-518).** Of 5.7 million places and lengths tried in each of two public
  files, only one gives the stream's own CRC32 and length: 353 bytes after every
  64,896, the layout @STE1200 reported in Discussion #112. The same checksums, in
  26 files, say which streams have it and that a last, shorter page has no such
  tail. The commit that added the rule in August had cited another project's
  analysis of ODA's loader for all three, which is not an accepted source. The
  citations are gone, the code that picks the streams is rewritten from the
  report, and `CLEANROOM.md` holds the correction. Nothing rvt-rs writes changes.
