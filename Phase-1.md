# Native Blood routes · Phase 1

**Passed on Ubuntu 24.04.** The unmodified Go reference is established. This checkpoint covers the Go reference and standalone Blood experiments. It makes no claim about serving a Blood handler from Next.js.

## Source and boundaries

The [implementation branch](https://github.com/liberty-lurker/next-blood/tree/experiment/blood-routes) starts at [Next.js 96daeb14374d0ae98004e14974e508258635b5f2](https://github.com/vercel/next.js/commit/96daeb14374d0ae98004e14974e508258635b5f2). The [handoff](https://github.com/liberty-lurker/next-blood/blob/05b618214f505d5f7502e8ae2b05248c9ae7fdbe/HANDOFF.md) records the approved architecture, historical Windows results and reproduction commands. The GitHub–Codex fork is now the local origin. Upstream remains vercel/next.js. Two separate CI branches keep validation changes off the framework branch.

Go is the reference compiler for tests of existing features. It should never become a runtime dependency of an application that uses only Blood. Ubuntu gives the experiment a second control for Windows-specific path handling and process shutdown behavior.

## Linux controls

The [Ubuntu 24.04 workflow](https://github.com/liberty-lurker/next-blood/blob/af66ee2f8b6f03849c183e88722e64c17bfa7c8b/.github/workflows/go-baseline.yml) explicitly checks out the upstream pin. Go 1.24.13, Node 22.24.0, pnpm 12.23.0 and Rust nightly-2026-12-13 are selected. The full [run](https://github.com/liberty-lurker/next-blood/actions/runs/51859857817) retains the job logs.

| Control | Result |
| --- | --- |
| [turbopack-go](https://github.com/liberty-lurker/next-blood/actions/runs/51859857817/job/160332057292) | 10 library, 23 live and 2 persistent tests passed. One helper is marked ignored by upstream and invoked as a child by the cleanup tests. No failures. |
| [Blood smoke](https://github.com/liberty-lurker/next-blood/actions/runs/51859857817/job/160332057502) | The checksum-verified Linux archive reported 0.0.22, build 22a8a91f and store vintage 97d9c993. Clang 18.1.3. Check, one test, release build and execution passed. |
| [Native and Next builds](https://github.com/liberty-lurker/next-blood/actions/runs/51859857817/job/160332057704) | Frozen install passed. Native build in 14m 36s, Next 12/12 build tasks. E2E logs show the checkout's native directory. The final clean-diff check passed. |
| Next unit controls | 50/50 in five suites, including discovery, native routing, worker lifecycle, body streams and observation. |
| Go development | 44 passed, 2 skipped. 15 of 17 suites ran in 597.175 seconds. |
| Go production | 34 passed, 11 skipped. 11 of 17 suites ran in 446.91 seconds. The core suite passed in both modes. |

All three jobs passed. The 163 passing executions include cases exercised in both server modes. The upstream mode gates were unchanged. Windows failures below remain independent portability issues. The first implementation milestone can proceed on this baseline. Rerun against the changed binding before claiming regression coverage.

## Blood-specific evidence

The [HTTP and discovery experiment](https://github.com/liberty-lurker/next-blood/actions/runs/51860021972/job/160332577919) used [the handoff fixtures](https://github.com/liberty-lurker/next-blood/tree/05b618214f505d5f7502e8ae2b05248c9ae7fdbe/blood-handoff/probes). The release tag is [v0.0.22](https://github.com/anomalyco/blood/tree/0d07ddcf89721ce27cff19f8a346029fc0f28937). The Linux and Windows compiler banners have different short build IDs. The archives and versioned package lock identify the release.

- Compiler discovery found a public GET, ignored a private POST, found POST after a visibility change and returned a diagnostic at the expected source line for an intentional type mismatch.
- The locked HTTP package fetched successfully, then built with offline dependency resolution. The lock stayed unchanged.
- Development, release and the relocated release with the compiler removed from PATH each passed the raw query check, eight concurrent chunked binary POST echoes, request header preservation, two Set-Cookie lines, a first response chunk before completion, disconnect detection and clean shutdown on stdin closure.
- Each raw server returned 200 for HEAD with no body, 405 for OPTIONS, PATCH, PUT and DELETE, and 404 for an unmatched path. The Next.js adapter must implement automatic OPTIONS and the correct Allow header. Chunked input reached a completed-body callback. This test does not establish incremental upload streaming or full cancellation parity.

The [composition experiment](https://github.com/liberty-lurker/next-blood/blob/13902001049b01a1c83b0da7564dde7cc19966fb/blood-probes/composition.mjs) passed on [Linux](https://github.com/liberty-lurker/next-blood/actions/runs/51860343907/job/160333613508) and locally on Windows. Two route packages under a route group, one with a bracketed segment, shared a workspace library with a locked HTTP dependency. Both declared GET. Neither the private POST nor the public PATCH in a helper file appeared in the route signature map. The initial Windows attempt without explicit capability propagation was rejected. The corrected probe grants the required capabilities at each dependency edge. Application manifests must remain under the developer's control.

The combined program deliberately returns arithmetic results as exit codes. A dev build returned 23. Editing the shared source caused a frozen check to reject the drift. A release build returned 43. Editing again after analysis caused a frozen dev build to fail without producing a stale binary. A fresh dev build returned 63 and the lock remained identical. This proves that separate packages can link into one program. It does not establish HTTP multiplexing, store safety under simultaneous writers or Turbopack invalidation.

To reproduce, first follow the handoff to populate the locked dependency cache. From a checkout of `ci/blood-probes` at `1390200`, with `blood`, Node and Clang on PATH and the same `BLOOD_PKG_CACHE` and `BLOOD_STD_STORE`, run the following. The script uses a fresh temporary workspace.

```bash
node blood-probes/composition.mjs "$LAB/blood-handoff/probes/netprobe/package.lock"
```

## Concurrent response streams

The [overlap probe](https://github.com/liberty-lurker/next-blood/blob/23529167c5ba7a1ffb5f390e72c42efd0bd0e482/blood-probes/overlap.mjs) passed on Windows and [Ubuntu](https://github.com/liberty-lurker/next-blood/actions/runs/51860737395/job/160334882550). After a 100 Continue response the client held a six-byte upload halfway through. Two independent pull responses delivered distinct first chunks, and a third GET showed the POST handler had not run yet. Closing one stream set just its own flag. The upload then completed, echoed all six bytes and the second stream closed independently. The subprocess exited cleanly on stdin EOF. This experiment uses two fixed slots. It does not demonstrate arbitrary fan-out or cancellation of running application code.

To rerun from the probe branch at `2352916` after preparing the same cache, copy the HTTP fixture into a fresh directory.

```bash
CLIENT="$PWD/blood-probes/overlap.mjs"
TEST_DIR=$(mktemp -d)
cp -R "$LAB/blood-handoff/probes/netprobe" "$TEST_DIR/fixture"
(cd "$TEST_DIR/fixture" && node "$CLIENT")
```

## Windows comparison

The clean Windows checkout built Next.js and its native binding. All 50 Next unit tests passed. Rust passed 9 library, 20 live and 2 persistent tests. Three live cases comparing printed paths failed on Windows and passed unchanged on Linux. This includes both package-import diagnostics and the missing module declaration case.

After the initial fixture install exceeded the unchanged setup timeout, the cached core suite passed 11/11 in development and 13/16 in production. The full Windows directory runs were incomplete. On a new isolated Windows run for each production failure, all three builds completed, then each test failed while stopping Next.js. The errors came from [base.ts line 926](https://github.com/vercel/next.js/blob/96daeb14374d0ae98004e14974e508258635b5f2/test/lib/next-modes/base.ts#L926) at the call sites in [native-route-go.test.ts](https://github.com/vercel/next.js/blob/96daeb14374d0ae98004e14974e508258635b5f2/test/e2e/app-dir/native-route-go/native-route-go.test.ts#L342) on lines 342, 367 and 404. Each invocation exited 1. The Windows exception occurred before the assertions about internal headers, startup retry or relocation could run in those isolated attempts.

The harness awaits tree termination and then calls `this.childProcess.kill(signal)`. A [close listener](https://github.com/vercel/next.js/blob/96daeb14374d0ae98004e14974e508258635b5f2/test/lib/next-modes/next-start.ts#L209) clears that field. The failure is consistent with a teardown race. No upstream check, timeout or assertion was changed. Reproduce with Git Bash, the pinned tools and the Windows native binding from the handoff.

```bash
for name in 'starts relocated output' 'retries a transient worker' 'ignores client x-matched-path values when the router keeps'; do
  pnpm exec bash scripts/run-jest.sh --mode=start --bundler=turbo --headless -- \
    --testNamePattern "$name" --runTestsByPath test/e2e/app-dir/native-route-go/native-route-go.test.ts
done
```
