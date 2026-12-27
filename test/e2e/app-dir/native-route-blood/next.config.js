module.exports = {
  experimental: {
    bloodRoutes: true,
    goRoutes: true,
    proxyClientMaxBodySize: 64 * 1024,
  },
  async rewrites() {
    return [{ source: '/via/:id', destination: '/users/:id' }]
  },
}
