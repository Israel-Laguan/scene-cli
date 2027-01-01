/** The layers of an actor in Three.js, against what the renderer of scene-cli shows, and against themselves. */
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { after, before, test } from 'node:test'
import { Object3D, Quaternion, Vector3 } from 'three'
import { initSync } from '../pkg/model_tools_browser.js'
import { Actor, type Limb, type ScoreLayer } from '../src/play/actor.ts'
import { creature, files, noTextures, rocketbox, root, untagged, wasm } from './support.ts'

/** Metres and parts of a quaternion. The renderer has 32-bit numbers and Three.js 64-bit ones. */
const CLOSE = 2e-5
/** Shape weights. */
const WEIGHT = 2e-5
/** Of a joint that nothing should move. */
const SAME = 1e-6

type Sample = { seconds: number, joints: Record<string, number[]>, weights: Record<string, number> }
const native = JSON.parse(readFileSync(join(root, 'tests/browser/native.json'), 'utf8')) as
  { layers: Record<ScoreLayer, object>, seed: number } & Record<'acting' | 'holding' | 'winged', Sample[]>
const talk = JSON.parse(readFileSync(join(root, 'crates/ragatta-core/tests/fixtures/performance/talk.json'), 'utf8'))

const actors: Actor[] = []
const load = async (model: string, beside: string[] = []) => {
  const actor = await Actor.load(files(model, beside), noTextures)
  actors.push(actor)
  return actor
}
const avatar = () => load(rocketbox, readdirSync(dirname(rocketbox)).filter(name => name.endsWith('.ktx2')))
before(() => { initSync({ module: readFileSync(wasm) }) })
after(() => actors.forEach(a => a.dispose()))

function placed(actor: Actor, joint: string) {
  const object = actor.joint(joint)
  assert.ok(object, joint)
  actor.scene.updateMatrixWorld(true)
  const [at, turn] = [new Vector3(), new Quaternion()]
  object.matrixWorld.decompose(at, turn, new Vector3())
  if (turn.w < 0) turn.set(-turn.x, -turn.y, -turn.z, -turn.w)
  return [...at.toArray(), ...turn.toArray()]
}
const at = (actor: Actor, joint: string) => new Vector3().fromArray(placed(actor, joint))
function nodes(actor: Actor) {
  const out: Object3D[] = []
  actor.scene.traverse(o => out.push(o))
  return out
}
/** Every node and every weight, to compare two moments. */
const all = (actor: Actor) => [...nodes(actor).map(o => [...o.position.toArray(), ...o.quaternion.toArray()]), Object.values(actor.shapes)]

function compare(actor: Actor, sample: Sample, what: string) {
  let worst = 0
  for (const [joint, want] of Object.entries(sample.joints)) {
    const got = placed(actor, joint)
    // A quaternion with w near 0 can have either sign.
    const flip = got.slice(3).reduce((sum, x, i) => sum + x * want[3 + i]!, 0) < 0 ? -1 : 1
    const off = Math.max(...got.map((x, i) => Math.abs((i < 3 ? x : x * flip) - want[i]!)))
    worst = Math.max(worst, off)
    assert.ok(off < CLOSE, `${what}, ${sample.seconds} s, ${joint}: ${got} instead of ${want}`)
  }
  for (const shape of Object.keys(sample.weights)) assert.ok(shape in actor.shapes, `${what}: ${shape} is missing`)
  for (const [shape, got] of Object.entries(actor.shapes)) {
    const want = sample.weights[shape] ?? 0
    worst = Math.max(worst, Math.abs(got - want))
    assert.ok(Math.abs(got - want) < WEIGHT, `${what}, ${sample.seconds} s, ${shape}: ${got} instead of ${want}`)
  }
  return worst
}

