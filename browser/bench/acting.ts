/** How long a frame of acting takes, without drawing it: node bench/acting.ts */
import { readFileSync, readdirSync } from 'node:fs'
import { dirname } from 'node:path'
import { initSync } from '../pkg/model_tools_browser.js'
import { Actor } from '../src/play/actor.ts'
import { creature, files, noTextures, rocketbox, wasm } from '../test/support.ts'

initSync({ module: readFileSync(wasm) })
console.error = () => {}
const cues = ['PP', 'aa', 'E', 'O'].map((viseme, i) => ({ startSec: i * .2, endSec: (i + 1) * .2, viseme, weight: .8 }))
const starts = new Map<Actor, number>()
const measure = (name: string, actor: Actor) => {
  // Time goes on from one run to the next, because layers start when they are added.
  const from = starts.get(actor) ?? 0
  starts.set(actor, from + 1200)
  const times = Array.from({ length: 1200 }, (_, i) => {
    const start = performance.now()
    actor.update((from + i) / 60)
    return performance.now() - start
  }).slice(200).sort((a, b) => a - b)
  console.log(`${name.padEnd(34)} median ${times[500]!.toFixed(2)} ms, 99th percentile ${times[990]!.toFixed(2)} ms`)
}
const timed = async (name: string, job: () => Promise<Actor>) => {
  const start = performance.now()
  const actor = await job()
  console.log(`${name.padEnd(34)} ${(performance.now() - start).toFixed(0)} ms`)
  return actor
}
const winged = await timed('open the winged creature', () => Actor.load(files(creature('winged')), noTextures))
const avatar = await timed('open the Rocketbox avatar', () => Actor.load(files(rocketbox, readdirSync(dirname(rocketbox)).filter(n => n.endsWith('.ktx2'))), noTextures))
winged.base('move')
measure('winged: clip', winged)
winged.bend('wing.L.0', { wave: { lift: 40 } })
winged.reach('hand.R', [-.3, 1.2, .3])
measure('winged: clip, wing, hand', winged)
avatar.base(avatar.borrow(winged, 'move'))
measure('avatar: clip', avatar)
const start = performance.now()
avatar.gesture('L', 'fist')
console.log(`${'fit a first gesture to the skin'.padEnd(34)} ${(performance.now() - start).toFixed(0)} ms`)
avatar.express({ happy: .6 }, { blink: true })
avatar.speak(cues, { loop: true })
avatar.look([.5, 1.5, 2])
avatar.reach('hand.R', [-.2, 1.2, .35], { ball: .04 })
measure('avatar: everything', avatar)
