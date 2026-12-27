import { spawn } from 'child_process'
import { randomBytes } from 'crypto'
import { once } from 'events'
import { join } from 'path'
import { createInterface } from 'readline'
import { nextTestSetup } from 'e2e-utils'
import { retry } from 'next-test-utils'

// @force-gate turbopack && !deploy
describe('native-route-blood', () => {
  const { next, isNextDev, isNextStart } = nextTestSetup({
    files: __dirname,
    env: { WATCHPACK_POLLING: '50' },
  })

  it('uses the router match and removes untrusted dispatch fields', async () => {
    const res = await next.fetch('/users/a%20b?key=one&key=two', {
      headers: {
        'x-next-internal-blood-method': 'POST',
        'x-next-internal-blood-token': 'forged',
        'x-next-internal-blood-params': '{}',
        'x-next-internal-blood-dispatch': 'DELETE',
      },
    })
    expect(res.status).toBe(200)
    expect(res.headers.get('x-query')).toBe('key=one&key=two')
    expect(res.headers.get('x-helper')).toBe('v1')
    expect(res.headers.get('x-method')).toBe('GET')
    expect(res.headers.get('x-token')).toBe('')
    expect(await res.json()).toEqual({ id: 'a b' })
  }, 180000)

  it('keeps concurrent binary payloads and repeated response fields separate', async () => {
    await Promise.all(
      Array.from({ length: 8 }, async (_, i) => {
        const body = Buffer.from([0, i, 255, 13, 10])
        const res = await next.fetch('/users/x', {
          method: 'POST',
          headers: { 'x-test': String(i) },
          body,
        })
        expect(res.status).toBe(201)
        expect(res.headers.get('x-echo')).toBe(String(i))
        expect(res.headers.get('set-cookie')).toContain('a=1')
        expect(res.headers.get('set-cookie')).toContain('b=2')
        expect(Buffer.from(await res.arrayBuffer())).toEqual(body)
      })
    )
  })

  it('applies the proxy exactly once for config and proxy rewrites', async () => {
    for (const [url, id] of [
      ['/via/config', 'config'],
      ['/proxy-target', 'proxy'],
    ]) {
      const res = await next.fetch(url + '?a=1&a=2')
      expect(res.status).toBe(200)
      expect(res.headers.get('x-proxy-count')).toBe('1')
      expect(res.headers.get('x-query')).toBe('a=1&a=2')
      expect(await res.json()).toEqual({ id })
    }
  }, 180000)

  it('replays binary uploads and corrects the copied length after truncation', async () => {
    // Bound the upload itself, excluding cold compilation.
    expect((await next.fetch('/via/upload')).status).toBe(200)
    for (const size of [4096, 128 * 1024]) {
      const body = Buffer.alloc(size, Buffer.from([0, 255, 13, 10]))
      const res = await next.fetch('/via/upload', {
        method: 'POST',
        body,
        signal: AbortSignal.timeout(10_000),
      })
      expect(res.status).toBe(201)
      expect(res.headers.get('x-proxy-count')).toBe('1')
      const bytes = Buffer.from(await res.arrayBuffer())
      expect(res.headers.get('x-length')).toBe(String(bytes.length))
      expect(bytes.length).toBeLessThanOrEqual(64 * 1024)
      if (size === 4096) expect(bytes.length).toBe(size)
      expect(bytes.equals(body.subarray(0, bytes.length))).toBe(true)
    }
  }, 180000)

  it('implements automatic methods and ignores declarations in helpers', async () => {
    const head = await next.fetch('/users/x', { method: 'HEAD' })
    expect(head.status).toBe(200)
    expect(head.headers.get('x-method')).toBe('HEAD')
    expect(await head.text()).toBe('')
    const options = await next.fetch('/users/x', { method: 'OPTIONS' })
    expect(options.status).toBe(204)
    expect(options.headers.get('allow')).toBe('GET, HEAD, OPTIONS, POST')
    expect((await next.fetch('/users/x', { method: 'DELETE' })).status).toBe(
      405
    )
  })

  it('selects a second handler with catch-all params and explicit OPTIONS', async () => {
    const res = await next.fetch('/files/a/b%20c')
    expect(res.status).toBe(202)
    expect(await res.json()).toEqual({ path: ['a', 'b c'] })
    expect((await next.fetch('/files/a', { method: 'OPTIONS' })).status).toBe(
      200
    )
  }, 180000)

  it('coexists with Go and TypeScript', async () => {
    expect(await (await next.fetch('/js')).json()).toEqual({
      language: 'TypeScript',
    })
    expect(await (await next.fetch('/golang')).text()).toBe('Go')
  }, 180000)

  if (isNextDev) {
    it('rebuilds a changed sibling', async () => {
      const file = 'app/(items)/users/[id]/helper.blood'
      await next.patchFile(file, (source) => source.replace('v1', 'v2'))
      await retry(async () => {
        expect((await next.fetch('/users/x')).headers.get('x-helper')).toBe(
          'v2'
        )
      })
    }, 180000)
  }
  if (isNextStart) {
    it('authenticates before dispatch and exits on stdin EOF', async () => {
      const manifest = JSON.parse(
        await next.readFile('.next/server/app-paths-manifest.json')
      )
      const descriptor = JSON.parse(
        await next.readFile(
          '.next/server/' + manifest['/files/[...path]/route']
        )
      )
      const token = randomBytes(32).toString('hex')
      const child = spawn(
        join(next.testDir, '.next/server', descriptor.executable),
        [],
        {
          env: { ...process.env, __NEXT_BLOOD_TOKEN: token },
          stdio: ['pipe', 'pipe', 'inherit'],
        }
      )
      const exited = once(child, 'exit')
      const timer = setTimeout(() => child.kill(), 20000)
      try {
        const reader = createInterface({ input: child.stdout })
        const [line] = await Promise.race([
          once(reader, 'line'),
          exited.then(() => {
            throw new Error('Worker exited before readiness')
          }),
        ])
        const prefix = 'NEXT_BLOOD_READY:' + token + ':'
        expect(line.startsWith(prefix)).toBe(true)
        const port = Number(line.slice(prefix.length))
        const request = (auth?: string, route = descriptor.route) =>
          fetch('http://127.0.0.1:' + port + '/next', {
            method: 'POST',
            headers: {
              'x-next-internal-blood-dispatch': 'GET',
              'x-matched-path': route,
              ...(auth && { 'x-next-internal-blood-token': auth }),
            },
          })
        expect((await request()).status).toBe(403)
        expect((await request('0'.repeat(64))).status).toBe(403)
        expect((await request(token, '999')).status).toBe(405)
        expect((await request(token)).status).toBe(202)
        child.stdin.end()
        expect(await exited).toEqual([0, null])
      } finally {
        clearTimeout(timer)
        if (child.exitCode === null) child.kill()
      }
    })

    it('traces a shared worker with distinct route IDs', async () => {
      const manifest = JSON.parse(
        await next.readFile('.next/server/app-paths-manifest.json')
      )
      const paths = ['/(items)/users/[id]/route', '/files/[...path]/route']
      const [a, b] = await Promise.all(
        paths.map(async (page) => {
          const file = '.next/server/' + manifest[page]
          const descriptor = JSON.parse(await next.readFile(file))
          const trace = JSON.parse(await next.readFile(file + '.nft.json'))
          expect(
            trace.files.some((name: string) =>
              name.endsWith(descriptor.executable)
            )
          ).toBe(true)
          return descriptor
        })
      )
      expect(a.executable).toBe(b.executable)
      expect(a.route).not.toBe(b.route)
    })
  }
})
