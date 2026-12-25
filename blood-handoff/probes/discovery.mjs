import { readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import assert from 'node:assert/strict'
process.chdir('probe')
const path = 'route.blood'
const original = readFileSync(path, 'utf8')
function run(args, success) {
  const r = spawnSync(process.env.PROBE_COMPILER || 'blood', args.split(' '), {
    encoding: 'utf8',
    windowsHide: true,
  })
  if (r.error) throw r.error
  console.log(
    args,
    'exit',
    r.status,
    r.stdout.slice(0, 800),
    r.stderr.slice(0, 450)
  )
  assert.equal(r.status, success ? 0 : 1)
  return r.stdout
}
function names() {
  const data = JSON.parse(run('--json map --sig ' + path, true))
  return data.sigs.map((s) => s.name)
}
assert.deepEqual(names(), ['probe.GET'])
try {
  writeFileSync(path, original.replace('priv fn POST', 'pub fn POST'))
  run('--frozen check', false)
  assert.deepEqual(names().sort(), ['probe.GET', 'probe.POST'])
  writeFileSync(path, original.replace('std.json.encode(input)', '42'))
  run('--json check', false)
} finally {
  writeFileSync(path, original)
  run('check', true)
}
