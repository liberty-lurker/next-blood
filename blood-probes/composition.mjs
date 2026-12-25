import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve, dirname } from 'node:path'
import { tmpdir } from 'node:os'

// Run only in a disposable workspace with a prepopulated Blood package cache.
const lock = readFileSync(process.argv[2], 'utf8')
const root = mkdtempSync(resolve(tmpdir(), 'blood-composition-'))
process.chdir(root)
process.env.BLOOD_OFFLINE = '1'
function write(path, data) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, data)
}
function run(command, args, ok = true) {
  const result = spawnSync(command, args, { encoding: 'utf8', timeout: 180000 })
  if (result.error) throw result.error
  console.log(command, ...args, 'exit', result.status)
  if (ok !== (result.status === 0) || result.signal) {
    throw Error((result.stderr + result.stdout).slice(0, 1800))
  }
  return result.stdout + (ok ? '' : result.stderr)
}
const blood = (...args) => run('blood', args)
const folders = ['app/(store)/a', 'app/(store)/[id]']
const caps = '[.Clock, .Fs, .Net, .Process, .Random, .Scheduler]'
const members = [...folders, 'common', 'entry'].map(x => JSON.stringify(x))
write('workspace.blood', `Workspace {
    members: [${members.join(', ')}]
    grants: [
        Grant { via: ["http", "schedule"], caps: [.Clock] }
        Grant { via: ["http", "tls"], caps: [.Fs] }
        Grant { via: ["http", "tls.io"], caps: [.Fs, .Net] }
    ]
}
`)
write('package.lock', lock)
write('common/package.blood', `Package {
    name: "common"
    deps: [Dep { name: "http", source: .Blood, caps: [.Clock, .Fs, .Net, .Process, .Random, .Scheduler] }]
}
`)
function shared(n) {
  write('common/lib.blood', `namespace common

pub fn value() -> u8 { ${n} }

pub fn method() -> http.Method { http.Method.Get }
`)
}
shared(10)
for (const [index, name] of ['alpha', 'beta'].entries()) {
  const dir = folders[index]
  write(dir + '/package.blood', `Package {
    name: "${name}"
    deps: [Dep { name: "common", caps: ${caps} }]
}
`)
  write(dir + '/helper.blood', `namespace ${name}

pub fn helper() -> u8 { ${index + 1} }

pub fn PATCH() -> u8 { 4 }
`)
  write(dir + '/route.blood', `namespace ${name}

pub fn GET() -> u8 { common.value() + helper() }

priv fn POST() -> u8 { 3 }
`)
}
write('entry/package.blood', `Package {
    name: "entry"
    entry: "entry.main"
    deps: [Dep { name: "alpha", caps: ${caps} }, Dep { name: "beta", caps: ${caps} }]
}
`)
write('entry/main.blood', `namespace entry

pub fn main() -> u8 {
    alpha.GET() + beta.GET()
}
`)
console.log(blood('-V'))
blood('pkg', 'fetch', '--offline')
blood('check')
function signatures() {
  for (const [i, name] of ['alpha','beta'].entries()) {
    const filename = folders[i] + '/route.blood'
    const result = JSON.parse(blood('--json', 'map', '--sig', filename))
    console.log('methods', result.sigs.map(s => [s.name, s.file]))
    assert.deepEqual(result.sigs.map(s => s.name), [name + '.GET'])
    assert.equal(result.sigs[0].file.replaceAll('\\', '/'), filename)
  }
}
signatures()
function build(mode, expected) {
  const out = resolve('combined-' + expected + (process.platform === 'win32' ? '.exe' : ''))
  blood('build', mode, 'entry.main', '-o', out)
  const r = spawnSync(out, [], { timeout: 10000 })
  if (r.error) throw r.error
  console.log('worker arithmetic exit', r.status)
  assert.equal(r.status, expected)
}
build('--dev', 23)
shared(20)
assert.match(run('blood', ['--frozen','check'], false), /checkout differs/)
signatures()
build('--release', 43)
shared(30)
const stale = resolve(process.platform === 'win32' ? 'stale.exe' : 'stale')
assert.match(run('blood', ['--frozen','build','--dev','entry.main','-o',stale], false), /checkout differs/)
assert.equal(existsSync(stale), false)
build('--dev', 63)
assert.equal(readFileSync('package.lock','utf8'), lock)
console.log('composition and dependency change passed')
