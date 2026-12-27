# Experimental Blood routes

This is an unofficial fork. Follow the [example](../../../../../examples/with-blood-routes/README.md) for installation and the public handler signature.

## Pins and decisions

- Next.js upstream `96daeb14374d0ae98004e14974e508258635b5f2`. The Go implementation is the reference for discovery, conflicts, development and worker lifetime.
- Blood [v0.0.22](https://github.com/anomalyco/blood/tree/0d07ddcf89721ce27cff19f8a346029fc0f28937) at `0d07ddcf89721ce27cff19f8a346029fc0f28937`, store vintage `97d9c993`. Use the matching locked HTTP dependencies. Windows x64 and Linux x86-64 are the initial validation targets.
- The scanner recognizes the exact convention so it can issue an actionable error when disabled. The default is off. Compiling an admitted route is the first point that resolves Blood. Go retains its own toolchain, SDK, proxy and Switchyard support.
- The first supported convention uses one private framework package with explicit namespaces. This keeps the lock, HTTP grants and generated entry point together. Namespaces must be distinct across routes, including any helper declarations. Keep `next` and `nextworker` reserved. Nested routes get separate input directories. Custom package manifests, user workspaces and external imports beyond the provided package are outside this first convention. A route directory containing a manifest or package lock is rejected.
- Turbopack reads each route directory and its sibling Blood files. The compiler signature map selects public functions in the exact route file. The generated worker calls those functions directly and the compiler validates their signatures. Errors identify staged directories by route. The adapter uses private stores, an offline check and frozen linking. A new session repeats compilation. File bytes are checked before publishing assets. Go's durable compiler session and request-side stale build retry are still separate.
- Each development endpoint has one native binary. Production sorts all admitted paths and builds one executable with per-route IDs. A `.blood.native.json` descriptor selects the worker, route and methods. This retains existing native trace handling. The runtime checks the Blood suffix first, including in a mixed app. Descriptors and executable filenames are trusted build output.
- The Next.js server owns routing, spawns a loopback worker on demand and retires it through the existing native manager. It removes client private headers before providing its own method, route, parameters, URL and credential. The worker checks the token and blanks the credential before calling a handler. This is a trusted-code boundary shared with the application. The worker exits on stdin EOF.

## Response lifetime

The generator selects the streaming path when it finds public method companions in the convention file. A partial set is a build error. Blood checks the generated types. The worker uses one enum variant per streaming method and keeps state by exchange request ID. It removes state before entering user code, restores it after a pull and consumes it on close. The map lock never spans a user callback. Buffered-only binaries omit the map, callbacks and periodic wakeup.

The exchange owns socket writes. Next pipes the response and destroys the upstream request on client disconnect. `.Wait` yields even when the callback emitted data. A 25 ms reactor tick gives waiting producers another turn without external traffic. This is a wakeup interval, not a delivery deadline. Keep pulls bounded and avoid blocking I/O. `.Abort` after headers can surface as a truncated response and a socket error. `GET_close` receives the worker's close reason, which can reflect a transport error as well as a peer disconnect. Abrupt process termination cannot guarantee cleanup.

Unlike Go's request context, this API observes cancellation at exchange boundaries. The pinned HTTP server passes completed bodies to the handler even with the pipe plan. The proxy can forward a partial upload, but user code cannot yet read it incrementally.

## Parity and limits

| Area           | Blood relative to Go                                                                                                                                                                                                                        |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Discovery      | App Router, exact filenames, groups, parameters, conflicts and opt-in diagnostics. No Pages Router or Edge execution.                                                                                                                       |
| HTTP           | GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS, 405, repeated response headers and binary bodies. The private transport uses POST or HEAD. Use the next namespace for routed metadata.                                                        |
| Body lifecycle | Buffered uploads. Buffered or streamed responses with cooperative close callbacks. Worker limits apply to headers, URLs and bodies.                                                                                                         |
| Build          | Shared content-addressed production executable with native descriptors and file traces. No cross-compilation. Keep the server output together on a compatible host.                                                                         |
| Development    | Tracked sibling files and recompilation. Compiler messages can include generated paths. No compiler hot swap or Go-style source frames.                                                                                                     |
| Deployment     | Self-hosted Node server with Turbopack. Static export and adapters are rejected. Relocated standalone output was tested on Windows x64. Hosted routing, proxy handlers and Switchyard direct dispatch remain outside the Blood integration. |

## Recheck a change

Use the tool versions and prepared cache from the example. Run from the repo root after building the binding and Next.js.

```bash
cargo fmt --all -- --check
cargo clippy --locked -p turbopack-blood --all-targets -- -D warnings -A deprecated
cargo test --locked -p turbopack-blood --no-fail-fast
cargo test --locked -p turbopack-go --no-fail-fast -- --test-threads=1
pnpm exec jest --runInBand test/unit/native-route-blood-discovery.test.ts test/unit/app-dir/native-route-go-discovery test/unit/app-dir/native-route-runtime test/unit/body-streams.test.ts test/unit/turbopack-client-observation
pnpm exec playwright install chromium
pnpm test-dev-turbo test/e2e/app-dir/native-route-blood-stream/
pnpm test-start-turbo test/e2e/app-dir/native-route-blood-stream/
pnpm test-dev-turbo test/e2e/app-dir/native-route-blood/
pnpm test-start-turbo test/e2e/app-dir/native-route-blood/
pnpm test-dev-turbo test/e2e/app-dir/native-route-go/
pnpm test-start-turbo test/e2e/app-dir/native-route-go/
```

Before changing upstream, fetch the official repository and select a specific SHA. On a separate branch run the unchanged Go controls, then rebase the Blood commits onto that SHA. Review new native descriptor consumers, endpoint variants and worker lifecycle changes. Rebuild and repeat the checks above.

Upgrade Blood in a separate change. Verify the compiler archive hash and store identity, update the version guard and package lock together, and inspect every network and filesystem grant. Repeat the compiler, HTTP and coexistence tests with fresh stores. Record the new commit and known differences here. Never silently select a newer compiler or download dependencies while compiling a route.
