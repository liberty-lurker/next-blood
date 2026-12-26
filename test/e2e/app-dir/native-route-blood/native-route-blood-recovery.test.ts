import { nextTestSetup } from 'e2e-utils'
import { retry } from 'next-test-utils'

// @force-gate dev && turbopack && !deploy
describe('Blood development lifecycle without Go', () => {
  const route = 'app/actions/[[...items]]/route.blood'
  const source = `namespace actions

pub fn PUT(req: http.Request) -> http.Response { http.Response.json(200, next.params(req)) }
pub fn PATCH(req: http.Request) -> http.Response { http.Response.text(200, next.url(req)) }
pub fn DELETE(_req: http.Request) -> http.Response { http.Response.status(204) }
`
  const { next } = nextTestSetup({
    files: {
      'next.config.js':
        'module.exports = { experimental: { bloodRoutes: true } }',
      [route]: source,
      'app/status/route.ts':
        'export function GET() { return new Response("ok") }',
    },
    env: { WATCHPACK_POLLING: '50' },
  })

  it('routes optional segments and preserves the routed URL', async () => {
    const put = (url: string) => next.fetch(url, { method: 'PUT' })
    expect(await (await put('/actions')).json()).toEqual({})
    expect(await (await put('/actions/caf%C3%A9/x')).json()).toEqual({
      items: ['café', 'x'],
    })
    const patch = await next.fetch('/actions/a?x=1', { method: 'PATCH' })
    expect(await patch.text()).toBe('/actions/a?x=1')
    expect((await next.fetch('/actions', { method: 'DELETE' })).status).toBe(
      204
    )
    expect((await next.fetch('/actions')).status).toBe(405)
  }, 180000)

  it('never serves a stale success after an invalid edit and recovers without restart', async () => {
    const request = () => next.fetch('/actions', { method: 'PUT' })
    await next.patchFile(
      route,
      'namespace actions\n\npub fn PUT() -> u8 { 1 }\n'
    )
    await retry(async () => {
      expect((await request()).status).toBe(500)
    }, 30000)
    await next.patchFile(route, source.replace('json(200', 'json(202'))
    await retry(async () => {
      expect((await request()).status).toBe(202)
    }, 30000)
    await next.deleteFile(route)
    await retry(async () => {
      expect((await request()).status).toBe(404)
    }, 30000)
    expect(await (await next.fetch('/status')).text()).toBe('ok')
  }, 240000)
})
