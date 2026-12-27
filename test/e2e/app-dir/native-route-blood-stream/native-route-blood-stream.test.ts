import { nextTestSetup } from 'e2e-utils'
import { retry } from 'next-test-utils'
import { once } from 'events'
import { request, type IncomingMessage } from 'http'
import { setTimeout as delay } from 'timers/promises'

// @force-gate turbopack && !deploy
describe('Blood response streaming', () => {
  const { next } = nextTestSetup({ files: __dirname })
  const clients = new Set<IncomingMessage>()

  afterEach(() => {
    for (const client of clients) client.destroy()
    clients.clear()
  })

  function open(path: string, id: string) {
    return new Promise<IncomingMessage>((resolve, reject) => {
      const req = request(
        next.url + path,
        { headers: { 'x-id': id }, agent: false },
        (res) => {
          clients.add(res)
          resolve(res)
        }
      )
      req.once('error', reject)
      req.end()
    })
  }

  async function partial(id: string) {
    const res = await open('/feed', id)
    expect(res.statusCode).toBe(201)
    expect(res.headers['content-type']).toBe('application/octet-stream')
    const [chunk] = await once(res, 'data')
    expect(chunk.toString()).toBe(id)
    expect(res.complete).toBe(false)
    return res
  }

  function closed(id: string, reason: string, steps: number) {
    return retry(async () => {
      expect(next.cliOutput).toContain(
        'close ' + id + ' StreamCloseReason.' + reason + ' ' + steps
      )
    })
  }

  it('delivers early bytes and closes only the disconnected producer', async () => {
    const [one, two] = await Promise.all([partial('one'), partial('two')])
    one.destroy()
    await closed('one', 'PeerClosed', 1)
    expect(next.cliOutput).not.toContain('close two ')
    expect(two.destroyed).toBe(false)
    const ping = await next.fetch('/feed', { method: 'POST' })
    expect(await ping.text()).toBe('ok')
    two.destroy()
    await closed('two', 'PeerClosed', 1)
    for (const id of ['one', 'two']) {
      expect(next.cliOutput.split('close ' + id + ' ')).toHaveLength(2)
    }
  }, 180000)

  it('resumes a waiting producer without another request and finishes cleanly', async () => {
    const end = await open('/feed', 'end')
    let body = ''
    for await (const chunk of end) body += chunk
    expect(body).toBe('end-done')
    expect(end.complete).toBe(true)
    await closed('end', 'Closed', 1)
  })

  it('never pulls a body for HEAD falling back to GET', async () => {
    const head = await next.fetch('/feed', {
      method: 'HEAD',
      headers: { 'x-id': 'head' },
    })
    expect(head.status).toBe(201)
    expect(await head.text()).toBe('')
    await closed('head', 'Closed', 0)
  })

  it('reports producer aborts as a truncated response and remains usable', async () => {
    const aborted = await open('/feed', 'abort')
    const consume = async () => {
      let length = 0
      for await (const chunk of aborted) length += chunk.length
      return length
    }
    await expect(consume()).rejects.toThrow()
    expect(aborted.complete).toBe(false)
    await closed('abort', 'IoError', 5)
    expect(await (await next.fetch('/feed', { method: 'POST' })).text()).toBe(
      'ok'
    )
  })

  it('preserves binary data for a paused reader and a second state type', async () => {
    const res = await open('/bytes', 'binary')
    expect(res.statusCode).toBe(200)
    res.pause()
    await delay(100)
    const blocks: Buffer[] = []
    for await (const chunk of res) blocks.push(chunk)
    expect(res.complete).toBe(true)
    const expected = Buffer.concat(
      Array.from({ length: 256 }, (_, i) => Buffer.alloc(8192, i))
    )
    expect(Buffer.concat(blocks).equals(expected)).toBe(true)
    await retry(async () => {
      expect(next.cliOutput).toContain('payload StreamCloseReason.Closed 256')
    })
  }, 180000)
})
