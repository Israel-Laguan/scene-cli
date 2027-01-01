import { BufferGeometry, Color, DirectionalLight, GridHelper, HemisphereLight, LineBasicMaterial, LineSegments, Mesh, MeshStandardMaterial, PerspectiveCamera, Scene, SphereGeometry, Vector3, WebGLRenderer } from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { TransformControls } from 'three/addons/controls/TransformControls.js'
import init, { Source } from '../../pkg/model_tools_browser.js'
import type { Files } from '../job.ts'
import { beside, isModel } from '../names.ts'
import { Actor, type Answer, type Cue, type Layer } from './actor.ts'

function element<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id)
  if (!(found instanceof type)) throw new Error(`#${id} is missing`)
  return found
}
const [files, folder] = [element('files', HTMLInputElement), element('folder', HTMLInputElement)]
const [more, moreFolder] = [element('more', HTMLInputElement), element('more-folder', HTMLInputElement)]
const [status, error, work] = [element('status', HTMLParagraphElement), element('error', HTMLParagraphElement), element('work', HTMLDivElement)]
const [canvas, playing, speed] = [element('view', HTMLCanvasElement), element('playing', HTMLButtonElement), element('speed', HTMLInputElement)]
const [skeleton, controls, layers] = [element('skeleton', HTMLInputElement), element('controls', HTMLDivElement), element('layers', HTMLUListElement)]
const [reached, conflicts, made, modules] = [element('reached', HTMLParagraphElement), element('conflicts', HTMLParagraphElement), element('made', HTMLParagraphElement), element('modules', HTMLTableSectionElement)]

const BALL = .04
const GESTURES = ['relaxed', 'open', 'fist', 'point', 'pinch', 'thumbUp', 'victory', 'talk', 'present', 'cylinder', 'precision', 'phone', 'write']
const EXPRESSIONS = ['happy', 'broad_smile', 'sad', 'angry', 'afraid', 'surprised', 'disgusted', 'confused', 'suspicious', 'nervous']
/** Any sound would need its own visemes. These only show that a mouth moves. */
const WORDS: Cue[] = ['PP', 'aa', 'nn', 'E', 'SS', 'O', 'FF', 'I', 'DD', 'U'].map((viseme, i) => ({ startSec: i * .16, endSec: (i + 1) * .16, viseme, weight: .8 }))

const scene = new Scene()
const camera = new PerspectiveCamera(35, 4 / 3, .02, 100)
const orbit = new OrbitControls(camera, canvas)
const ball = new Mesh(new SphereGeometry(BALL), new MeshStandardMaterial({ color: '#d9822b' }))
const move = new TransformControls(camera, canvas)
let renderer: WebGLRenderer | undefined
let actor: Actor | undefined
let bones: Skeleton | undefined
let turn = 0
/** Seconds of the actor. */
let now = 0
let last = 0
let running = true

scene.background = new Color('#59616e')
const sun = new DirectionalLight('#ffffff', 2.5)
sun.position.set(1, 2, 2)
scene.add(new HemisphereLight('#ffffff', '#777777', 2), sun, new GridHelper(4, 8, '#8a93a0', '#6d7582'), ball, move.getHelper())
orbit.listenToKeyEvents(canvas)
move.attach(ball)
move.size = .5
move.addEventListener('dragging-changed', event => { orbit.enabled = !event.value })