test('hands, face, speech and gaze as layers of their own give the picture of the renderer', async t => {
  const actor = await avatar()
  actor.base('bind')
  for (const [name, score] of Object.entries(native.layers)) actor.play(name as ScoreLayer, score, { seconds: 0 })!.seed = native.seed
  // Backwards and then forwards, because no frame may depend on the one before.
  const off = [...native.acting].reverse().concat(native.acting).map(sample => {
    actor.update(sample.seconds)
    return compare(actor, sample, 'acting')
  })
  t.diagnostic(`largest difference ${Math.max(...off).toExponential(1)}`)
})

test('an arm that holds something is bent as in the renderer', async () => {
  const actor = await avatar()
  actor.base('bind')
  const [sample] = native.holding
  const wrist = sample!.joints['hand.R']!
  const turn = wrist.slice(3) as [number, number, number, number]
  // `reach` brings the palm to a place, and the sample has the wrist. The way between them is always the same in the hand.
  actor.reach('hand.R', [-.2, 1.2, .3], { turn, seconds: 0 })
  actor.update(0)
  const palm = new Vector3(-.2, 1.2, .3).sub(at(actor, 'hand.R'))
  actor.reach('hand.R', new Vector3().fromArray(wrist).add(palm).toArray(), { turn, seconds: 0 })
  actor.update(1)
  for (const joint of ['upper_arm.R', 'forearm.R', 'hand.R']) {
    const [got, want] = [placed(actor, joint), sample!.joints[joint]!]
    assert.ok(new Vector3().fromArray(got).distanceTo(new Vector3().fromArray(want)) < 1e-4, `${joint}: ${got} instead of ${want}`)
    const dot = Math.abs(got.slice(3).reduce((sum, x, i) => sum + x * want[3 + i]!, 0))
    assert.ok(dot > 1 - 1e-6, `${joint} is turned, ${dot}`)
  }
})

test('a clip plays as in the renderer, also after loops and pauses, and on another actor', async t => {
  const winged = await load(creature('winged'))
  assert.equal(winged.made?.converted, true)
  const clip = winged.base('move')!
  let worst = 0
  for (const sample of native.winged) {
    for (const loops of [0, 1, 7]) {
      winged.update(sample.seconds + loops * clip.clock.length)
      worst = Math.max(worst, compare(winged, sample, `winged, loop ${loops}`))
    }
  }
  // Pausing stops the clip and not the actor, and playing goes on from there.
  const sample = native.winged[2]!
  clip.clock.seek(sample.seconds)
  clip.clock.pause()
  for (const now of [20, 21.7, 3]) {
    winged.update(now)
    compare(winged, sample, 'paused')
  }
  clip.clock.play()
  winged.update(3 + native.winged[3]!.seconds - sample.seconds)
  compare(winged, native.winged[3]!, 'after the pause')

  // Of another actor, every control turns as far from its rest as there.
  const actor = await avatar()
  actor.base(actor.borrow(winged, 'move'))
  const rest = Object.keys(sample.joints).filter(name => !name.startsWith('Wing')).map(name => [name, winged.joint(name)!, actor.joint(name)!] as const)
  const turns = () => rest.map(([, ...both]) => both.map(o => o.quaternion.clone()))
  const start = (winged.base(null), winged.update(0), actor.base(null), actor.update(0), turns())
  winged.base('move')
  actor.base('move')
  for (const now of [.3, 1.1, 1.9]) {
    winged.update(now)
    actor.update(now)
    turns().forEach((both, i) => {
      const [there, here] = both.map((turn, k) => turn.multiply(start[i]![k]!.clone().invert()))
      assert.ok(there!.angleTo(here!) < 1e-3, `${rest[i]![0]} at ${now} s`)
    })
  }
  t.diagnostic(`largest difference ${worst.toExponential(1)}`)
})

