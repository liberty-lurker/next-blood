# Reproduce the isolated experiments

Run from a disposable copy of this directory. The discovery script temporarily edits its own fixture and restores it in a finally block. These programs do not require a Next.js checkout. The Node programs are test clients only.

Use [Blood v0.0.22](https://github.com/anomalyco/blood/releases/tag/v0.0.22) and [platform prerequisites](https://github.com/anomalyco/blood/blob/0d07ddcf89721ce27cff19f8a346029fc0f28937/README.md). Windows x64 was tested with LLVM 20.1.8, VS Build Tools 2022, a Windows SDK and Node 26.7.0. Put `blood`, `clang`, `lld-link` on Windows and `node` on PATH. Preserve the Blood archive layout. Check the [observed hashes and version](../Blood-capabilities.md).

### Discovery

```sh
blood -V
node discovery.mjs
cd probe
blood test
blood lint
cd ..
```

The visibility edit should invalidate the frozen checkout, then map should show GET and POST. The type error should point at line 4. The two intentional failures are checked by the script. Normal check after restoration should pass. The public functions here are probes of language syntax and discovery only.

### Locked HTTP server

In PowerShell, use an empty cache for the initial fetch if reproducing cold behavior. The committed lock is already present. The original cold negative test used a separate copy without a lock and ran `blood pkg lock --offline` before any fetch. Do not delete a project's lock.

```powershell
Set-Location netprobe
$env:BLOOD_PKG_CACHE = Join-Path (Get-Location) 'cache'
blood pkg fetch
blood pkg fetch --offline
$env:BLOOD_OFFLINE = '1'
blood check
blood lint
blood build --dev netprobe.main -o dev.exe
blood build --release netprobe.main -o release.exe
Set-Location ..
node run.mjs netprobe/dev.exe
node run.mjs netprobe/release.exe
```

On Linux use an exported environment variable and executable filenames without `.exe`. Linux execution remains pending. The HTTP program binds loopback on an ephemeral port. Its single stream and one-shot stdin reader are intentional probe limitations. The runner closes stdin and has a 25-second kill fallback. The release relocation check copies only the release executable to an empty directory and runs the same client with an absolute Node path and PATH reduced to System32.

Both final HTTP runs printed the following observations.

```text
GET 200 application/json "x=a%2Fb&x=2"
8 concurrent chunked POST responses passed
two Set-Cookie lines passed
first chunk first complete false
close hook observed
HEAD 200 - 0
OPTIONS 405 - 19
PATCH 405 - 19
PUT 405 - 19
DELETE 405 - 19
unmatched 404
exit 0 null
```

The client asserts the query, binary echoes, headers, first incomplete chunk and exit. It prints the method and disconnect observations separately. Check for `close hook observed`. A 405 on OPTIONS is a measured gap. This probe does not apply Next.js dispatch rules.
