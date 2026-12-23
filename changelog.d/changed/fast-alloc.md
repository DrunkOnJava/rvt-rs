- **On Linux the CLIs and the MCP server are faster, and on Alpine the Python wheels.**
  The ones a release ships, in the archives and the container image, use mimalloc for
  their memory in place of the system's allocator. On arm64 the archive exports the BIM4LCA housing (100 MB) in 11 s where it
  took 15 to 18, the timber office in 22 to 25 where it took 27 to 32, and Core Interior
  in 3.1 where it took 3.8, with 1 to 17 % more memory. The musl wheel converts the
  housing in 12 to 16 s where it took 16 to 23, with 6 to 8 % more memory, and Core
  Interior as fast as before, with 37 to 55 % more. x86-64 isn't timed. The glibc wheels
  and macOS stay as they were: there it saved about a tenth and a twentieth of the
  housing's time, nothing certain on Core Interior, and took more memory. Windows isn't
  measured. A build of your own stays as it was too, and needs no C compiler: `cargo
  install rvt --features fast-alloc` turns it on.