test('every layer has its own time and leaves nothing behind', async () => {
  const [actor, winged] = [await avatar(), await load(creature('winged'))]
  actor.base(actor.borrow(winged, 'move'))
  actor.update(.4)
  const [plain, later] = [all(actor), (actor.update(.9), all(actor))]
  assert.equal(actor.gesture('L', 'fist', { seconds: 0 }).uses, 'fingers')
  actor.express({ happy: .7 }, { seconds: 0 })
  assert.equal(actor.speak(talk.scores[0].visemes, { loop: true }).supported, true)
  actor.look([.5, 1.5, 2], { seconds: 0 })
  actor.reach('hand.R', [-.2, 1.2, .35], { ball: .04, seconds: 0 })
  const speech = actor.layers.find(l => l.name === 'speech')!
  speech.clock.seek(.4)
  speech.clock.pause()
  actor.update(.4)
  const [walking, mouth] = [all(actor), actor.shapes]
  actor.update(.9)
  assert.notDeepEqual(all(actor), walking)
  for (const name of Object.keys(mouth).filter(n => /viseme|^AK_|^AA_/i.test(n))) assert.equal(actor.shapes[name], mouth[name], name)
  // Switching one off changes only what belongs to it.
  const near = (got: number[][], want: number[][], what: string) => got.forEach((row, i) => row.forEach((x, k) => assert.ok(Math.abs(x - want[i]![k]!) < SAME, `${what}: row ${i}`)))
  actor.update(.4)
  const names = nodes(actor).map(o => o.name)
  const only = (layer: string, mine: (bone: string) => boolean) => {
    const found = actor.layers.find(l => l.name === layer)!
    found.enabled = false
    actor.update(.4)
    const now = all(actor)
    const moved = names.filter((_, i) => now[i]!.some((x, k) => Math.abs(x - walking[i]![k]!) > SAME))
    assert.ok(moved.length > 0 && moved.every(mine), `${layer} moved ${moved}`)
    found.enabled = true
    actor.update(.4)
    near(all(actor), walking, layer)
  }
  only('hand.L', name => /_L_Finger/.test(name))
  only('hand.R', name => /_R_Finger|armR|handR/i.test(name))
  only('gaze', name => /neck|head|Eye/i.test(name))
  // And without all of them, the clip is as it was.
  for (const layer of actor.layers) if (layer.name !== 'base') layer.enabled = false
  for (const [now, want] of [[.4, plain], [.9, later]] as const) {
    actor.update(now)
    near(all(actor), want, 'off')
  }
})

test('a hand keeps its contact when the clip changes, and says when it cannot', async () => {
  const [actor, winged] = [await avatar(), await load(creature('winged'))]
  actor.borrow(winged, 'move')
  const lamp = new Object3D()
  lamp.position.set(-.25, 1.2, .3)
  assert.deepEqual(actor.reach('hand.R', lamp, { ball: .05, seconds: .5 }), { supported: true, uses: 'fingers' })
  const found = () => actor.reached.find(r => r.limb === 'hand.R')!
  actor.update(.25)
  assert.ok(found().missedM > .02)
  for (const clip of ['bind', 'move', null]) {
    actor.base(clip)
    for (const now of [.5, .8, 1.3]) {
      actor.update(now)
      assert.ok(found().missedM < 1e-3 && !found().outOfReach && found().used === 'fingers', `${clip}: ${JSON.stringify(found())}`)
    }
  }
  assert.deepEqual(found().problems, [], 'the wrist is not bent for it')
  // It follows, and stops at the length of the arm.
  lamp.position.x += .05
  actor.update(2)
  assert.ok(found().missedM < 1e-3)
  lamp.position.set(-3, 1.2, .3)
  actor.update(2.1)
  assert.ok(found().outOfReach && found().missedM > 1)
  const arm = ['upper_arm.R', 'forearm.R', 'hand.R'].map(j => at(actor, j))
  assert.ok(arm[1]!.distanceTo(arm[2]!) < .4, 'the arm did not grow')
  const base = (actor.release('hand.R', { seconds: .3 }), actor.update(2.4), all(actor))
  actor.remove('base')
  assert.deepEqual(actor.reached, [])
  const fresh = await avatar()
  fresh.update(2.4)
  base.forEach((row, i) => row.forEach((x, k) => assert.ok(Math.abs(x - all(fresh)[i]![k]!) < SAME)))
})

