- **A file that wasn't copied whole is never read as if it were.** A `.rvt` or
  `.rfa` whose end is missing, such as a half-finished download, can now open, and
  a stream that runs out of the file is reported (`stream_cut_short`,
  `Error::StreamCutShort`) with how many of its bytes are there. `rvt-ifc`,
  `rvt-gltf` and `rvt-dump` then exit with status 3 and say to copy the file again,
  `--allow-partial` writes what could be read, and the viewer says the file is
  incomplete. This comes with cfb 0.17, which opens such files where 0.16 refused
  them. Each family sample, cut at eleven lengths, is a test.
