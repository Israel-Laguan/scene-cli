/**
 * A character of which every part has its own time: the body, both hands, the face, the eyes, tails and wings. It needs no server.
 *
 * Every frame starts from the rest pose and goes through the same steps, whatever happened before. A later step has the last word:
 *
 * 1. the base clip
 * 2. more clips, in the order in which they were added, each on its own joints
 * 3. tails, wings and other chains
 * 4. gestures of the fingers
 * 5. contacts: hands, then feet
 * 6. expressions, then speech, which takes the mouth and the jaw
 * 7. gaze: neck and head, then the eyes
 *
 * Steps 4 to 7 are the code of scene-cli itself, as a WebAssembly module. See `docs/browser-acting.md`.
 */
import { type Interpolant, type KeyframeTrack, Matrix4, Mesh, type Object3D, PropertyBinding, Quaternion, Vector3 } from 'three'
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js'
import type { KTX2Loader } from 'three/addons/loaders/KTX2Loader.js'
import { type Acting, Source } from '../../pkg/model_tools_browser.js'
import type { Files } from '../job.ts'
import { dispose, parse } from '../model.ts'
import { Clock, Fade } from './clock.ts'

export type Side = 'L' | 'R'
export type Limb = `hand.${Side}` | `foot.${Side}`
export type Point = readonly [number, number, number]
/** A place in the frame of the model, or something to follow. */
export type Place = Point | Object3D

type NodeRef = { index: number, name: string, path: string }
/** One part of the list that `plan_rig` makes. See `docs/rig-modules.md`. */
export type Module = {
  id: string, kind: string, side?: Side, status: 'supported' | 'approximate' | 'missing' | 'ambiguous' | 'off', offers: string[]
  joints?: { node: NodeRef, lengthM: number }[], others?: NodeRef[], limitDeg?: number
  checks: { name: string, passed: boolean, detail: string }[], evidence: string[]
}
type About = {
  controls: Record<string, number>, fingers: ([number, number, number] | null)[][], eyes: (number | null)[]
  faces: { node: number, shapes: string[], channels: string[] }[], modules: { modules: Module[] }
}

/** What an actor does with something that it was asked for. */
export type Answer = {
  /** False if nothing happens at all. */
  supported: boolean
  /** What it uses, such as `fingers`, or `wrist` where there are none. */
  uses: string
  /** Why it is not all that was asked for. */
  reason?: string
}
export type Reached = { limb: Limb, missedM: number, outOfReach: boolean, used: string, problems: string[] }

export type Bend = { lift?: number, sway?: number, wave?: { lift?: number, sway?: number, hz?: number, lag?: number } }
export type Cue = { startSec: number, endSec: number, viseme: string, weight: number }

/** Numbers of a node in a pose: translation, rotation (XYZW) and scale. */
const SIZE = 10
const PARTS = { position: [0, 3], quaternion: [3, 4], scale: [7, 3] } as const
/** Scores act in this order. */
const SCORES = ['score', 'hand.L', 'hand.R', 'expression', 'speech', 'gaze'] as const
export type ScoreLayer = typeof SCORES[number]
const LIMBS: Limb[] = ['hand.L', 'hand.R', 'foot.L', 'foot.R']
const SECONDS = .25

type Sampler = {
  node: number, start: number, size: number, read: Interpolant
  /** For a clip of another actor: the turn between both rest poses, or where the pelvis starts there and here and how much larger this one is. */
  from?: { turn: Quaternion } | { there: Vector3, here: Vector3, scale: number }
}
type Clip = { name: string, seconds: number, tracks: Sampler[], faces: { face: number, read: Interpolant }[] }

export abstract class Layer {
  readonly name: string
  readonly clock: Clock
  /** Switching a layer off takes away what it does, and nothing else. */
  enabled = true
  weight = 1
  fade?: Fade

  constructor(name: string, clock: Clock) {
    this.name = name
    this.clock = clock
  }