test('wings fly their own clip or their own bend while the body does something else', async () => {
  const actor = await load(creature('winged'))
  assert.deepEqual([actor.can('wing.L.0').supported, actor.can('gesture.L').supported, actor.can('speech').supported], [true, false, false])
  actor.base('move')
  actor.update(.3)
  const [leg, wing] = [placed(actor, 'thigh.L'), placed(actor, 'Wing_L_3')]
  // The wings at another time than the legs.
  actor.clip('wings', 'move', { mask: ['wing.L.0', 'wing.R.0'] }).clock.seek(.8)
  actor.update(.3)
  assert.deepEqual(placed(actor, 'thigh.L'), leg)
  assert.notDeepEqual(placed(actor, 'Wing_L_3'), wing)
  actor.remove('wings')
  assert.equal(actor.bend('wing.L.0', { lift: 60 }).supported, true)
  actor.update(.3)
  assert.deepEqual(placed(actor, 'thigh.L'), leg)
  assert.ok(at(actor, 'Wing_L_3').y > wing[1]! + .1, 'the wing goes up')
  assert.equal(actor.bend('tail.0', { sway: 20 }).reason, 'the model has no such part')

  const tailed = await load(creature('tailed'))
  tailed.update(0)
  const tip = tailed.modules.find(m => m.id === 'tail.0')!.joints!.at(-1)!.node.name
  const rest = at(tailed, tip)
  tailed.bend('tail.0', { wave: { sway: 40, hz: 1 } })
  const swings = [.25, .75].map(now => (tailed.update(now), at(tailed, tip).x - rest.x))
  assert.ok(swings[0]! * swings[1]! < 0, `${swings}`)
})

test('of two masks for one joint the later one wins, and somebody can see it', async () => {
  const actor = await load(creature('winged'))
  actor.clip('one', 'move', { mask: ['wing.L.0'] }).clock.pause()
  const two = actor.clip('two', 'move', { mask: ['Wing_L_1/*', 'Wing_R_1'] })
  two.clock.seek(.8)
  actor.update(0)
  assert.deepEqual(actor.conflicts.map(c => c.joint), ['Wing_L_1', 'Wing_L_2'])
  assert.deepEqual(actor.conflicts[0]!.layers, ['one', 'two'])
  const both = placed(actor, 'Wing_L_2')
  actor.remove('one')
  actor.update(0)
  assert.deepEqual(placed(actor, 'Wing_L_2'), both)
  // An additive clip counts from the rest pose, so half of it twice is all of it.
  two.enabled = false
  const angle = () => at(actor, 'Wing_L_2').sub(at(actor, 'Wing_L_1')).normalize()
  actor.clip('whole', 'move', { mask: ['wing.L.0'] }).clock.seek(.8)
  actor.update(0)
  const whole = angle()
  actor.remove('whole')
  for (const half of ['a', 'b']) actor.clip(half, 'move', { mask: ['wing.L.0'], additive: true, weight: .5 }).clock.seek(.8)
  actor.update(0)
  assert.ok(angle().distanceTo(whole) < 1e-5)
  assert.deepEqual(actor.conflicts, [])
  assert.throws(() => actor.clip('x', 'move', { mask: ['tail.0'] }), /no joint or module “tail.0”/)
  assert.throws(() => actor.base('run'), /This model has move/)
})

test('a hand without fingers takes things with its wrist', async () => {
  const actor = await load(creature('ogre_bare_fingers'))
  const answer = actor.reach('hand.L', [.4, 1.3, .3], { ball: .05, seconds: 0 })
  assert.deepEqual([answer.supported, answer.uses], [true, 'wrist'])
  assert.match(answer.reason!, /no skin follows/)
  const refused = actor.gesture('L', 'fist')
  assert.equal(refused.supported, false)
  actor.update(0)
  assert.deepEqual(actor.reached.map(r => [r.limb, r.used, r.missedM < 1e-3]), [['hand.L' as Limb, 'wrist', true]])
  assert.equal(actor.made!.repairs[0]!.module, 'hand.L')
  assert.equal(actor.reach('foot.L', [.2, .25, .2], { seconds: 0 }).uses, 'ankle')
  actor.update(0)
  assert.ok(actor.reached.find(r => r.limb === 'foot.L')!.missedM < 1e-3)
})

