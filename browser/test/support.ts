/** Models that the tests share. */
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { after } from 'node:test'
import { Texture } from 'three'
import type { KTX2Loader } from 'three/addons/loaders/KTX2Loader.js'

// The loader of Three.js expects a browser or a worker.
globalThis.self ??= globalThis as unknown as typeof self

export const root = join(import.meta.dirname, '../..')
export const wasm = join(import.meta.dirname, '../pkg/model_tools_browser_bg.wasm')
export const mannequin = join(root, 'tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb')
export const rocketbox = join(root, 'tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb')

export function temporary() {
  const folder = mkdtempSync(join(tmpdir(), 'scene-cli-'))
  after(() => rmSync(folder, { recursive: true }))
  return folder
}

/** A model and the files beside it, with names relative to it. */
export const files = (model: string, beside: string[] = []) =>
  [basename(model), ...beside].map((name): [string, Uint8Array<ArrayBuffer>] => [name, new Uint8Array(readFileSync(join(dirname(model), name)))])

/** The mannequin without its tag, so that it can be converted again. */
export function untagged() {
  const glb = readFileSync(mannequin)
  const end = 20 + glb.readUInt32LE(12)
  const doc = JSON.parse(glb.subarray(20, end).toString())
  for (const part of [...doc.scenes, ...doc.nodes]) delete part.extras
  const json = Buffer.from(JSON.stringify(doc))
  json.copy(glb.fill(' ', 20, end), 20)
  return new Uint8Array(glb)
}

export const creature = (name: string) => join(root, `tests/assets/models/creatures/${name}.glb`)

/** Node has no pictures, and the joints do not need them. */
export const noTextures = { load: (_: string, done: (t: Texture) => void) => done(new Texture()) } as unknown as KTX2Loader
