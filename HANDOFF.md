# Native Blood routes · Codex Cloud handoff

**Resume from [1610f804](https://github.com/liberty-lurker/next-blood/commit/1610f8042dbcbb0c077e4d412b50652f4e1dc70e).** The owner approved the architecture. The [Linux Go baseline](Phase-1.md) and [compiler work](Phase-2.md) preceded the [native App Router implementation](https://github.com/liberty-lurker/next-blood/commit/8cd2888472e5248870a2da4cbd0360217e91385d). Use the [mixed-language example](https://github.com/liberty-lurker/next-blood/tree/1610f8042dbcbb0c077e4d412b50652f4e1dc70e/examples/with-blood-routes) and the [integration notes](https://github.com/liberty-lurker/next-blood/blob/1610f8042dbcbb0c077e4d412b50652f4e1dc70e/crates/next-api/src/templates/blood/README.md) in the fork. The current results and open gaps are recorded below.

Start the next session on [handoff/blood-routes](https://github.com/liberty-lurker/next-blood/tree/handoff/blood-routes) in the GitHub–Codex account's [fork](https://github.com/liberty-lurker/next-blood). Keep this branch as a reference. Do implementation work on [experiment/blood-routes](https://github.com/liberty-lurker/next-blood/tree/experiment/blood-routes) in the fork. Do not open an upstream PR.

**Cloud prerequisites.** Select a writable Linux environment with this fork attached. A previous Cloud preflight found read-only storage, 7.5 GiB free, 2 CPUs and 8 GiB RAM. Loopback and subprocesses worked. Node and pnpm differed from the pins. Rust, Cargo, Clang and CMake were absent and the system `go` was a game. No build ran there. Check `df -h .`, `free -h` and the ability to create files before downloads. Prefer tens of GiB of free storage for the source build. Stop and report the environment if the checkout or tool directories are read-only. Do not infer a Go test failure from a setup failure.

## Objective and decisions

Implement opt-in, native App Router `app/**/route.blood` support in Next.js and Turbopack. Follow [the Go implementation](https://github.com/vercel/next.js/pull/100130) and the fixes in the pinned tree. Preserve TS, JS and Go routing. Aim for equivalent development, production, adapter and test behavior wherever demonstrated by Blood. This is an unofficial experiment.

- Use `experimental.bloodRoutes` to match `experimental.goRoutes`. Keep the feature disabled by default. No Blood toolchain lookup, worker or tracing overhead for apps without an admitted Blood endpoint.
- The focused `turbopack-blood` crate handles discovery, compiler identity, tracked inputs, invalidation, cancellation and output validity. Next.js owns routing, templates, HTTP semantics, diagnostics and output. Avoid a generic language registry, plugins, TS proxy routes and independent services.
- The initial implementation uses a private framework package with separate source directories, unique namespaces and the pinned HTTP lock. It rejects custom manifests. Separate user packages remain future work. Use compiler signature data from the exact file, type-check generated references and preserve diagnostics. Use private staging, isolated mutable stores and a prepared offline dependency cache. Never mutate the application or publish stale binaries.
- Reuse Next's supervised loopback transport with Blood-specific descriptors and authentication. Keep Go's protocol intact. Strip client-supplied private metadata and redact the worker token before handler execution. The trusted dispatch fields are visible to handlers. Explicit HEAD and OPTIONS take precedence. Verify fallback HEAD, automatic sorted OPTIONS, 405, duplicate headers, binary bodies, parameters, cancellation and process retirement.
- Development uses one executable per route. Production uses one shared executable and distinct trusted route IDs. A per-route production fallback requires separate review. No hosted deployment claims, Pages Router, Edge, Blood RSC, compiler rewrite or automatic upstream sync.

### Research to retain

The [approved design and file map](blood-handoff/Phase-0.md), [Go walkthrough](blood-handoff/Go-walkthrough.md), [Blood evidence](blood-handoff/Blood-capabilities.md), [parity matrix](blood-handoff/Parity.md), [review index](blood-handoff/Review-index.md) and [isolated probes](blood-handoff/probes/README.md) are historical Phase 0 materials. This handoff supersedes their requests for approval and pre-fork status. [go-baseline.yml](blood-handoff/go-baseline.yml) is an inactive, actionlint-checked draft. The [actual Ubuntu workflow](https://github.com/liberty-lurker/next-blood/actions/runs/51859857817) runs in its own CI branch. Cloud can run the commands below directly without workflow credentials.

## Historical pre-implementation Windows results

Windows used [96daeb14374d0ae98004e14974e508258635b5f2](https://github.com/vercel/next.js/commit/96daeb14374d0ae98004e14974e508258635b5f2). The earlier fork returned 404 during transfer. The configured GitHub–Codex identity now owns the fork linked above. Its experiment branch was created at the same pin. The handoff branch contains only research, probes and milestone records above the upstream pin. An earlier CI branch is unnecessary here. The development checkout was clean. A comment and whitespace change from native declaration generation was restored before E2E. No source, framework dependency, lockfile or upstream test changes were retained. The only included lock is for the isolated Blood HTTP probe.

Windows x64 used Node 22.24.0 from the CI major, pnpm 12.23.0, Go 1.24.13, Rust nightly-2026-12-13 and the locally compiled MSVC native binding. Earlier Blood probes used Node 26.7.0, LLVM 20.1.8, VS 2022 tools and Windows SDK. Blood [v0.0.22](https://github.com/anomalyco/blood/releases/tag/v0.0.22) is pinned to `0d07ddcf89721ce27cff19f8a346029fc0f28937`. The banner's short ID differs from the source SHA.

| Windows control                                     | Observed result                                                                                                                                                                                                                                                                                                                 |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Frozen install, Next build and native SWC build     | Passed. 12/12 JS tasks, native binding built from the pin. 10/10 isolated packing tasks passed. Chromium installed.                                                                                                                                                                                                             |
| Rust turbopack-go library                           | 9 passed, 1 ignored upstream subprocess helper. The process cleanup test passed.                                                                                                                                                                                                                                                |
| Rust live and persistent                            | Live 20 passed, 3 failed. Persistent 2 passed. Combined exit 101.                                                                                                                                                                                                                                                               |
| Next discovery, runtime, body and observation units | 5 suites, 50 passed.                                                                                                                                                                                                                                                                                                            |
| Core native-route-go.test.ts, development           | 11/11 passed on warm retry.                                                                                                                                                                                                                                                                                                     |
| Core native-route-go.test.ts, production            | Build succeeded. 13 passed, 3 failed on warm retry.                                                                                                                                                                                                                                                                             |
| Complete directory, dev and start                   | Incomplete logs, no aggregate result. Dev diagnostics passed. Dev lifecycle failed while draining a removed route with `kill ESRCH`. Production adapter and lifecycle suites passed. Rerun both entire directories.                                                                                                             |
| Linux                                               | WSL2 failed with HCS_E_HYPERV_NOT_INSTALLED. Firmware virtualization was off. Workflow upload returned HTTP 404 and the CLI lacked workflow scope. Linux archives were staged locally, including checksum-verified Blood. QEMU was extracted but no guest ran. No Windows build cache or local tool binaries transfer to Cloud. |

The first isolated dev and start fixture installations exceeded the unchanged 240-second Jest setup timeout. Both completed after roughly six minutes. Repeating the same tests using the populated cache resolved setup. The Windows E2E commands used `pnpm exec bash scripts/run-jest.sh --mode=dev --bundler=turbo --headless --` or `--mode=start` with the paths below. For the core suite append `--runTestsByPath test/e2e/app-dir/native-route-go/native-route-go.test.ts`.

Investigate the following before attributing failures to product behavior.

- In `turbopack/crates/turbopack-go/tests/live.rs` at lines 1669, 1842 and 2950, `generated_entry_imports_source_directory_as_package`, `go_mod_without_module_path_is_reported` and `generated_entry_imports_several_source_directories_as_packages` expected canonical Windows paths. Actual diagnostics contained the expected Go errors with different path prefixes or separators. Both package cases reproduced in isolation. Confirm on Linux without normalizing assertions.
- In production the internal-header and transient-startup cases hit an undefined child process at `test/lib/next-modes/base.ts:926` during stop. The relocation case subsequently reported that Next.js was unavailable. A teardown race is a hypothesis. Rerun the failing tests individually if needed.
- Blood probes demonstrated locked dependencies, method discovery, binary uploads, concurrent requests, repeated cookies, an early response chunk, disconnect observation, stdin shutdown and a relocated release binary on Windows. The tested callback receives a complete upload. Incremental request streaming remains unresolved. OPTIONS returned 405 in the raw probe. The raw request buffer can expose private transport fields. Verify sanitization, signature provenance, dependency closure, store isolation and shared production packaging before advertising support.

## Linux setup from a fresh Cloud checkout

Ubuntu 24.04 succeeded on GitHub Actions. Use a glibc x86-64 host, preferably Ubuntu 24.04, with a Haswell or Zen class CPU or newer, glibc 2.27+, Clang 16+, C/C++ build tools, Rust via rustup, Bash, Git, loopback TCP, subprocesses and writable executable temporary storage. Allow substantial Rust build space and memory. The settings below limit parallelism. Use the Cloud setup phase for external downloads if task networking is restricted. GitHub, Rust distribution and crate sources, npm, Node, Go, Playwright and OS package mirrors must be reachable or cached. Isolated fixtures can require additional package downloads at test time. Keep caches outside the checkout. Do not commit credentials or machine paths.

Run these blocks in the same Bash session. If the Cloud checkout already contains this handoff, start in its root. Otherwise clone it first.

```bash
git clone --filter=blob:none --single-branch --branch handoff/blood-routes https://github.com/liberty-lurker/next-blood.git
cd next-blood
```

Preserve the notes outside the source tree before switching. On a shallow Cloud checkout with no remote, add the fork as origin if necessary. Check that origin identifies the correct fork before fetching. Stop and inspect any unexpected head or local changes. Never reset someone else's work. In checkout-only mode set `export CHECKOUT_ONLY=1` before this block and pre-stage tools, caches and the experiment commit during environment setup. If the local pin is missing, request a checkout including the experiment revision. Set `LAB_PARENT` to a writable workspace directory outside the checkout if its parent is read-only.

```bash
set -euo pipefail
BASE=96daeb14374d0ae98004e14974e508258635b5f2
test -w .
test -w "$(git rev-parse --git-dir)"
REV=1610f8042dbcbb0c077e4d412b50652f4e1dc70e
LAB=$(mktemp -d "${LAB_PARENT:-..}/blood-lab.XXXXXXXX")
LAB=$(cd "$LAB" && pwd)
export LAB BASE REV
echo "Lab and log directory $LAB"
test -z "$(git status --porcelain)"
git archive HEAD HANDOFF.md Phase-1.md Phase-2.md blood-handoff | tar -x -C "$LAB"
git remote get-url origin >/dev/null 2>&1 || git remote add origin https://github.com/liberty-lurker/next-blood.git
git remote get-url upstream >/dev/null 2>&1 || git remote add upstream https://github.com/vercel/next.js.git
git remote -v
case "$(git remote get-url origin)" in
  https://github.com/liberty-lurker/next-blood|https://github.com/liberty-lurker/next-blood.git) ;;
  *) echo "Inspect the checkout origin before continuing" >&2; exit 1 ;;
esac
# In a checkout-only environment use the local pin. Never bypass network policy.
if [[ "${CHECKOUT_ONLY:-0}" == 1 ]]; then
  git cat-file -e "$REV^{commit}"
else
  git fetch origin refs/heads/experiment/blood-routes:refs/remotes/origin/experiment/blood-routes
  test "$(git rev-parse origin/experiment/blood-routes)" = "$REV"
fi
if git show-ref --verify --quiet refs/heads/experiment/blood-routes; then
  git switch experiment/blood-routes
else
  git switch -c experiment/blood-routes "$REV"
fi
test "$(git rev-parse HEAD)" = "$REV"
test -z "$(git status --porcelain)"
cat AGENTS.md README.md rust-toolchain.toml
uname -m
df -h .
```

Install missing prerequisites in the Cloud image. Run apt as root or with sudo. Use the image's rustup if installed. The downloaded Linux binaries below are pinned. Check versions before building.

```bash
SUDO=()
if (( EUID != 0 )); then SUDO=(sudo); fi
"${SUDO[@]}" apt-get update
"${SUDO[@]}" apt-get install -y build-essential clang lld cmake pkg-config libssl-dev python3 git curl ca-certificates xz-utils unzip
if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o "$LAB/rustup.sh"
  sh "$LAB/rustup.sh" -y --profile minimal --default-toolchain none --no-modify-path
  . "$HOME/.cargo/env"
fi
rustup toolchain install nightly-2026-12-13 --profile minimal --component rustfmt,clippy,rust-analyzer,miri
(
  cd "$LAB"
  curl -fsSL https://nodejs.org/dist/v22.24.0/node-v22.24.0-linux-x64.tar.xz -o node.tar.xz
  curl -fsSL https://go.dev/dl/go1.24.13.linux-amd64.tar.gz -o go.tgz
  curl -fsSL https://github.com/anomalyco/blood/releases/download/v0.0.22/blood-0.0.22-linux-x86_64.tar.gz -o blood.tgz
  echo 'd97f6cf3dcda8aac8401ffc168b0e6b6debb387a10816752e40e4bc88de33fa2  node.tar.xz' | sha256sum -c -
  echo '1fc94b57134d51669c72173ad5d49fd62afb0f1db9bf3f798fd98ee423f8d730  go.tgz' | sha256sum -c -
  echo 'f2189452575967f00d754e8a9c67dc6a915f9d8e8110b65514dcf52547e20b7b  blood.tgz' | sha256sum -c -
  tar xf node.tar.xz
  tar xzf go.tgz
  mkdir compiler
  tar xzf blood.tgz -C compiler
)
export PATH="$LAB/node-v22.24.0-linux-x64/bin:$LAB/go/bin:$PATH"
npm install --global --prefix "$LAB/node-v22.24.0-linux-x64" pnpm@12.23.0
export NEXT_TELEMETRY_DISABLED=1 TURBO_TELEMETRY_DISABLED=1
export GOTOOLCHAIN=local GOMAXPROCS=4 CARGO_BUILD_JOBS=3
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
node -v
pnpm -v
go version
rustc -V
clang --version
```

## Resume the compiler tests

Keep the original upstream SHA in `BASE` for comparison. The experiment tip is `REV`. Verify it and inspect the work already committed before editing. If a newer commit is present, review it first. Do not reset it.

```bash
git log -2 --oneline
export PATH="$LAB/compiler:$PATH" BLOOD_STD_STORE="$LAB/compiler/std-store"
blood -V
cargo test --locked -p turbopack-blood --no-fail-fast
cargo clippy --locked -p turbopack-blood --all-targets -- -D warnings -A deprecated
cargo fmt --all -- --check
```

## Framework rebuild and regression controls

Build the binding explicitly to avoid falling back to a published package. Windows used `pnpm swc-build-native`. The package command below avoids the additional declaration refresh. Use a clean checkout and record any generated diff. Install browser system libraries in the image if needed with `pnpm exec playwright install-deps chromium`.

```bash
pnpm install --frozen-lockfile
pnpm --filter @next/swc build-native
export NEXT_TEST_NATIVE_DIR="$PWD/packages/next-swc/native"
test -s "$NEXT_TEST_NATIVE_DIR/next-swc.linux-x64-gnu.node"
pnpm build --filter=next
pnpm --filter @next/eslint-plugin-next build
export BLOOD_PKG_CACHE="$LAB/next-http-cache"
(cd crates/next-api/src/templates/blood && blood pkg fetch)
git diff --exit-code HEAD
pnpm turbo run pack-for-isolated-tests --output-logs new-only --ui stream --concurrency=3
pnpm exec playwright install chromium
GITHUB_WORKSPACE="$PWD" bash .github/actions/warm-go-build-cache/warm.sh "$(go env GOCACHE)"
```

Run all controls and retain each exit code. The final check fails if any control fails. Keep the repository's test gates, assertions and timeouts unchanged. Diagnose failures on the clean pin. Report a blocker if the reference remains red.

```bash
failed=0
control() {
  local label=$1 status
  shift
  if "$@" 2>&1 | tee "$LAB/$label.log"; then
    status=0
  else
    status=$?
    failed=1
  fi
  printf '%s exit %s\n' "$label" "$status" | tee -a "$LAB/results.txt"
}
control library cargo test --locked -p turbopack-go --lib
control integration cargo test --locked -p turbopack-go --test live --test persistent --no-fail-fast -- --test-threads=1
control units pnpm exec jest --runInBand test/unit/native-route-blood-discovery.test.ts test/unit/app-dir/native-route-go-discovery test/unit/app-dir/native-route-runtime test/unit/body-streams.test.ts test/unit/turbopack-client-observation
control types pnpm test-types
control streamdev pnpm test-dev-turbo test/e2e/app-dir/native-route-blood-stream/
control streamstart pnpm test-start-turbo test/e2e/app-dir/native-route-blood-stream/
control blooddev pnpm test-dev-turbo test/e2e/app-dir/native-route-blood/
control bloodstart pnpm test-start-turbo test/e2e/app-dir/native-route-blood/
control dev pnpm test-dev-turbo test/e2e/app-dir/native-route-go/
control start pnpm test-start-turbo test/e2e/app-dir/native-route-go/
git status --short
git diff --exit-code HEAD
test "$failed" = 0
```

To reproduce the completed standalone controls, repeat the Blood experiments outside the checkout. The initial fetch requires network access. The HTTP client prints several observations separately from its assertions. Compare stdout with the probe README, including the disconnect hook. These commands are proposed Linux reproduction steps, with Windows results recorded above.

```bash
(
  export PATH="$LAB/compiler:$PATH" BLOOD_STD_STORE="$LAB/compiler/std-store"
  export BLOOD_PKG_CACHE="$LAB/pkg-cache"
  cd "$LAB/blood-handoff/probes"
  blood -V
  (cd probe && blood check)
  node discovery.mjs
  (cd probe && blood test && blood lint)
  cd netprobe
  blood pkg fetch
  blood pkg fetch --offline
  export BLOOD_OFFLINE=1
  blood check
  blood lint
  blood build --dev netprobe.main -o dev
  blood build --release netprobe.main -o release
  cd ..
  node run.mjs netprobe/dev
  node run.mjs netprobe/release
  mkdir "$LAB/relocated"
  cp netprobe/release "$LAB/relocated/server"
  NODE_BIN=$(command -v node)
  env -u BLOOD_STD_STORE -u BLOOD_PKG_CACHE PATH=/usr/bin:/bin "$NODE_BIN" run.mjs "$LAB/relocated/server"
)
```

## App Router milestones

- [Native endpoints](https://github.com/liberty-lurker/next-blood/commit/bf13da528d8ebd2c24d46c0c96b93919f890c0df) add opt-in configuration, exact discovery, tracked sibling sources, compiler-selected public methods, conflict reporting, authenticated dispatch, native manifests and production traces. This version used a private POST transport. The streaming milestone added an internal HEAD path. Read the original method and routed URL through the next namespace.
- [Initial integration coverage](https://github.com/liberty-lurker/next-blood/commit/35e48b2181089598aafae4b23fe80b46ae8fd7ac) exposed double-encoded route parameters in both modes. [The fix](https://github.com/liberty-lurker/next-blood/commit/131f2fe0ab9952930086f19d0967143d6cb419fa) decodes the private field as a Blood JSON value before serialization. The original assertions passed unchanged.
- [Error and worker tests](https://github.com/liberty-lurker/next-blood/commit/b84fe1cc118efbed3ce9da17836d4aa0199c7d89), [example and documentation](https://github.com/liberty-lurker/next-blood/commit/4a3f4d08521915dd86d12581e7ad501f8178bde9) and [lifecycle tests](https://github.com/liberty-lurker/next-blood/commit/8cd2888472e5248870a2da4cbd0360217e91385d) complete the first self-hosted path. These commits add no changes to the binding or runtime after the parameter fix.
- Windows x64 passed all 54 unit checks, nine Blood Rust tests, the workspace format check, Blood Clippy, targeted Oxlint, the Next.js watch type check and root `pnpm test-types`. The first root run needed a build of the local ESLint plugin. In separate end-to-end runs 11 development cases and 11 production cases passed, counting each distinct case once per mode. The Windows test harness still logged the previously observed teardown exception at `base.ts:926` during production shutdown. It did not fail the assertions. The standalone test and explicit worker stdin EOF check passed independently.
- An additional Windows run built the four-route example and verified five requests under `next start` with the compiler directories removed from PATH. Another run copied standalone output outside the repository and served a dynamic route from it.
- [Ubuntu 24.04](https://github.com/liberty-lurker/next-blood/actions/runs/52017743045) built the binding and Next.js at [131f2fe0](https://github.com/liberty-lurker/next-blood/commit/131f2fe0ab9952930086f19d0967143d6cb419fa). All 54 units passed. Blood passed six dev and six production cases. The unchanged Go controls passed 44 dev and 34 production tests with two and eleven existing skips respectively, identical counts to the baseline. [Linux Rust validation](https://github.com/liberty-lurker/next-blood/actions/runs/52019681464) at 8cd28884 passed nine tests, workspace formatting and Blood Clippy. Windows additionally ran the diagnostics, authentication, recovery and standalone tests added after the Linux framework checkout.

## Streaming and lifecycle milestones

- [Typed pull responses](https://github.com/liberty-lurker/next-blood/commit/ad45f26cb5028339874061199851046bfe81aec7) use a per-request state variant and the Blood exchange. Public METHOD_pull and METHOD_close companions select streaming in the same route file. The generator keeps buffered routes unchanged, gives streaming binaries a 25 ms wakeup for waiting producers and dispatches HEAD through a native HEAD so the exchange skips the body. No user callback runs under the state map lock.
- [HTTP tests](https://github.com/liberty-lurker/next-blood/commit/09336aa125a135025e00beb78c5b2e3888af4f32) cover parallel readers and independent disconnects, progress without new requests, HEAD fallback, truncated responses and a paused binary reader. [The example](https://github.com/liberty-lurker/next-blood/commit/1380dd0d931e7750fd671f154709360038caf9f2) adds GET /api/events. [Proxy and compiler tests](https://github.com/liberty-lurker/next-blood/commit/4164c9843d8e46293aab15524ea2e581442b8411) cover rewrites, binary replay, the 64 KiB proxy cap, helper exports and an incomplete streaming contract. [Development drain](https://github.com/liberty-lurker/next-blood/commit/1610f8042dbcbb0c077e4d412b50652f4e1dc70e) observes the real child through Node diagnostics in the fixture. It requires 404 for new requests and a clean exit after the remaining reader disconnects.
- [Linux native probes](https://github.com/liberty-lurker/next-blood/actions/runs/52023625202) ran both compiler profiles. [A split upload](https://github.com/liberty-lurker/next-blood/actions/runs/52174244734) confirmed both profiles wait for the entire body before entering the handler even with the pipe plan. Public uploads are buffered. Cancellation occurs between short calls. A blocking callback cannot be preempted. When a producer aborts after writing, expect an incomplete response and a socket error.
- Windows x64 passed six dev and five production streaming tests, eight dev and nine production mixed routing tests, and four production build diagnostics. The production harness again logged the known shutdown issue at base.ts:926 during teardown. The first streaming run used an outdated JavaScript build and timed out on HEAD. After refreshing the compiled proxy the original tests passed. A trial PID lookup failed the Blood capability check. The final test only observes child process events from the Next fixture and requires no additional Blood grants.
- Windows also passed workspace formatting, nine turbopack-blood tests, focused Clippy for turbopack-blood and next-api, targeted Oxlint and root type checking. The five-route production example served all six requests without either compiler on PATH.
- [Ubuntu 24.04](https://github.com/liberty-lurker/next-blood/actions/runs/52174047669) tested the runtime at 09336aa1. All 54 unit checks passed. Both modes passed five new streaming tests and eleven other Blood tests, with one dev and two production skips. Go passed 44 dev and 34 production tests with 2 and 11 skips respectively, matching the pre-implementation baseline. The remaining commits only affect tests, the example and documentation.
- [Final Ubuntu validation](https://github.com/liberty-lurker/next-blood/actions/runs/52176062048) checked out 1610f804. Streaming passed 6 dev and 5 production cases. The other Blood tests passed 14 per mode with 1 dev and 2 production skips. The combined counts were 20 dev and 19 production passes. The removed feed logged PeerClosed, then its child exited with code 0. All six mixed-example requests passed under next start with an empty compiler search path. The checkout check passed.

## Remaining milestones

1. Preserve the pinned upstream and Blood versions. Read AGENTS.md and ancestor README files. Start `pnpm --filter=next dev` in a second terminal before editing Next source. Use `pnpm new-test` for framework fixtures. Keep logs outside the repository.
2. Extend source validation to the final output writer, cover races and stale results across persistent cache restarts, and improve diagnostics for generated dispatch calls. Revisit explicit multi-package projects with compatible grants and locks. Keep custom manifests rejected until tracked safely.
3. Keep the response and proxy regressions above green. Add lifecycle checks for rename, replacement and multiple active requests. Compare the proxy header and URL edge cases with the Go suite. Do not advertise incremental reads of incoming uploads. Revisit these only with a verified incremental interface that respects the approved transport.
4. Retain explicit adapter and static-export errors. Deployment adapters, direct Switchyard support and hosted execution have no support claim. Continue porting the Go matrix without weakening any existing tests. Report each milestone's decisions, tests, limitations and deviations.
