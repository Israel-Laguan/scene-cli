/** The page talks to the tools only through `run`, so these tests do too: with the real worker, in a thread of its own. */
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { dirname } from 'node:path'
import { test } from 'node:test'
import { Worker as Thread } from 'node:worker_threads'
import { Source, initSync } from '../pkg/model_tools_browser.js'
import { type Files, run } from '../src/job.ts'
import { files, mannequin, rocketbox, untagged, wasm } from './support.ts'

/** How many workers are running. */
let running = 0

class BrowserWorker {
  onmessage?: (event: { data: unknown }) => void
  onmessageerror?: () => void
  onerror?: () => void
  #thread: Thread

  constructor(url: URL) {
    assert.match(url.pathname, /src\/worker\.ts$/)
    this.#thread = new Thread(new URL('./thread.ts', import.meta.url))
    running++
    this.#thread.on('message', data => this.onmessage?.({ data }))
    this.#thread.on('messageerror', () => this.onmessageerror?.())
    this.#thread.on('error', () => this.onerror?.())
    this.#thread.on('exit', () => running--)
  }

  postMessage(value: unknown) {
    this.#thread.postMessage(value)
  }

  terminate() {
    void this.#thread.terminate()
  }
}
Object.assign(globalThis, { Worker: BrowserWorker })
initSync({ module: readFileSync(wasm) })

async function stopped() {
  for (let i = 0; running && i < 200; i++) await new Promise(done => setTimeout(done, 10))
  assert.equal(running, 0, 'a worker is still running')
}

function same(made: Files, expected: Files) {
  assert.deepEqual(made.map(([name]) => name), expected.map(([name]) => name))
  made.forEach(([name, bytes], i) => assert.ok(Buffer.from(bytes).equals(expected[i]![1]), `${name} differs`))
}

/** What the module makes without a worker, the model first. */
function direct(model: Files, make: (source: Source) => ReturnType<Source['optimize']>): Files {
  using source = new Source(...model[0]!)
  for (const file of model.slice(1)) source.add(...file)
  using output = make(source)
  return output.names().map((name, i): Files[0] => [name, output.bytes(i) as Uint8Array<ArrayBuffer>]).reverse()
}

test('opening reads only the files that the model names', async () => {
  const [model, ...textures] = files(rocketbox, readdirSync(dirname(rocketbox)).filter(name => name.endsWith('.ktx2'))) as [Files[0], ...Files]
  const beside = new Map([...textures, ['private.txt', new Uint8Array(3)] as Files[0]].map(([name, bytes]) => [name, new File([bytes], name)]))
  const opened = await run([model], { kind: 'open', beside })
  assert.equal(opened.refused, undefined)
  assert.equal(opened.controls.length, 17)
  assert.deepEqual(opened.files.map(([name]) => name).sort(), [model[0], ...textures.map(([name]) => name)].sort())
  using source = new Source(...model)
  for (const file of textures) source.add(...file)
  assert.equal(opened.summary, JSON.parse(source.inspect()).summary)
  await stopped()
})

test('a model that cannot be converted still opens with its report', async () => {
  const model = new TextEncoder().encode(JSON.stringify({ asset: { version: '2.0' }, scenes: [{ nodes: [0] }], nodes: [{ children: [0] }] }))
  const opened = await run([['loop.gltf', model]], { kind: 'open', beside: new Map() })
  assert.ok(opened.summary)
  assert.ok(opened.refused)
  assert.deepEqual(opened.joints, [])
})

test('the page keeps its bytes, and a job after a failed one gives the same result', async () => {
  const model: Files = [['actor.glb', untagged()]]
  const before = Buffer.from(model[0]![1])
  await assert.rejects(run(model, { kind: 'canonicalize', map: ['tail=#1'] }), { message: 'tail=#1 is not CONTROL=NODE' })
  await assert.rejects(run([['actor.glb', new Uint8Array(40)]], { kind: 'canonicalize', map: [] }))
  await assert.rejects(run(files(rocketbox), { kind: 'optimize', profile: 'background', simplify: false }), /needs the file .*\.ktx2/)

  const actor = await run(model, { kind: 'canonicalize', map: [] })
  assert.equal(actor.joints?.length, 17)
  same(actor.files, direct(model, source => source.canonicalize([])))
  // The page optimizes the actor that it got from the job before.
  const small = await run(actor.files, { kind: 'optimize', profile: 'cinematic', simplify: true })
  same(small.files, direct(actor.files, source => source.optimize('cinematic', true)))
  assert.ok(small.files[0]![1].length < actor.files[0]![1].length)
  assert.ok(before.equals(model[0]![1]), 'the model of the page changed')
  await stopped()
})

test('a new job ends the one before it', async () => {
  const model = files(mannequin)
  const first = assert.rejects(run(model, { kind: 'optimize', profile: 'lossless', simplify: false }), /Another job took over/)
  const second = await run(model, { kind: 'optimize', profile: 'midground', simplify: false })
  await first
  same(second.files, direct(model, source => source.optimize('midground', false)))
  await stopped()
})
