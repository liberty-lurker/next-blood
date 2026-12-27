import { NextResponse, type NextRequest } from 'next/server'

export function proxy(req: NextRequest) {
  const headers = new Headers(req.headers)
  headers.set(
    'x-proxy-count',
    String(Number(headers.get('x-proxy-count') || 0) + 1)
  )
  if (req.nextUrl.pathname === '/proxy-target') {
    const url = req.nextUrl.clone()
    url.pathname = '/users/proxy'
    return NextResponse.rewrite(url, { request: { headers } })
  }
  return NextResponse.next({ request: { headers } })
}

export const config = { matcher: ['/via/:path*', '/proxy-target'] }
