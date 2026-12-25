import { spawn } from 'node:child_process'
import { once } from 'node:events'
import http from 'node:http'
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
const server = spawn(resolve(process.argv[2]), [], {
  windowsHide: true,
  stdio: ['pipe', 'pipe', 'inherit'],
})
const exit = once(server, 'exit')
const timer = setTimeout(() => server.kill(), 25000)
try {
  const data = await Promise.race([
    once(server.stdout, 'data'),
    exit.then(([c]) => {
      throw Error('early exit ' + c)
    }),
  ])
  const port = Number(String(data[0]).match(/PORT=(\d+)/)[1])
  assert(port > 0 && port < 65536)
  function send(method, payload, path = '/probe?x=a%2Fb&x=2') {
    return new Promise((ok, fail) => {
      const req = http.request(
        {
          host: '127.0.0.1',
          port,
          path,
          method,
          headers: { 'X-Test': 'present' },
          agent: false,
        },
        (res) => {
          const chunks = []
          res.on('data', (b) => chunks.push(b))
          res.on('end', () =>
            ok([res.statusCode, res.headers, Buffer.concat(chunks)])
          )
          res.on('error', fail)
        }
      )
      req.on('error', fail)
      if (payload) req.write(payload.subarray(0, 2))
      req.end(payload?.subarray(2))
    })
  }
  const get = await send('GET')
  console.log('GET', get[0], get[1]['content-type'], get[2].toString())
  assert.equal(get[0], 200)
  assert.equal(JSON.parse(get[2]), 'x=a%2Fb&x=2')
  const payload = Buffer.from([0, 255, 128, 13, 10, 42])
  await Promise.all(
    Array.from({ length: 8 }, async (_, i) => {
      const bytes = Buffer.concat([payload, Buffer.from([i])])
      const [code, h, b] = await send('POST', bytes)
      assert.equal(code, 201)
      assert.equal(h['x-echo'], 'present')
      assert.deepEqual(b, bytes)
    })
  )
  console.log('8 concurrent chunked POST responses passed')
  assert.deepEqual(get[1]['set-cookie'], ['a=1', 'b=2'])
  console.log('two Set-Cookie lines passed')
  await new Promise((ok, fail) => {
    http
      .get({ host: '127.0.0.1', port, path: '/pull', agent: false }, (res) => {
        res.once('data', (chunk) => {
          console.log('first chunk', chunk.toString(), 'complete', res.complete)
          assert.equal(chunk.toString(), 'first')
          assert.equal(res.complete, false)
          res.destroy()
          ok()
        })
        res.on('error', fail)
      })
      .on('error', fail)
  })
  for (let i = 0; i < 30; i++) {
    const [, , body] = await send('GET', undefined, '/closed')
    if (body.toString() === '1') {
      console.log('close hook observed')
      break
    }
    if (i === 29) console.log('close hook NOT observed after 30 polls')
    await new Promise((ok) => setTimeout(ok, 50))
  }
  for (const method of ['HEAD', 'OPTIONS', 'PATCH', 'PUT', 'DELETE']) {
    const [code, h, b] = await send(method)
    console.log(method, code, h.allow || '-', b.length)
  }
  console.log('unmatched', (await send('GET', undefined, '/missing'))[0])
} finally {
  server.stdin.end()
  const [code, signal] = await exit
  clearTimeout(timer)
  console.log('exit', code, signal)
  assert.equal(code, 0)
}
