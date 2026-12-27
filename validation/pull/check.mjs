import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { once } from 'node:events'
import http from 'node:http'
import { resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
const token = randomBytes(32).toString('hex')
const worker = spawn(resolve(process.argv[2]), [], {env:{...process.env,__NEXT_BLOOD_TOKEN:token}})
const exit = once(worker,'exit')
const timer = setTimeout(()=>worker.kill(),30000)
let output=''
worker.stderr.on('data', data=> {output+=data;process.stdout.write(data)})
const clients=[]
try {
 const [line]=await Promise.race([once(worker.stdout,'data'),exit.then(()=>{throw Error('early exit')})])
 const port=Number(line.toString().split(':').pop())
 assert(port>0 && port<=65535)
 function get(id,method='POST',dispatch='GET') {
  const req=http.request({hostname:'127.0.0.1', port, method, path:'/next',agent:false,headers:{'x-id':id,'x-next-internal-blood-token':token,'x-next-internal-blood-dispatch':dispatch,'x-matched-path':'0'}})
  clients.push(req)
  const p=once(req,'response').then(([res])=>res)
  req.end()
  return p
 }
 async function open(id) {
  const res=await get(id)
  assert.equal(res.statusCode,201)
  const [chunk]=await once(res,'data')
  assert.equal(chunk.toString(),id)
  assert.equal(res.complete,false)
  return res
 }
 async function closed(id) {
  for(let i=0;i<90&&!output.includes('close '+id+' ');i++) await delay(40)
  assert(output.includes('close '+id+' '),id)
 }
 const upload=http.request({hostname:'127.0.0.1',port,method:'POST',path:'/next',agent:false,headers:{'expect':'100-continue','content-length':'6','x-next-internal-blood-token':token,'x-next-internal-blood-dispatch':'POST','x-matched-path':'0'}})
 clients.push(upload)
 const ready=once(upload,'continue')
 upload.flushHeaders()
 await ready
 upload.write('abc')
 const [a,b]=await Promise.all([open('one'),open('two')])
 a.destroy()
 await closed('one')
 assert(!output.includes('close two '))
 const head=await get('head','HEAD')
 assert.equal(head.statusCode,201)
 head.resume()
 await closed('head')
 assert.match(output,/close head .*Closed 0/)
 const end=await get('end')
 let text=''
 for await(const chunk of end) text+=chunk
 assert.equal(text,'end-done')
 assert(end.complete)
 await closed('end')
 const abort=await get('abort')
 await assert.rejects(async()=>{for await(const _chunk of abort){} })
 await closed('abort')
 assert(!output.includes('POST entered'))
 const response=once(upload,'response')
 upload.end('def')
 const [normal]=await response
 let received=''
 for await(const chunk of normal)received+=chunk
 assert.equal(received,'abcdef')
 console.log('PIPE probe: the exchange waited for all six bytes before invoking the handler')
 assert.equal(normal.statusCode,200)
 normal.resume()
 assert(!b.destroyed)
 b.destroy()
 await closed('two')
 assert.equal(output.split('close ').length-1,5)
 console.log('PASS early bytes, concurrency, HEAD suppression, clean end, abort, independent disconnects and buffered POST')
} finally {
 for(const c of clients)c.destroy()
 worker.stdin.end()
 const [code]=await exit
 clearTimeout(timer)
 assert.equal(code,0)
}
