# Native Blood routes · Compiler and source tracking

This is an intermediate milestone in an unofficial fork. An application cannot enable Blood handlers yet. The [Go baseline](Phase-1.md) was verified before any framework edits.

## Compiler boundary

[Commit ff7e462](https://github.com/liberty-lurker/next-blood/commit/ff7e4624b57f3fc099d5c0a0cf497e6a922c1ecb) introduces the Rust crate `turbopack-blood` in the existing Cargo workspace. Cargo.lock adds one local package and uses existing dependency versions. There is no connection from the default Next.js build to the compiler yet.

The caller requests a compiler explicitly or searches PATH on demand. The adapter checks the Blood 0.0.22 version and store vintage, passes an allowlist of environment variables for the host linker and caches, prohibits downloading packages during builds and selects the local toolchain. The version banner checks compatibility. Archive checksums in CI separately verify the release.

Each generation has a separate temporary directory and writable compiler store. File staging rejects traversal, duplicate writes and supplied compiler stores. The adapter reads public functions from the compiler's JSON map, filtered to the requested file. It runs a type check and a frozen build with a fresh output destination. The request for compilation can be cancelled before spawning or while running. A Unix process group or Windows process tree owns the compiler and linker.

The [first Ubuntu run](https://github.com/liberty-lurker/next-blood/actions/runs/51864566570) and the Windows rerun passed five unit tests and three real integration tests. Initial Windows failures identified invalid punctuation in a new test fixture and missing SDK discovery variables in the compiler environment. Both were corrected before publication. Two simultaneous builds from different helper inputs produced runnable dev and release executables with the expected distinct exit codes.

## Source tracking

[Commit f662e5b](https://github.com/liberty-lurker/next-blood/commit/f662e5b06205acc37c28db32a12d40da65c36947) tracks a dedicated source tree through Turbo Tasks. Directory reads include additions and removals. The snapshot contains Blood sources, manifests and package locks. It excludes private stores, Git metadata and node_modules. It rejects links and special files encountered in the selected tree. Application sources and generated entrypoints stay separate until private staging.

The adapter checks current filenames and bytes against the captured generation before staging, after analysis, and before and after compilation. The caller must discard a stale result, wait for the filesystem events and obtain a fresh source set. The outer build graph still owns retries and the final publication check. An initial Windows test used a short temporary path. Resolving the filesystem root to its canonical path fixed the test harness.

The tracking test uses the real polling watcher. It adds a sibling, changes an entrypoint, refuses a stale build, waits for a new generation and compiles successfully. It also detects a same-length edit and deletion, ignores unrelated text content and verifies the test application never acquired a generated entrypoint or compiler store.

## Verification

All nine tests passed on [Ubuntu 24.04](https://github.com/liberty-lurker/next-blood/actions/runs/51865285513/job/160349455643) and Windows x64. The crate's Clippy checks with warnings denied and the workspace Rust formatting check passed on both. On Windows, a post-change run also passed nine Go library tests and two persistent tests, with the upstream subprocess helper ignored. This is a narrower check than the clean Ubuntu baseline.

The [separate HTTP test](https://github.com/liberty-lurker/next-blood/blob/7c060b3466cdb3f226fb99001ac59f1d8013920d/blood-probes/locked_http.rs) stages the locked package using the new Rust adapter and builds a release program. The test drops the project, writes the bytes to a different directory and launches the test client with PATH and Blood store variables removed. The Windows client initially failed to resolve the extended-length directory path. Passing its ordinary absolute path fixed the client. The rerun passed including the disconnect observation. This uses the frozen probe package directly, without the Next.js router.

The [Ubuntu rerun](https://github.com/liberty-lurker/next-blood/actions/runs/51865866438/job/160351340839) passed all nine crate tests, formatting, Clippy and this additional release HTTP integration test. The real adapter produced a relocated executable that handled the query, eight concurrent binary uploads, repeated cookies, early response data, disconnect and clean shutdown. The raw probe still returned 405 for OPTIONS. The workflow and frozen fixture client remain on separate CI and handoff branches. No additional dependencies or test clients are installed in Next.js.

## Reproduction

Use the pinned tools and archive checksums in the [handoff](https://github.com/liberty-lurker/next-blood/blob/05b618214f505d5f7502e8ae2b05248c9ae7fdbe/HANDOFF.md). Run from the experiment branch. Add the compiler to PATH for these tests only. The following commands use the extracted Linux compiler directory from the handoff.

```bash
export PATH="$LAB/compiler:$PATH"
export BLOOD_STD_STORE="$LAB/compiler/std-store"
blood -V
cargo test --locked -p turbopack-blood --no-fail-fast
cargo clippy --locked -p turbopack-blood --all-targets -- -D warnings -A deprecated
cargo fmt --all -- --check
```

## Limitations and next steps

Unlike Go, Blood uses a private staging tree so an external compiler never needs to write its store into application sources. The current scope is a dedicated package or workspace subtree. The external cache is expected to be prepared separately. The adapter does not yet track changes in external package cache contents, compiler binaries, the installed standard store or build flags for persistent cache reuse. Persistent output reuse is intentionally absent.

Before exposing a public flag, complete external input tracking and publication checks, implement App Router admission and conflicts, generate typed Blood dispatch with sanitized requests, and verify supervised HTTP execution. Production still requires shared packaging, tracing, relocation and adapter tests. The isolated HTTP probes in Phase 1 do not constitute a Next.js end-to-end test. The final milestone must rerun the original Go and mixed-language controls against the modified framework.
