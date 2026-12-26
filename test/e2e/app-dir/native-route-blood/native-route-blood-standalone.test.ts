import { nextTestSetup } from 'e2e-utils'
import {
  fetchViaHTTP,
  findPort,
  initNextServerScript,
  killApp,
} from 'next-test-utils'
import { promises as fs } from 'fs'
import { dirname, join } from 'path'

// @force-gate turbopack && start
describe('Blood standalone deployment', () => {
  const { next } = nextTestSetup({
    files: {
      'next.config.js':
        "module.exports = { output: 'standalone', experimental: { bloodRoutes: true } }",
      'app/who/[id]/route.blood': `namespace who

pub fn GET(req: http.Request) -> http.Response {
    http.Response.json(200, next.params(req))
}
`,
    },
    skipStart: true,
  })

  it('serves relocated output with no compiler in the server PATH', async () => {
    const result = await next.build()
    expect(result.exitCode).toBe(0)
    expect(result.cliOutput).not.toContain('Failed to copy traced files')
    await next.renameFolder('.next/standalone', 'standalone')
    await next.renameFolder('.next', '.next-original')
    const manifest = await next.readJSON(
      'standalone/.next/server/app-paths-manifest.json'
    )
    const entry = manifest['/who/[id]/route']
    expect(entry).toMatch(/\.blood\.native\.json$/)
    const descriptor = await next.readJSON('standalone/.next/server/' + entry)
    const output = join(next.testDir, 'standalone')
    const metadata = await fs.stat(
      join(output, '.next/server', descriptor.executable)
    )
    if (process.platform !== 'win32') expect(metadata.mode & 0o111).not.toBe(0)
    const port = await findPort()
    const env = { ...process.env }
    delete env.Path
    delete env.BLOOD_PKG_CACHE
    delete env.BLOOD_STD_STORE
    const server = await initNextServerScript(
      join(output, 'server.js'),
      /- Local:/,
      {
        ...env,
        PATH: dirname(process.execPath),
        PORT: String(port),
        HOSTNAME: '127.0.0.1',
      },
      undefined,
      { cwd: output }
    )
    try {
      const response = await fetchViaHTTP(
        'http://127.0.0.1:' + port,
        '/who/relocated'
      )
      expect(response.status).toBe(200)
      expect(await response.json()).toEqual({ id: 'relocated' })
    } finally {
      await killApp(server)
    }
  }, 240000)
})