  get strength() { return this.enabled ? Math.min(Math.max(this.weight * (this.fade?.value ?? 1), 0), 1) : 0 }
}
export class ClipLayer extends Layer {
  readonly clip: string
  readonly additive: boolean
  /** Node numbers, or undefined for all. */
  readonly mask?: ReadonlySet<number>
  constructor(name: string, clock: Clock, clip: string, additive: boolean, mask?: ReadonlySet<number>) {
    super(name, clock)
    this.clip = clip
    this.additive = additive
    this.mask = mask
  }
}
export class ChainLayer extends Layer {
  bend: Bend = {}
}
export class PlayedLayer extends Layer {
  seed = 0
  /** Where the gaze goes, for the name that its score has. */
  targets = new Map<string, Place>()
}
export class ContactLayer extends Layer {
  at: Place = [0, 0, 0]
  turn?: readonly [number, number, number, number]
  ball?: number
}

const q = new Quaternion(), r = new Quaternion(), s = new Quaternion(), v = new Vector3(), m = new Matrix4()

export class Actor {
  readonly scene: Object3D
  readonly modules: Module[]
  /** What was changed on the way in, if the file was no actor yet. */
  readonly made?: { converted: boolean, repairs: { module: string, reason: string }[] }
  /** Some textures or materials cannot be shown. */
  readonly untextured: boolean
  /** What became of each contact in the last frame. */
  reached: Reached[] = []
  #acting: Acting
  #about: About
  #nodes: (Object3D | undefined)[]
  #faces: Mesh[][]
  #rest: Float32Array
  #restWeights: Float32Array
  #starts: number[]
  #clips = new Map<string, Clip>()
  #base?: ClipLayer
  #more = new Map<string, ClipLayer>()
  #chains = new Map<string, ChainLayer>()
  #scores = new Map<ScoreLayer, PlayedLayer>()
  #contacts = new Map<Limb, ContactLayer>()
  #axes = new Map<string, { node: number, parent: Quaternion, lift: Vector3 }[]>()
  #now = 0
  /** The height of the pelvis at rest. */
  #hip: number

  /** Reads a model with the files beside it. A rig that is no actor yet becomes one, as `scene-cli rig` makes it without options. */
  static async load(files: Files, textures?: KTX2Loader): Promise<Actor> {
    const open = (files: Files) => {
      const [model, ...others] = files
      const source = new Source(...model!)
      for (const file of others) source.add(...file)
      return source
    }
    let made: Actor['made']
    const stage = () => {
      using source = open(files)
      try {
        return source.stage()
      } catch {
        using output = source.character()
        made = JSON.parse(output.report())
        // The model comes last there and first here.
        files = output.names().map((name, i): Files[0] => [name, output.bytes(i) as Uint8Array<ArrayBuffer>]).reverse()
      }
      using actor = open(files)
      return actor.stage()
    }
    const acting = stage()
    try {
      const { gltf, missing } = await parse(files, textures)
      // The loader forgets which object is which node of all scenes but the last one, and still has the objects.
      const nodes = await Promise.all((gltf.parser.json.nodes as object[]).map((_, i) => gltf.parser.getDependency('node', i) as Promise<Object3D>))
      return new Actor(gltf, nodes, acting, made, missing)
    } catch (error) {
      acting.free()
      throw error
    }
  }

