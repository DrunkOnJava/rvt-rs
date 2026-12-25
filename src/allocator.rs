//! The allocator of the CLIs, where they're built with `fast-alloc`.
//!
//! The Linux and the Windows ones of a release are. Those for Linux are static builds on
//! musl, whose own allocator lets one thread at a time in: with mimalloc the BIM4LCA
//! housing's file of 100 MB is exported in 11 s where it took 15 to 18. On Windows it saves
//! a sixth to a quarter, and on glibc a tenth to a fifth. On macOS it saves a twentieth and
//! takes more memory, so the builds there keep the system's. A CLI includes this file by its
//! path, since a library mustn't choose the allocator of the program that uses it.

#[cfg(feature = "fast-alloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
