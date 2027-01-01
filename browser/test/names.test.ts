/** How the pages find the files of a model in a chosen folder. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { before, test } from 'node:test'
import { Source, initSync } from '../pkg/model_tools_browser.js'
import { beside, isModel } from '../src/names.ts'
import { wasm } from './support.ts'

before(() => { initSync({ module: readFileSync(wasm) }) })

test('a model finds its textures in a subfolder of the chosen folder', () => {
  const chosen = new Map(['ogre/textures/skin one.png', 'ogre/scene.gltf', 'ogre/scene.bin', 'other/scene.bin'].map(path => [path, path]))
  const model = [...chosen.keys()].find(isModel)!
  const around = beside(model, chosen)
  assert.deepEqual([...around.keys()].sort(), ['scene.bin', 'scene.gltf', 'textures/skin one.png'])
  assert.equal(around.get('scene.bin'), 'ogre/scene.bin')
  const doc = { asset: { version: '2.0' }, scenes: [{ nodes: [] }], buffers: [{ uri: 'scene.bin', byteLength: 4 }], images: [{ uri: 'textures/skin%20one.png' }] }
  using source = new Source('scene.gltf', new TextEncoder().encode(JSON.stringify(doc)))
  assert.deepEqual(source.needs().filter(name => !around.has(name)), [])
  // Without a folder, files have only their names.
  assert.deepEqual([...beside('a.glb', new Map([['a.glb', 1], ['b.png', 2]])).keys()], ['a.glb', 'b.png'])
})