test('the talk scene of Il Teatrino plays, and a grip of a score is refused', async () => {
  const actor = await avatar()
  const score = talk.scores[0]
  actor.play('score', score, { seconds: 0 })
  const seen = new Set<string>()
  for (let now = 0; now < 4; now += .1) {
    actor.update(now)
    Object.entries(actor.shapes).filter(([, w]) => w > .3).forEach(([n]) => seen.add(n))
  }
  assert.ok(seen.size >= 5, `${[...seen]}`)
  assert.throws(() => actor.play('score', { version: 3, grip: { path: 'a.glb', half: [1, 1, 1], R: [0, 0, 0], position: [0, 1, 0] } }), /use a contact/)
})

/** A model with another JSON part. `add` puts bytes into its buffer and says where. */
function changed([first, ...others]: [string, Uint8Array<ArrayBuffer>][], change: (doc: any, add: (bytes: ArrayBufferLike) => number) => void): [string, Uint8Array<ArrayBuffer>][] {
  const [name, data] = first!
  const glb = Buffer.from(data)
  const end = 20 + glb.readUInt32LE(12)
  const doc = JSON.parse(glb.subarray(20, end).toString())
  let bin = Buffer.from(glb.subarray(end + 8))
  change(doc, bytes => {
    const at = bin.length
    bin = Buffer.concat([bin, Buffer.from(bytes)])
    doc.buffers[0].byteLength = bin.length
    return at
  })
  let json = Buffer.from(JSON.stringify(doc))
  json = Buffer.concat([json, Buffer.alloc((4 - json.length % 4) % 4, ' ')])
  const words = (...all: number[]) => Buffer.from(new Uint32Array(all).buffer)
  return [[name, new Uint8Array(Buffer.concat([words(0x46546c67, 2, 28 + json.length + bin.length, json.length, 0x4e4f534a), json, words(bin.length, 0x4e4942), bin]))], ...others]
}
const avatarFiles = () => files(rocketbox, readdirSync(dirname(rocketbox)).filter(name => name.endsWith('.ktx2')))
const open = async (from: [string, Uint8Array<ArrayBuffer>][]) => {
  const actor = await Actor.load(from, noTextures)
  actors.push(actor)
  return actor
}

test('a gaze follows its own target, and a hand to where this frame brings it', async () => {
  const actor = await avatar()
  const look = (object: string) => ({ version: 3, look: [{ frame: 0, at: { object }, head: 1 }] })
  const facing = () => new Vector3(0, 0, 1).applyQuaternion(new Quaternion().fromArray(placed(actor, 'head').slice(3))).x
  // Both scores call their target the same.
  const [left, right] = [[2, 1.6, 2], [-2, 1.6, 2]] as const
  const one = (at: readonly [number, number, number]) => {
    actor.play('score', look('target'), { targets: { target: at }, seconds: 0 })
    actor.update(1)
    return facing()
  }
  const [toLeft, toRight] = [one(left), one(right)]
  assert.ok(toLeft > .2 && toRight < -.2, `${toLeft}, ${toRight}`)
  one(left)
  actor.play('gaze', look('target'), { targets: { target: right }, seconds: 0 })!.weight = .5
  actor.update(1)
  assert.ok(Math.abs(facing()) < Math.min(toLeft, -toRight) / 2, `${facing()} is not between ${toLeft} and ${toRight}`)

  const second = await avatar()
  second.reach('hand.R', [-.5, 1.3, .3], { seconds: 0 })
  second.look(second.joint('hand.R')!, { head: 1, seconds: 0 })
  second.update(2)
  const first = all(second)
  second.update(2)
  first.forEach((row, i) => row.forEach((x, k) => assert.ok(Math.abs(x - all(second)[i]![k]!) < SAME, `row ${i}`)))
  const eye = at(second, 'head').add(new Vector3(0, .08, 0))
  const way = at(second, 'hand.R').sub(eye).normalize()
  const front = new Vector3(0, 0, 1).applyQuaternion(new Quaternion().fromArray(placed(second, 'head').slice(3)))
  assert.ok(front.x < -.3 && way.x < -.3, `${front.toArray()} to ${way.toArray()}`)
})

