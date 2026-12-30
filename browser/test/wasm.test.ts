/** The browser module has to make exactly the files that the local commands make. */
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import { test } from 'node:test'
import { type Output, Source, initSync } from '../pkg/model_tools_browser.js'
import { plain } from '../src/names.ts'
import { files, mannequin, rocketbox, root, temporary, untagged, wasm } from './support.ts'

const folder = temporary()
const { memory } = initSync({ module: readFileSync(wasm) })

function source(path: string, beside: string[] = []) {
  const [model, ...others] = files(path, beside)
  const loaded = new Source(...model!)
  for (const file of others) loaded.add(...file)
  return loaded
}

const command = (name: string, ...args: string[]) =>
  execFileSync('cargo', ['run', '--quiet', '--locked', '-p', 'model-tools', '--bin', name, '--', ...args], { cwd: root, encoding: 'utf8' })

function same(output: Output, directory: string) {
  const written = readdirSync(directory, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => relative(directory, join(f.parentPath, f.name)))
  assert.deepEqual(output.names().sort(), written.sort())
  output.names().forEach((name, i) => assert.ok(readFileSync(join(directory, name)).equals(output.bytes(i)), `${name} differs`))
}

test('inspect gives the same report', () => {
  const textures = readdirSync(dirname(rocketbox)).filter(f => f.endsWith('.ktx2'))
  for (const [model, beside] of [[mannequin, []], [rocketbox, textures]] as const) {
    const [local] = JSON.parse(command('inspect', '--json', model))
    assert.deepEqual(JSON.parse(source(model, [...beside]).inspect()).report, local.report)
  }
})

test('files beside a model are found by their decoded name', () => {
  const image = readFileSync(rocketbox)
  const doc = { asset: { version: '2.0' }, scenes: [{}], buffers: [{ uri: './data.buf', byteLength: 1 }], images: [{ uri: 'maps//foo%2520bar.png' }] }
  const loaded = new Source('hero.gltf', Buffer.from(JSON.stringify(doc)))
  assert.deepEqual(loaded.needs(), ['data.buf', 'maps/foo%20bar.png'])
  assert.deepEqual(['./data.buf', 'maps//foo%2520bar.png', 'maps/./foo%2520bar.png', '100%.png'].map(plain), ['data.buf', 'maps/foo%20bar.png', 'maps/foo%20bar.png', '100%.png'])
  for (const name of loaded.needs()) loaded.add(name, image)
  assert.doesNotMatch(loaded.inspect(), /missing_resource/)
})

test('joints come from the scene that the file selects', () => {
  const doc = { asset: { version: '2.0' }, scene: 1, scenes: [{ nodes: [0] }, { nodes: [1] }], nodes: [{ name: 'Lamp' }, { name: 'Hips' }] }
  const { joints } = JSON.parse(new Source('two.gltf', Buffer.from(JSON.stringify(doc))).joints())
  assert.deepEqual(joints.map((j: { node: number }) => j.node), [1])
})

test('canonicalize writes the same bytes, also with a joint chosen by hand', () => {
  const file = join(folder, 'plain.glb')
  writeFileSync(file, untagged())
  const { controls, joints } = JSON.parse(source(file).joints())
  assert.equal(controls.length, 17)
  const head = joints.find((j: { label: string }) => j.label.includes('"head"')).node
  const map = [`head=#${head}`]
  command('canonicalize', '--map', map[0]!, '--out', folder + '/actor', file)
  same(source(file).canonicalize(map), folder + '/actor')
  assert.throws(() => source(file).canonicalize(['tail=#1']), e => e === 'tail=#1 is not CONTROL=NODE')
})

test('optimize writes the same bytes and copies files beside the model', () => {
  command('optimize', '--profile', 'cinematic', '--simplify', '--out', folder + '/small', mannequin)
  same(source(mannequin).optimize('cinematic', true), folder + '/small')
  // Protected skin seams leave this mesh above the triangle budget of the profile.
  assert.throws(() => source(mannequin).optimize('midground', true), e => /more than the 9007 of this profile/.test(String(e)))

  assert.throws(() => source(rocketbox).optimize('background', false), e => /needs the file .*\.ktx2/.test(String(e)))
  const textures = readdirSync(dirname(rocketbox)).filter(f => f.endsWith('.ktx2'))
  command('optimize', '--profile', 'background', '--out', folder + '/far', rocketbox)
  same(source(rocketbox, textures).optimize('background', false), folder + '/far')
})

test('a refused model leaves its memory and the module usable', () => {
  const expected = source(mannequin).optimize('midground', false).bytes(0)
  const refuse = () => {
    using loaded = source(rocketbox)
    assert.throws(() => loaded.optimize('background', false), e => /needs the file/.test(String(e)))
    assert.throws(() => loaded.optimize('tiny', false), e => e === 'no profile is called tiny')
    using damaged = new Source('damaged.glb', readFileSync(rocketbox).subarray(0, 100_000))
    assert.throws(() => damaged.inspect())
    assert.throws(() => damaged.canonicalize([]))
  }
  for (let i = 0; i < 3; i++) refuse()
  const before = memory.buffer.byteLength
  // Far more bytes than fit in between, if any of them stayed.
  for (let i = 0; i < 100; i++) refuse()
  assert.equal(memory.buffer.byteLength, before)
  assert.ok(Buffer.from(source(mannequin).optimize('midground', false).bytes(0)).equals(expected))

  // The same source works once the missing files are there.
  const textures = files(rocketbox, readdirSync(dirname(rocketbox)).filter(f => f.endsWith('.ktx2'))).slice(1)
  using loaded = source(rocketbox)
  assert.throws(() => loaded.optimize('background', false))
  for (const file of textures) loaded.add(...file)
  assert.ok(loaded.optimize('background', false).names().includes('Female_Adult_01.low.glb'))
})