/** Lines from each joint to the next one above it. That of Three.js leaves out joints that have no skin of their own, such as the controls. */
class Skeleton {
  lines = new LineSegments(new BufferGeometry(), new LineBasicMaterial({ color: '#ffe066', depthTest: false }))
  #bones: Actor['bones']
  constructor(a: Actor) {
    this.#bones = a.bones.filter(([, above]) => above)
    this.lines.frustumCulled = false
    this.lines.renderOrder = 1
  }
  draw(visible: boolean) {
    this.lines.visible = visible
    if (visible) this.lines.geometry.setFromPoints(this.#bones.flatMap(pair => pair.map(o => o!.getWorldPosition(new Vector3()))))
  }
  remove() {
    this.lines.removeFromParent()
    this.lines.geometry.dispose()
    this.lines.material.dispose()
  }
}

const read = async (list: FileList): Promise<Files> => {
  const chosen = new Map([...list].map(file => [file.webkitRelativePath || file.name, file]))
  const path = [...chosen.keys()].filter(isModel).sort()[0]
  if (!path) throw new Error('There is no GLB or glTF file in this selection.')
  const bytes = async (file: File) => new Uint8Array(await file.arrayBuffer())
  const model: Files[0] = [path.slice(path.lastIndexOf('/') + 1), await bytes(chosen.get(path)!)]
  await init()
  using source = new Source(...model)
  const around = beside(path, chosen)
  const needed = source.needs().filter(name => around.has(name))
  return [model, ...await Promise.all(needed.map(async (name): Promise<Files[0]> => [name, await bytes(around.get(name)!)]))]
}

function clear() {
  bones?.remove()
  actor?.dispose()
  actor = bones = undefined
  work.hidden = more.disabled = moreFolder.disabled = true
}

async function attempt(doing: string, job: (current: () => boolean) => Promise<string>) {
  const mine = ++turn
  status.textContent = doing
  error.textContent = ''
  try {
    const done = await job(() => mine === turn)
    if (mine === turn) status.textContent = done
  } catch (e) {
    if (mine !== turn) return
    status.textContent = 'That did not work.'
    error.textContent = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  }
}

function select(name: string, options: string[], change: (value: string) => void, first = 'None') {
  const box = document.createElement('select')
  box.append(new Option(first, ''), ...options.map(o => new Option(o, o)))
  box.addEventListener('change', () => { change(box.value); list() })
  return labelled(name, box)
}
function check(name: string, change: (on: boolean) => void) {
  const box = document.createElement('input')
  box.type = 'checkbox'
  box.addEventListener('change', () => { change(box.checked); list() })
  const label = labelled(name, box)
  label.className = 'check'
  label.prepend(box)
  return label
}
function slider(name: string, most: number, change: (value: number) => void) {
  const range = document.createElement('input')
  Object.assign(range, { type: 'range', min: String(-most), max: String(most), value: '0' })
  range.addEventListener('input', () => { change(range.valueAsNumber); list() })
  return labelled(name, range)
}
function labelled(name: string, input: HTMLElement) {
  const label = document.createElement('label')
  label.append(`${name} `, input)
  return label
}
/** Controls that do nothing are disabled, and say why. */
function group(name: string, answer: Answer, ...inputs: HTMLElement[]) {
  const set = document.createElement('fieldset')
  const legend = document.createElement('legend')
  legend.textContent = name
  set.append(legend, ...inputs)
  set.disabled = !answer.supported
  if (answer.reason) {
    const why = document.createElement('p')
    why.className = 'note'
    why.textContent = answer.supported ? `Uses the ${answer.uses}: ${answer.reason}.` : `Not here: ${answer.reason}.`
    set.append(why)
  }
  return set
}

function build(a: Actor) {
  const clips = a.clips.map(c => c.name)
  const chains = a.modules.filter(m => ['tail', 'wing', 'limb', 'appendage'].includes(m.kind)).map(m => {
    const bend = { lift: 0, sway: 0, wave: undefined as { lift: number, hz: number } | undefined }
    const set = () => a.bend(m.id, bend)
    return group(m.id, a.can(m.id), slider('Up and down', 120, v => { bend.lift = v; set() }), slider('To the side', 120, v => { bend.sway = v; set() }), check('Wave', on => { bend.wave = on ? { lift: 50, hz: .8 } : undefined; set() }))
  })
  const side = (s: 'L' | 'R', name: string) => [
    group(`${name} fingers`, a.can(`gesture.${s}`), select('Gesture', GESTURES, v => a.gesture(s, v || null))),
    group(`${name} hand`, a.can(`grip.${s}`), check('Holds the ball', on => { if (on) a.reach(`hand.${s}`, ball, { ball: BALL }); else a.release(`hand.${s}`) })),
  ]
  controls.replaceChildren(
    group('Body', clips.length ? { supported: true, uses: 'clips' } : { supported: false, uses: 'nothing', reason: 'the file has no clips, but you can take some from another character' },
      select('Clip', clips, v => a.base(v || null), 'Rest pose')),
    ...side('L', 'Left'), ...side('R', 'Right'),
    group('Face', a.can('expression'), select('Expression', EXPRESSIONS, v => a.express(v ? { [v]: .8 } : null, { blink: true }))),
    group('Speech', a.can('speech'), check('Moves the mouth', on => a.speak(on ? WORDS : null, { loop: true, seconds: .2 }))),
    group('Gaze', a.can('gaze'), check('Looks at the ball', on => a.look(on ? ball : null))),
    ...chains,
  )
}

function list() {
  if (!actor) return
  const row = (layer: Layer) => {
    const item = document.createElement('li')
    const on = document.createElement('input')
    on.type = 'checkbox'
    on.checked = layer.enabled
    on.addEventListener('change', () => { layer.enabled = on.checked })
    const name = labelled(layer.name, on)
    name.className = 'check'
    name.prepend(on)
    const weight = document.createElement('input')
    Object.assign(weight, { type: 'range', min: '0', max: '1', step: '0.05', value: String(layer.weight) })
    weight.setAttribute('aria-label', `Weight of ${layer.name}`)
    weight.addEventListener('input', () => { layer.weight = weight.valueAsNumber })
    const time = document.createElement('button')
    time.type = 'button'
    const say = () => { time.textContent = layer.clock.playing ? 'Pause' : 'Play'; time.setAttribute('aria-label', `${time.textContent} ${layer.name}`) }
    time.addEventListener('click', () => { if (layer.clock.playing) layer.clock.pause(); else layer.clock.play(); say() })
    say()
    item.append(name, weight, time)
    return item
  }
  const all = actor.layers
  layers.replaceChildren(...all.map(row))
  if (!all.length) layers.textContent = 'Nothing yet, so this is the rest pose.'
  conflicts.textContent = actor.conflicts.map(c => `${c.joint}: ${c.layers.join(', ')}`).join(' · ')
}

function describe(a: Actor) {
  const repairs = a.made?.repairs.map(r => r.module) ?? []
  made.textContent = [
    a.made?.converted ? 'The file was no actor, so its joints were converted here. The file itself is as it was.' : '',
    repairs.length ? `${repairs.join(' and ')} would need a repair.` : '',
    a.untextured ? 'Some textures or materials, such as KTX2 and specular-glossiness, cannot be shown here.' : '',
  ].filter(Boolean).join(' ')
  modules.replaceChildren(...a.modules.map(m => {
    const row = document.createElement('tr')
    const joints = m.joints?.map(j => j.node.name).join(', ') ?? ''
    for (const text of [m.id, m.status, m.offers.join(', '), joints, m.checks.filter(c => !c.passed).map(c => c.detail).join('. ')]) row.insertCell().textContent = text
    return row
  }))
}

function frame(a: Actor) {
  const [head, foot] = ['head', 'foot.L'].map(name => a.joint(name)!.getWorldPosition(new Vector3()))
  const height = head!.y - foot!.y
  orbit.target.set(head!.x, foot!.y + height * .6, head!.z)
  camera.position.copy(orbit.target).add(new Vector3(height * .6, height * .25, height * 2.4))
  const hand = a.joint('hand.R')!.getWorldPosition(new Vector3())
  ball.position.set(hand.x * .45, foot!.y + height * .8, head!.z + height * .22)
}

function draw(time: number) {
  if (running) now += Math.min((time - last) / 1000, .1) * speed.valueAsNumber
  last = time
  const { clientWidth: width, clientHeight: height } = canvas
  if (!actor || !renderer || !width || !height) return
  actor.update(now)
  reached.textContent = actor.reached.map(r => {
    const away = r.missedM > .002 ? `${(r.missedM * 100).toFixed(1)} cm away` : 'there'
    return [`${r.limb} (${r.used}): ${away}${r.outOfReach ? ', out of reach' : ''}`, ...r.problems].join(', ')
  }).join(' · ')
  bones?.draw(skeleton.checked)
  orbit.update()
  renderer.setPixelRatio(devicePixelRatio)
  renderer.setSize(width, height, false)
  camera.aspect = width / height
  camera.updateProjectionMatrix()
  renderer.render(scene, camera)
}

for (const input of [files, folder]) input.addEventListener('change', () => void attempt('Reading the model…', async current => {
  clear()
  if (!input.files?.length) return 'No model chosen.'
  const chosen = await read(input.files)
  const found = await Actor.load(chosen)
  if (!current()) {
    found.dispose()
    return ''
  }
  actor = found
  renderer ??= new WebGLRenderer({ canvas, antialias: true })
  renderer.setAnimationLoop(draw)
  scene.add(actor.scene)
  bones = new Skeleton(actor)
  scene.add(bones.lines)
  actor.update(now)
  actor.scene.updateMatrixWorld(true)
  frame(actor)
  build(actor)
  describe(actor)
  list()
  work.hidden = more.disabled = moreFolder.disabled = false
  return `Playing ${chosen[0]![0]}.`
}))

for (const input of [more, moreFolder]) input.addEventListener('change', () => void attempt('Reading the clips…', async current => {
  if (!input.files?.length || !actor) return 'No clips taken.'
  const other = await Actor.load(await read(input.files))
  try {
    if (!current() || !actor) return ''
    const names = other.clips.map(c => actor!.borrow(other, c.name, actor!.clips.some(own => own.name === c.name) ? `${c.name} (taken)` : c.name))
    build(actor)
    for (const layer of actor.layers) actor.remove(layer.name)
    list()
    return names.length ? `Took ${names.join(', ')}.` : 'That character has no clips.'
  } finally {
    other.dispose()
  }
}))

playing.addEventListener('click', () => {
  running = !running
  playing.textContent = running ? 'Pause' : 'Play'
})