test('a score of version 1 looks with its eyes', async () => {
  const actor = await avatar()
  const eyes = (x: number) => {
    actor.play('score', { version: 1, gaze: [x, 1.5, 2] }, { seconds: 0 })
    actor.update(0)
    return Object.values(actor.shapes)
  }
  const [a, b] = [eyes(1.5), eyes(-1.5)]
  assert.ok(a.some((w, i) => Math.abs(w - b[i]!) > .3), 'the shapes of the eyes follow the target')
})

test('half of an additive clip on a joint that is turned at rest is half of its way', async () => {
  const rest = new Quaternion(0, 0, .5, Math.sqrt(.75))
  const actor = await open(changed(files(creature('winged')), doc => {
    doc.nodes.push({ name: 'lever', rotation: rest.toArray() })
    doc.scenes[0].nodes.push(doc.nodes.length - 1)
    doc.animations[0].channels.push({ sampler: doc.animations[0].channels[0].sampler, target: { node: doc.nodes.length - 1, path: 'rotation' } })
  }))
  const lever = () => actor.joint('lever')!.quaternion.clone()
  actor.clip('part', 'move', { mask: ['lever'] }).clock.seek(.5)
  actor.update(0)
  const whole = lever()
  actor.clip('part', 'move', { mask: ['lever'], additive: true, weight: .5 }).clock.seek(.5)
  actor.update(0)
  assert.ok(rest.angleTo(whole) > .1)
  assert.ok(lever().angleTo(rest.clone().slerp(whole, .5)) < 1e-5, `${lever().toArray()}`)
})

test('the scene that a file starts with acts, and names without a tag are not enough', async () => {
  const second = await open(changed(files(creature('winged')), doc => {
    doc.nodes.push({ name: 'empty' })
    doc.scenes.unshift({ nodes: [doc.nodes.length - 1] })
    doc.scene = 1
  }))
  assert.equal(second.can('wing.L.0').supported, true)
  const plain = await open([['mannequin.glb', untagged()]])
  assert.ok(plain.made, 'it was made into an actor')
  // The joints of this one were turned after its skin was bound, so nothing can make an actor of it again. It must not act without fingers.
  await assert.rejects(Actor.load(changed(avatarFiles(), doc => { for (const part of [...doc.scenes, ...doc.nodes]) delete part.extras }), noTextures), error => /bind pose/.test(String(error)))
  // A skin can leave out its bind matrices, here one that belongs to no hand.
  const skins = await open(changed(avatarFiles(), doc => {
    const mesh = doc.meshes.length
    doc.meshes.push(structuredClone(doc.meshes[0]))
    delete doc.meshes[mesh].extras
    doc.meshes[mesh].primitives.forEach((p: any) => delete p.targets)
    const { inverseBindMatrices: _, ...skin } = doc.skins[0]
    doc.skins.push(skin)
    doc.nodes.push({ name: 'other', mesh, skin: doc.skins.length - 1 })
    doc.scenes[0].nodes.push(doc.nodes.length - 1)
  }))
  assert.equal(skins.can('grip.L').uses, 'fingers')
})

test('a body that nobody recognizes is refused with the reason', async () => {
  const strange = changed([['mannequin.glb', untagged()]], doc => doc.nodes.forEach((n: any, i: number) => { if (n.mesh === undefined) n.name = `thing ${i}` }))
  await assert.rejects(Actor.load(strange, noTextures), error => /no joint for .*hand\.L/.test(String(error)) && /scene-cli rig/.test(String(error)))
})

