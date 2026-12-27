# Native Blood handlers in the App Router

This example uses the unofficial [next-blood fork](https://github.com/liberty-lurker/next-blood/tree/experiment/blood-routes). It needs the fork's native binding. Installing the public Next.js package will lose the Blood integration.

## Build the fork

Use a Linux x86-64 machine with Git, curl, Clang, rustup, Node 22.24.0, pnpm 12.23.0 and Go 1.24.13. Go is needed for the analytics route only. The repository pins Rust. The following commands run from the root of the fork.

```bash
git clone --branch experiment/blood-routes https://github.com/liberty-lurker/next-blood.git
cd next-blood
pnpm install --frozen-lockfile
pnpm --filter @next/swc build-native
pnpm build --filter=next
export NEXT_TEST_NATIVE_DIR="$PWD/packages/next-swc/native"
```

Install the pinned Blood compiler and prepare its HTTP dependencies once. Keep these environment variables in the shell used for development and builds.

```bash
tools="$(mktemp -d)"
curl -fsSL https://github.com/anomalyco/blood/releases/download/v0.0.22/blood-0.0.22-linux-x86_64.tar.gz -o "$tools/compiler.tgz"
echo "f2189452575967f00d754e8a9c67dc6a915f9d8e8110b65514dcf52547e20b7b  $tools/compiler.tgz" | sha256sum --check
tar xzf "$tools/compiler.tgz" -C "$tools"
export PATH="$tools:$PATH" BLOOD_STD_STORE="$tools/std-store" BLOOD_PKG_CACHE="$tools/cache"
blood -V
(cd crates/next-api/src/templates/blood && blood pkg fetch)
```

## Run the example

Use the local Next.js CLI from the repository root. The app has API endpoints only.

```bash
pnpm exec next dev examples/with-blood-routes --turbopack
```

In a second terminal run the following commands. The first request to each Blood route waits for compilation.

```bash
curl -i http://localhost:3000/api/hello
curl -iN http://localhost:3000/api/events
curl -i 'http://localhost:3000/api/users/a%20b'
curl -i -H 'X-Test: echo' --data-binary 'hello' http://localhost:3000/api/users/42
curl -i http://localhost:3000/api/analytics
curl -i http://localhost:3000/api/typescript
```

Change the greeting in [route.blood](app/api/hello/route.blood) and repeat the first request. Stop development before building the production app.

```bash
pnpm exec next build examples/with-blood-routes --turbopack
pnpm exec next start examples/with-blood-routes
```

## Write a handler

Enable `experimental.bloodRoutes` in [next.config.js](next.config.js). Give each route a distinct Blood namespace and declare public functions named GET, HEAD, POST, PUT, PATCH, DELETE or OPTIONS in the exact file `app/**/route.blood`. A buffered handler takes an `http.Request` and returns an `http.Response`. Helpers may live in sibling Blood files. Only the convention file registers methods.

Next.js handles routing. Use `next.params(req)` for decoded route parameters as a JSON value, `next.method(req)` for the original method and `next.url(req)` for the routed URL. The worker receives an internal POST or HEAD, so reading the transport method or path directly gives the internal request. Use `req.query()`, `req.header("x-test")` and `req.body_bytes()` for the query bytes, headers and buffered body. HEAD falls back to GET. Automatic OPTIONS returns a sorted Allow header. See the [dynamic handler](app/api/users/%5Bid%5D/route.blood).

## Stream a response

The [events route](app/api/events/route.blood) emits three lines. Run `curl -iN http://localhost:3000/api/events` to disable curl's output buffering. Network intermediaries can combine writes.

For a streaming GET, declare a public `GETState` and three public functions in the same namespace in `route.blood`. Substitute the method name for GET to stream another verb.

- `GET` returns an `(http.ResponseHead, GETState)` pair. Put the status and headers on the head and keep the producer's progress in its own state.
- `GET_pull` appends bytes to the output buffer and returns `.More` when more data is ready, `.Wait` to yield until a later turn, `.Done` to finish or `.Abort` to truncate the response. Keep each call short. The server can resume other requests while this one waits.
- `GET_close` consumes the state. Release resources here on completion, peer disconnect or failure. A HEAD fallback can close without a single pull.

Cancellation is cooperative. A disconnect cannot interrupt a blocking function. Request bodies are still buffered before the handler runs.

If the compiler cannot find HTTP, repeat the package fetch with the same cache and standard store used by Next. A missing or incompatible compiler requires Blood 0.0.22 on PATH. Restart development after changing toolchains. Use distinct filenames for helpers and keep other route handlers in separate directories.

See the [integration notes](../../crates/next-api/src/templates/blood/README.md) for package restrictions, deployment limits and validation instructions.