  private constructor(gltf: GLTF, nodes: Object3D[], acting: Acting, made: Actor['made'], untextured: boolean) {
    this.scene = gltf.scene
    this.made = made
    this.untextured = untextured
    this.#acting = acting
    this.#about = JSON.parse(acting.about())
    this.modules = this.#about.modules.modules
    const shown = new Set<Object3D>()
    gltf.scene.traverse(object => shown.add(object))
    this.#nodes = nodes.map(object => shown.has(object) ? object : undefined)
    this.#rest = new Float32Array(this.#nodes.length * SIZE)
    this.#nodes.forEach((object, i) => {
      const at = i * SIZE
      if (!object) return this.#rest.set([0, 0, 0, 0, 0, 0, 1, 1, 1, 1], at)
      object.position.toArray(this.#rest, at)
      object.quaternion.toArray(this.#rest, at + 3)
      object.scale.toArray(this.#rest, at + 7)
    })
    this.#faces = this.#about.faces.map(face => {
      const object = this.#nodes[face.node]
      // The loader makes a child for every primitive. A child that is a node of the file has a face of its own.
      return [object, ...object?.children.filter(child => !this.#nodes.includes(child)) ?? []].filter((o): o is Mesh => o instanceof Mesh && o.morphTargetInfluences?.length === face.shapes.length)
    })
    let count = 0
    this.#starts = this.#about.faces.map(face => (count += face.shapes.length) - face.shapes.length)
    this.#restWeights = new Float32Array(count)
    this.#faces.forEach((meshes, i) => this.#restWeights.set(meshes[0]?.morphTargetInfluences ?? [], this.#starts[i]))
    gltf.scene.updateMatrixWorld(true)
    this.#hip = new Vector3().setFromMatrixPosition(this.#nodes[this.#about.controls.pelvis!]!.matrixWorld).y
    for (const clip of gltf.animations) this.#clips.set(clip.name, this.#read(clip.name, clip.duration, clip.tracks))
    for (const module of this.modules) if (module.joints && module.offers.includes('chain')) this.#axes.set(module.id, this.#measure(module))
  }

  #read(name: string, seconds: number, tracks: KeyframeTrack[]): Clip {
    const clip: Clip = { name, seconds, tracks: [], faces: [] }
    for (const track of tracks) {
      const { nodeName, propertyName } = PropertyBinding.parseTrackName(track.name)
      const object = PropertyBinding.findNode(this.scene, nodeName) as Object3D | undefined
      if (!object) continue
      const read = (track as unknown as { createInterpolant(): Interpolant }).createInterpolant()
      const part = PARTS[propertyName as keyof typeof PARTS]
      if (part) clip.tracks.push({ node: this.#nodes.indexOf(object), start: part[0], size: part[1], read })
      const face = this.#faces.findIndex(meshes => meshes.includes(object as Mesh))
      // Every primitive has its own track with the same keys.
      if (propertyName === 'morphTargetInfluences' && face >= 0 && !clip.faces.some(f => f.face === face)) clip.faces.push({ face, read })
    }
    return clip
  }

  /** The axes of a chain at rest: around the first one it goes up, and around the vertical one to the side. */
  #measure(module: Module) {
    this.#write(this.#rest, this.#restWeights)
    this.scene.updateMatrixWorld(true)
    const inverse = new Matrix4().copy(this.scene.matrixWorld).invert()
    const place = (node: number) => new Vector3().setFromMatrixPosition(m.multiplyMatrices(inverse, this.#nodes[node]!.matrixWorld))
    const joints = module.joints!.map(j => j.node.index)
    const along = place(joints.at(-1)!).sub(place(joints[0]!)).normalize()
    const lift = along.clone().cross(new Vector3(0, 1, 0))
    if (lift.lengthSq() < 1e-6) lift.set(1, 0, 0)
    lift.normalize()
    return joints.map(node => {
      const parent = new Quaternion()
      m.multiplyMatrices(inverse, this.#nodes[node]!.parent!.matrixWorld).decompose(new Vector3(), parent, new Vector3())
      return { node, parent, lift }
    })
  }

  /** The name of a joint as the file has it, or of one of the 17 controls. */
  joint(name: string): Object3D | undefined {
    return this.#nodes[this.#about.controls[name] ?? this.#named(name)]
  }

  #named(name: string) {
    return this.#nodes.findIndex(o => o && (o.userData.name ?? o.name) === name)
  }

  get clips() { return [...this.#clips].map(([name, { seconds }]) => ({ name, seconds })) }

  /** Everything that is set, in the order in which it acts. */
  get layers(): Layer[] {
    const scores = (...names: ScoreLayer[]) => names.map(n => this.#scores.get(n)).filter(l => l !== undefined)
    return [
      ...this.#base ? [this.#base] : [], ...this.#more.values(), ...this.#chains.values(), ...scores('score', 'hand.L', 'hand.R'),
      ...LIMBS.map(l => this.#contacts.get(l)).filter(l => l !== undefined), ...scores('expression', 'speech', 'gaze'),
    ]
  }

  #clock = () => this.#now

  /** The clip of the whole body, or null for the rest pose. All other layers stay as they are. */
  base(name: string | null, { loop = true, speed = 1 } = {}): ClipLayer | undefined {
    this.#base = name === null ? undefined : new ClipLayer('base', this.#length(name, loop), name, false)
    if (this.#base) this.#base.clock.speed = speed
    return this.#base
  }

  #length(name: string, loop: boolean) {
    const clip = this.#clips.get(name)
    if (!clip) throw new Error(`There is no clip “${name}”. This model has ${[...this.#clips.keys()].join(', ') || 'none'}.`)
    return new Clock(this.#clock, { length: clip.seconds, loop })
  }

  /**
   * One more clip. It takes its `mask` over, or with `additive`, adds how far it is from the rest pose. The mask names modules (`wing.L.0`),
   * controls (`hand.R`) and joints. With `/*` after a joint, everything below it counts too.
   */
  clip(layer: string, name: string, { mask, additive = false, loop = true, weight = 1 }: { mask?: string[], additive?: boolean, loop?: boolean, weight?: number } = {}): ClipLayer {
    const made = new ClipLayer(layer, this.#length(name, loop), name, additive, mask && this.#mask(mask))
    made.weight = weight
    this.#more.set(layer, made)
    return made
  }

  /**
   * Takes a clip of the body from another actor: how far the controls turn from their rest, and how the pelvis moves in hip heights. A shared
   * clip of scene-cli also makes the bones point the same way as there, so a rig that stands differently at rest looks a little different.
   */
  borrow(other: Actor, name: string, as = name): string {
    const clip = other.#clips.get(name)
    if (!clip) throw new Error(`The other actor has no clip “${name}”.`)
    const turn = (actor: Actor, node: number) => new Quaternion().fromArray(actor.#rest, node * SIZE + 3)
    const at = (actor: Actor, node: number) => new Vector3().fromArray(actor.#rest, node * SIZE)
    const tracks = clip.tracks.flatMap((track): Sampler[] => {
      const control = Object.keys(other.#about.controls).find(c => other.#about.controls[c] === track.node)
      const node = control === undefined ? undefined : this.#about.controls[control]
      if (node === undefined || track.from) return []
      if (track.size === 4) return [{ ...track, node, from: { turn: turn(this, node).multiply(turn(other, track.node).invert()) } }]
      if (control !== 'pelvis' || track.start !== 0) return []
      return [{ ...track, node, from: { there: at(other, track.node), here: at(this, node), scale: this.#hip / other.#hip } }]
    })
    this.#clips.set(as, { name: as, seconds: clip.seconds, tracks, faces: [] })
    return as
  }

  #mask(names: string[]) {
    const out = new Set<number>()
    for (const name of names) {
      const module = this.modules.find(m => m.id === name)
      const parts = [...module?.joints?.map(j => j.node) ?? [], ...module?.others ?? []].map(n => n.index)
      const below = name.endsWith('/*')
      const plain = below ? name.slice(0, -2) : name
      const node = this.#about.controls[plain] ?? this.#named(plain)
      if (!parts.length && node < 0) throw new Error(`This model has no joint or module “${plain}”.`)
      parts.forEach(i => out.add(i))
      if (node < 0) continue
      if (below) this.#nodes[node]!.traverse(o => { const i = this.#nodes.indexOf(o); if (i >= 0) out.add(i) })
      else out.add(node)
    }
    return out
  }

  /** Takes a layer away. */
  remove(name: string) {
    if (name === 'base') this.#base = undefined
    this.#more.delete(name)
    this.#chains.delete(name)
    this.#contacts.delete(name as Limb)
    if (this.#scores.delete(name as ScoreLayer)) this.#acting.forget(name)
  }

  /** Joints that several clips want at the same time. The last one gets them, as far as its weight goes. */
  get conflicts(): { joint: string, layers: string[] }[] {
    const clips = [...this.#more.values()].filter(l => !l.additive && l.strength > 0)
    return this.#nodes.flatMap((object, i) => {
      const layers = clips.filter(l => (l.mask?.has(i) ?? true) && this.#clips.get(l.clip)!.tracks.some(t => t.node === i)).map(l => l.name)
      return object && layers.length > 1 ? [{ joint: object.userData.name ?? object.name, layers }] : []
    })
  }

  /** What this model can do. `what` is `gesture.L`, `grip.R`, `foot.L`, `expression`, `speech`, `gaze`, or a module such as `tail.0`. */
  can(what: string): Answer {
    const [kind, side] = what.split('.') as [string, Side]
    const of = (id: string) => this.modules.find(m => m.id === id)
    const why = (m?: Module) => m ? m.checks.find(c => !c.passed)?.detail ?? (m.evidence.join(', ') || `this part is ${m.status}`) : 'the model has no such part'
    const has = (m: Module | undefined, offer: string) => m?.offers.includes(offer) ?? false
    const answer = (m: Module | undefined, offer: string, uses: string): Answer => has(m, offer) ? { supported: true, uses } : { supported: false, uses: 'nothing', reason: why(m) }
    switch (kind) {
      case 'gesture': return answer(of(`hand.${side}`), 'fingers', 'fingers')
      case 'grip': {
        const hand = of(`hand.${side}`)
        if (has(hand, 'adaptiveGrip')) return { supported: true, uses: 'fingers' }
        return has(hand, 'wrist') ? { supported: true, uses: 'wrist', reason: why(hand) } : answer(hand, 'wrist', 'wrist')
      }
      case 'foot': return answer(of(what), 'ankle', 'ankle')
      case 'expression': return answer(of('face'), 'shapes', 'shapes')
      case 'speech': return answer(of('face'), 'visemes', 'visemes')
      case 'gaze': return has(of('eyes'), 'gaze') ? { supported: true, uses: 'eyes' } : has(of('body'), 'poses') ? { supported: true, uses: 'head', reason: why(of('eyes')) } : answer(of('eyes'), 'gaze', 'eyes')
      default: return answer(of(what), 'chain', 'chain')
    }
  }

  /** Bends a tail, a wing or another chain, in degrees from its first joint to its tip. A wave runs along it. */
  bend(module: string, bend: Bend | null): Answer {
    const answer = this.can(module)
    if (!answer.supported) return answer
    if (!bend) this.#chains.delete(module)
    else {
      const layer = this.#chains.get(module) ?? new ChainLayer(module, new Clock(this.#clock))
      layer.bend = bend
      this.#chains.set(module, layer)
    }
    return answer
  }

  /** Any score of version 1 to 3, such as those of Il Teatrino. What it says about grips cannot be played here. */
  play(layer: ScoreLayer, score: object | null, { targets, seconds = SECONDS, loop, length }: { targets?: Record<string, Place>, seconds?: number, loop?: boolean, length?: number } = {}): PlayedLayer | undefined {
    const old = this.#scores.get(layer)
    if (!score) {
      if (old) {
        old.fade = new Fade(this.#clock, old.fade?.value ?? 1, 0, seconds)
        if (seconds <= 0) this.remove(layer)
      }
      return
    }
    this.#acting.learn(layer, JSON.stringify(score))
    const made = new PlayedLayer(layer, new Clock(this.#clock, { length, loop }))
    made.targets = new Map(Object.entries(targets ?? {}))
    made.fade = new Fade(this.#clock, old?.fade?.value ?? (old ? 1 : 0), 1, seconds)
    if (old) [made.enabled, made.weight, made.seed] = [old.enabled, old.weight, old.seed]
    this.#scores.set(layer, made)
    return made
  }

  /** A gesture for one hand, such as `point` or `fist`, or null to let go of it. */
  gesture(side: Side, pose: string | null, options: { seconds?: number } = {}): Answer {
    const answer = this.can(`gesture.${side}`)
    if (answer.supported) this.play(`hand.${side}`, pose === null ? null : { version: 3, gestures: { [side]: [{ frame: 0, pose }] } }, options)
    return answer
  }

  /** Expressions and how strong each is, such as `{ happy: .7 }`. */
  express(mix: Record<string, number> | null, options: { seconds?: number, blink?: boolean } = {}): Answer {
    const answer = this.can('expression')
    const tracks = Object.fromEntries(Object.entries(mix ?? {}).map(([name, weight]) => [name, [[0, weight]]]))
    if (options.blink) tracks.autoBlink = [[0, 1]]
    if (answer.supported) this.play('expression', mix && { version: 3, tracks }, options)
    return answer
  }

  /** Speech from the times of its visemes. Nothing here listens to sound. */
  speak(visemes: Cue[] | null, { loop = false, seconds = 0 }: { loop?: boolean, seconds?: number } = {}): Answer {
    const answer = this.can('speech')
    const length = Math.max(0, ...(visemes ?? []).map(c => c.endSec)) + .1
    if (answer.supported) this.play('speech', visemes && { version: 3, faceLimits: true, visemes }, { loop, length, seconds })
    return answer
  }

  /** Looks at a place or follows something. `head` is the part of the way that neck and head take. */
  look(at: Place | null, { head = .6, seconds = SECONDS }: { head?: number, seconds?: number } = {}): Answer {
    const answer = this.can('gaze')
    if (answer.supported) this.play('gaze', at && { version: 3, look: [{ frame: 0, at: { object: 'target' }, head }] }, { targets: at ? { target: at } : {}, seconds })
    return answer
  }

  /**
   * Brings a hand or a foot to a place and keeps it there, whatever the clips do. With `ball`, a radius in metres, the hand holds a ball whose
   * middle is at that place. `turn` is the hand in the frame of the model, and without it the wrist stays as bent as in the clip.
   */
  reach(limb: Limb, at: Place, { ball, turn, seconds = SECONDS }: { ball?: number, turn?: readonly [number, number, number, number], seconds?: number } = {}): Answer {
    const answer = this.can(limb.startsWith('hand') ? `grip.${limb.at(-1)}` : limb)
    if (!answer.supported) return answer
    const old = this.#contacts.get(limb)
    const layer = new ContactLayer(limb, new Clock(this.#clock))
    Object.assign(layer, { at, ball, turn, fade: new Fade(this.#clock, old?.fade?.value ?? 0, 1, seconds) })
    if (old) [layer.enabled, layer.weight] = [old.enabled, old.weight]
    this.#contacts.set(limb, layer)
    return answer
  }

  /** Lets the limb go back to the clip. */
  release(limb: Limb, { seconds = SECONDS }: { seconds?: number } = {}) {
    const layer = this.#contacts.get(limb)
    if (!layer) return
    layer.fade = new Fade(this.#clock, layer.fade?.value ?? 1, 0, seconds)
    if (seconds <= 0) this.#contacts.delete(limb)
  }

  #place(place: Place): Point {
    if (!('isObject3D' in place)) return place
    place.updateWorldMatrix(true, false)
    this.scene.updateWorldMatrix(true, false)
    return this.scene.worldToLocal(v.setFromMatrixPosition(place.matrixWorld)).toArray()
  }

  /** Whether a place moves with this actor. */
  #owns(place: Place) {
    if (!('isObject3D' in place)) return false
    let above: Object3D | null = place
    while (above && above !== this.scene) above = above.parent
    return above !== null
  }

  /** Shows the actor at a moment, in seconds of any clock. Going back is as good as going on. */
  update(now: number) {
    this.#now = now
    const [pose, weights] = [this.#rest.slice(), this.#restWeights.slice()]
    for (const layer of [this.#base, ...this.#more.values()]) if (layer && layer.strength > 0) this.#sample(layer, pose, weights)
    for (const layer of this.#chains.values()) if (layer.strength > 0) this.#bend(layer, pose)

    // Joints can be targets as well, and they have to be where this frame has them.
    this.#write(pose, weights)
    const played = SCORES.map(name => this.#scores.get(name)).filter(layer => layer !== undefined && layer.strength > 0) as PlayedLayer[]
    const contacts = [...LIMBS].flatMap(limb => {
      const c = this.#contacts.get(limb)
      return c && c.strength > 0 ? [{ limb, at: this.#place(c.at), turn: c.turn, ball: c.ball, weight: c.strength }] : []
    })
    if (!played.length && !contacts.length) {
      this.reached = []
      return
    }
    const act = (pose: Float32Array, weights: Float32Array, own: boolean): Reached[] => {
      const layers = played.map(({ name, clock, strength, seed, targets }) =>
        ({ score: name, seconds: clock.time, weight: strength, seed, seen: Object.fromEntries([...targets].filter(([, place]) => own || !this.#owns(place)).map(([target, place]) => [target, this.#place(place)])) }))
      return JSON.parse(this.#acting.act(JSON.stringify({ layers, contacts }), pose, weights))
    }
    // Who looks at the own hand looks at it where fingers and contacts bring it.
    if (played.some(layer => [...layer.targets.values()].some(place => this.#owns(place)))) {
      const [first, faces] = [pose.slice(), weights.slice()]
      act(first, faces, false)
      this.#write(first, faces)
    }
    this.reached = act(pose, weights, true)
    this.#write(pose, weights)
  }

  #sample(layer: ClipLayer, pose: Float32Array, weights: Float32Array) {
    const [clip, time, part] = [this.#clips.get(layer.clip)!, layer.clock.time, layer.strength]
    for (const { node, start, size, read, from } of clip.tracks) {
      if (layer.mask && !layer.mask.has(node)) continue
      const at = node * SIZE + start
      let value = read.evaluate(time) as ArrayLike<number>
      if (from && 'scale' in from) value = v.fromArray(value as number[]).sub(from.there).multiplyScalar(from.scale).add(from.here).toArray()
      if (size === 4) {
        q.fromArray(pose, at)
        r.fromArray(value as number[]).normalize()
        if (from && 'turn' in from) r.premultiply(from.turn)
        if (layer.additive) {
          r.premultiply(s.fromArray(this.#rest, at).invert())
          q.multiply(s.identity().slerp(r, part))
        }
        else q.slerp(r, part)
        q.normalize().toArray(pose, at)
      } else {
        for (let i = 0; i < size; i++) pose[at + i]! += (value[i]! - (layer.additive ? this.#rest : pose)[at + i]!) * part
      }
    }
    // A mask is about joints. A clip with one leaves the face alone.
    if (layer.mask) return
    for (const { face, read } of clip.faces) {
      const start = this.#starts[face]!
      const value = read.evaluate(time) as ArrayLike<number>
      for (let i = 0; i < value.length; i++) weights[start + i]! += (value[i]! - (layer.additive ? this.#restWeights : weights)[start + i]!) * part
    }
  }

  #bend(layer: ChainLayer, pose: Float32Array) {
    const joints = this.#axes.get(layer.name)!
    const { lift = 0, sway = 0, wave } = layer.bend
    const most = this.modules.find(m => m.id === layer.name)?.limitDeg ?? 90
    joints.forEach(({ node, parent, lift: axis }, i) => {
      const swing = wave ? Math.sin(2 * Math.PI * ((wave.hz ?? 1) * layer.clock.time - (wave.lag ?? .12) * i)) : 0
      const angle = (steady: number, wavy = 0) => Math.min(Math.max((steady + wavy * swing) / joints.length, -most), most) * layer.strength * Math.PI / 180
      q.setFromAxisAngle(v.set(0, 1, 0), angle(sway, wave?.sway)).multiply(r.setFromAxisAngle(axis, angle(lift, wave?.lift)))
      // As its parent has it at rest, so that the chain goes along with the body.
      q.premultiply(r.copy(parent).invert()).multiply(parent)
      const at = node * SIZE + 3
      q.multiply(r.fromArray(pose, at)).normalize().toArray(pose, at)
    })
  }

  #write(pose: Float32Array, weights: Float32Array) {
    this.#nodes.forEach((object, i) => {
      if (!object) return
      const at = i * SIZE
      object.position.fromArray(pose, at)
      object.quaternion.fromArray(pose, at + 3)
      object.scale.fromArray(pose, at + 7)
    })
    this.#faces.forEach((meshes, face) => {
      for (const mesh of meshes) mesh.morphTargetInfluences!.forEach((_, i, all) => { all[i] = weights[this.#starts[face]! + i]! })
    })
  }

  /** The weight of every shape of the face, by its name in the file. */
  get shapes(): Record<string, number> {
    return Object.fromEntries(this.#about.faces.flatMap((face, i) => face.shapes.map((name, k) => [name, this.#faces[i]?.[0]?.morphTargetInfluences?.[k] ?? 0])))
  }

  /** The 17 controls and all bones of the skins, each with the next one above it. */
  get bones(): [bone: Object3D, above: Object3D | undefined][] {
    const controls = new Set(Object.values(this.#about.controls))
    const all = new Set(this.#nodes.filter((o, i): o is Object3D => o !== undefined && ('isBone' in o || controls.has(i))))
    return [...all].map(bone => {
      let above = bone.parent
      while (above && !all.has(above)) above = above.parent
      return [bone, above ?? undefined]
    })
  }

  dispose() {
    this.#acting.free()
    dispose(this.scene)
  }
}