test('materials that Three.js does not know are not passed over in silence', async () => {
  assert.equal((await open(files(creature('ogre')))).untextured, false)
  const made = async (name: string, required: boolean) => (await open(changed(files(creature('ogre')), doc => {
    doc.extensionsUsed = [name]
    if (required) doc.extensionsRequired = [name]
    doc.materials[0].extensions = { [name]: {} }
  }))).untextured
  assert.equal(await made('KHR_materials_pbrSpecularGlossiness', true), true)
  assert.equal(await made('KHR_materials_pbrSpecularGlossiness', false), true)
  for (const known of ['KHR_materials_unlit', 'KHR_materials_clearcoat']) assert.equal(await made(known, false), false, known)
})

test('a mesh below another mesh has a face of its own', async () => {
  const actor = await open(changed(avatarFiles(), (doc, add) => {
    const parent = doc.nodes.findIndex((n: any) => n.mesh !== undefined)
    // The same face once more, and a clip that moves only this one.
    const mesh = doc.meshes.length
    doc.meshes.push(structuredClone(doc.meshes[doc.nodes[parent].mesh]))
    // With one primitive, it is a mesh and not a group.
    doc.meshes[mesh].primitives.length = 1
    doc.nodes.push({ name: 'mask', mesh })
    ;(doc.nodes[parent].children ??= []).push(doc.nodes.length - 1)
    const count = doc.meshes[mesh].primitives[0].targets.length
    const values = new Float32Array(2 + 2 * count)
    values.set([0, 1])
    values[2] = values[2 + count] = .7
    const start = add(values.buffer)
    const view = (byteOffset: number, byteLength: number) => doc.bufferViews.push({ buffer: 0, byteOffset: start + byteOffset, byteLength }) - 1
    const input = doc.accessors.push({ bufferView: view(0, 8), componentType: 5126, count: 2, type: 'SCALAR', min: [0], max: [1] }) - 1
    const output = doc.accessors.push({ bufferView: view(8, 8 * count), componentType: 5126, count: 2 * count, type: 'SCALAR' }) - 1
    doc.animations.push({ name: 'mask', samplers: [{ input, output }], channels: [{ sampler: 0, target: { node: doc.nodes.length - 1, path: 'weights' } }] })
  }))
  actor.base('mask')
  actor.update(.5)
  const first = new Map<boolean, number[]>([[true, []], [false, []]])
  actor.scene.traverse(o => {
    if (!('morphTargetInfluences' in o) || !o.morphTargetInfluences) return
    let above: Object3D | null = o
    while (above && above.name !== 'mask') above = above.parent
    first.get(above !== null)!.push((o.morphTargetInfluences as number[])[0]!)
  })
  assert.ok(first.get(true)!.length > 0 && first.get(true)!.every(w => Math.abs(w - .7) < 1e-6), `the mask: ${first.get(true)}`)
  assert.ok(first.get(false)!.length > 0 && first.get(false)!.every(w => w === 0), `the face: ${first.get(false)}`)
})

test('eyes follow a thing on the head after another layer turned it', async () => {
  const eyes = async (at: object, targets: Record<string, [number, number, number]>) => {
    const actor = await avatar()
    actor.play('score', { version: 3, look: [{ frame: 0, at, head: 1 }] }, { targets, seconds: 0 })
    const marker = new Object3D()
    marker.position.set(.3, .1, 1)
    actor.joint('head')!.add(marker)
    actor.look(marker, { head: 0, seconds: 0 })
    actor.update(1)
    return Object.values(actor.shapes)
  }
  const place: [number, number, number] = [2, 1.6, 1]
  // The same place, once by its name and once by its numbers.
  const [named, plain] = [await eyes({ object: 'lamp' }, { lamp: place }), await eyes(place, {})]
  named.forEach((w, i) => assert.ok(Math.abs(w - plain[i]!) < 1e-4, `shape ${i}: ${w} and ${plain[i]}`))
})
