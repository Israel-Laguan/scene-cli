/** Runs `src/worker.ts` in a thread of Node with the few parts of a browser worker that it uses. */
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { parentPort } from 'node:worker_threads'

const scope = { onmessage: (_: { data: unknown }) => {}, postMessage: (value: unknown, options?: { transfer: ArrayBuffer[] }) => parentPort!.postMessage(value, options?.transfer) }
const file = async (url: URL) => new Response(readFileSync(fileURLToPath(url)), { headers: { 'content-type': 'application/wasm' } })
Object.assign(globalThis, { self: scope, fetch: file })
await import('../src/worker.ts')
parentPort!.on('message', data => scope.onmessage({ data }))
