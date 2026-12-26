import {
  createValidFileMatcher,
  findPageFile,
} from 'next/dist/server/lib/find-page-file'
import { getAppPageStaticInfo } from 'next/dist/build/analysis/get-page-static-info'
import { createPagesMapping } from 'next/dist/build/route-discovery'
import { PAGE_TYPES } from 'next/dist/lib/page-types'
import { join } from 'path'

describe('route.blood discovery', () => {
  const matcher = createValidFileMatcher(['tsx', 'ts'], '/app')
  it('recognizes only the App Router convention', () => {
    for (const file of [
      '/app/a/route.blood',
      'app\\users\\[id]\\route.blood',
    ]) {
      expect(matcher.isAppRouterPage(file)).toBe(true)
      expect(matcher.isAppRouterRoute(file)).toBe(true)
    }
    for (const name of ['page', 'helper', 'layout', 'proxy', 'notroute']) {
      expect(matcher.isAppRouterPage('/app/' + name + '.blood')).toBe(false)
    }
    expect(matcher.isPageFile('/pages/api/route.blood')).toBe(false)
  })
  it('maps groups and catch-all segments without extending pageExtensions', async () => {
    const mapped = await createPagesMapping({
      isDev: true,
      pageExtensions: ['tsx', 'ts'],
      pagePaths: ['(group)/[...path]/route.blood'],
      pagesType: PAGE_TYPES.APP,
      pagesDir: '/app',
      appDir: '/app',
      appDirOnly: false,
    })
    expect(mapped['(group)/[...path]/route']).toContain('route.blood')
  })
  it('resolves native files only below app', async () => {
    const root = join(__dirname, '../e2e/app-dir/native-route-blood/app')
    const name = '/files/[...path]/route'
    expect(await findPageFile(root, name, ['ts'], true)).toContain(
      'route.blood'
    )
    expect(await findPageFile(root, name, ['ts'], false)).toBeNull()
  })
  it('rejects webpack and skips JavaScript analysis in Turbopack', async () => {
    const saved = process.env.TURBOPACK
    const info = () =>
      getAppPageStaticInfo({
        pageFilePath: '/app/route.blood',
        nextConfig: {},
        isDev: true,
        page: '/route',
        pageType: PAGE_TYPES.APP,
      })
    try {
      delete process.env.TURBOPACK
      await expect(info()).rejects.toThrow('route.blood requires Turbopack')
      process.env.TURBOPACK = '1'
      await expect(info()).resolves.toMatchObject({
        config: { dynamic: 'force-dynamic' },
      })
    } finally {
      if (saved === undefined) delete process.env.TURBOPACK
      else process.env.TURBOPACK = saved
    }
  })
})
