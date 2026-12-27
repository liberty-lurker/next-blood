// Observe the actual child without granting the Blood handler process access.
if (process.env.NODE_ENV === 'development') {
  const { subscribe } = require('node:diagnostics_channel')
  const { basename } = require('node:path')
  subscribe('child_process', ({ process: child }) => {
    child.once('spawn', () => {
      const file = basename(child.spawnfile)
      if (!/^blood-[a-f0-9]+(?:\.exe)?$/.test(file)) return
      console.log('started', file, child.pid)
      child.once('exit', (code, signal) => {
        console.log('exited', file, child.pid, code, signal)
      })
    })
  })
}

module.exports = { experimental: { bloodRoutes: true } }
