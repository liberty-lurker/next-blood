import { strict as assert } from 'node:assert'
import { once } from 'node:events'
import { readFileSync, writeFileSync } from 'node:fs'
import http from 'node:http'
import { spawn, execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'

// Use a disposable copy of the pinned netprobe fixture and two fixed slots.
// No application, Next.js, or compiler source is edited.
process.env.BLOOD_OFFLINE = '1'
const original = readFileSync('main.blood', 'utf8')
const fixture = original
  .replace('    fn routes', `    let second: std.sync.Atomic<u8> = std.sync.Atomic.new<u8>(0u8)
    let second_closed: std.sync.Atomic<u8> = std.sync.Atomic.new<u8>(0u8)
    let posted: std.sync.Atomic<u8> = std.sync.Atomic.new<u8>(0u8)
    fn routes`)
  .replace('        b.add(http.Method.Post', `        b.add(http.Method.Get, "/second", 5)?
        b.add(http.Method.Get, "/state", 6)?
        b.add(http.Method.Post`)
  .replace('        if meta.route_id == 1 {', `        if meta.route_id == 5 {
            return .Pull { head: http.ResponseHead.ok(), flight: http.FlightId.new(2) }
        }
        if meta.route_id == 6 {
            let state = closed.load(std.sync.Ordering.Acquire) + 2u8 * second_closed.load(std.sync.Ordering.Acquire) + 4u8 * posted.load(std.sync.Ordering.Acquire)
            return .Reply(http.Response.json(200, state))
        }
        if meta.route_id == 1 {
            posted.store(1, std.sync.Ordering.Release)`)
  .replace('_flight: http.FlightId', 'flight: http.FlightId')
  .replace('        if sent.load', `        if flight.raw() == 2 {
            if second.load(std.sync.Ordering.Acquire) == 0 {
                second.store(1, std.sync.Ordering.Release)
                out.push_str("second")
            }
            return .Wait
        }
        if sent.load`)
  .replace('        if meta.route_id == 3 { closed', `        if meta.route_id == 5 { second_closed.store(1, std.sync.Ordering.Release) }
        if meta.route_id == 3 { closed`)
const binary = resolve(process.platform === 'win32' ? 'overlap.exe' : 'overlap')
try {
  writeFileSync('main.blood', fixture)
  execFileSync('blood', ['build','--release','netprobe.main','-o',binary], {stdio:'inherit'})
} finally {
  writeFileSync('main.blood', original)
}
const server = spawn(binary, [], {stdio:['pipe','pipe','inherit']})
const done = once(server, 'exit')
const timer = setTimeout(() => server.kill(), 25000)
const clients = []
try {
  const [data] = await Promise.race([once(server.stdout,'data'),done.then(() => {throw Error('startup')})])
  const port = Number(data.toString().match(/PORT=(\d+)/)[1])
  const options = {host:'127.0.0.1',port,agent:false}
  async function stream(path, expected) {
    const req = http.get({...options,path})
    clients.push(req)
    const [res] = await once(req,'response')
    const [chunk] = await once(res,'data')
    assert.equal(chunk.toString(),expected)
    assert.equal(res.complete,false)
    return res
  }
  async function state() {
    const req = http.get({...options,path:'/state'})
    const [res] = await once(req,'response')
    assert.equal(res.statusCode,200)
    let bytes = ''
    for await (const chunk of res) bytes += chunk
    return JSON.parse(bytes)
  }
  async function observe(expected) {
    for(let i=0;i<60;i++){
      if(await state()===expected) return
      await delay(50)
    }
    assert.equal(await state(),expected)
  }
  const post = http.request({...options,path:'/probe',method:'POST',headers:{expect:'100-continue','content-length':6}})
  clients.push(post)
  const ready = once(post,'continue')
  post.flushHeaders()
  await ready
  post.write('abc')
  const [a,b] = await Promise.all([stream('/pull','first'),stream('/second','second')])
  assert.equal(await state(),0)
  console.log('two distinct partial responses and a fast GET while upload remains incomplete')
  a.destroy()
  await observe(1)
  assert.equal(b.destroyed,false)
  console.log('first close observed in isolation')
  const response = once(post,'response')
  post.end('def')
  const [res] = await response
  assert.equal(res.statusCode,201)
  let body = ''
  for await(const part of res) body += part
  assert.equal(body,'abcdef')
  await observe(5)
  b.destroy()
  await observe(7)
  console.log('completed upload echoed and second close observed independently')
} finally {
  for(const client of clients) client.destroy()
  server.stdin.end()
  const [code] = await done
  clearTimeout(timer)
  assert.equal(code,0)
}
