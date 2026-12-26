import { nextTestSetup } from 'e2e-utils'
import stripAnsi from 'strip-ansi'

// @force-gate turbopack && !deploy
describe('native Blood build diagnostics', () => {
  const route = 'app/api/route.blood'
  const config = 'next.config.js'
  const { next } = nextTestSetup({
    skipStart: true,
    files: {
      [config]: 'module.exports = { experimental: { bloodRoutes: true } }',
      [route]: 'namespace invalid\n\npub fn GET() -> u8 { 1 }\n',
    },
  })

  async function failedBuild() {
    const result = await next.runCommand(['build', '--turbopack'])
    expect(result.exitCode).not.toBe(0)
    return stripAnsi(result.cliOutput)
  }

  it('requires explicit opt-in before compiling', async () => {
    await next.patchFile(config, 'module.exports = {}', async () => {
      expect(await failedBuild()).toContain(
        'route.blood requires experimental.bloodRoutes: true'
      )
    })
  })

  it('diagnoses mixed JavaScript and Blood endpoints', async () => {
    await next.patchFile(
      'app/api/route.ts',
      'export function GET() { return new Response() }',
      async () => {
        const output = await failedBuild()
        expect(output).toContain('Conflicting App Router handlers')
        expect(output).toContain('route.blood')
        expect(output).toContain('route.ts')
      }
    )
  })

  it('reports incorrect signatures against the originating route', async () => {
    const output = await failedBuild()
    expect(output).toContain('Unable to compile route.blood')
    expect(output).toContain('app/api')
    expect(output).toContain('blood check failed')
  }, 180000)
})
