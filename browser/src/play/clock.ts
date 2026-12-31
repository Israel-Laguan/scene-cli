/**
 * Time that a layer has for itself. It is worked out from the moment when somebody last touched it, and never added up, so that the same moment
 * always gives the same frame.
 */
export class Clock {
  readonly length: number
  readonly loop: boolean
  #now: () => number
  #at = 0
  #since: number
  #speed = 1
  #playing = true

  /** `now` gives the seconds of the actor. */
  constructor(now: () => number, { length = Infinity, loop = false } = {}) {
    this.length = length
    this.loop = loop && length > 0 && Number.isFinite(length)
    this.#now = now
    this.#since = now()
  }

  /** Seconds, without loops. */
  get #total() {
    return this.#playing ? this.#at + (this.#now() - this.#since) * this.#speed : this.#at
  }

  get time() {
    const total = this.#total
    if (this.loop) return ((total % this.length) + this.length) % this.length
    return Math.min(Math.max(total, 0), this.length)
  }

  get playing() { return this.#playing }

  get speed() { return this.#speed }

  set speed(speed: number) {
    this.seek(this.#total)
    this.#speed = speed
  }

  play() {
    this.seek(this.#total)
    this.#playing = true
  }

  pause() {
    this.seek(this.#total)
    this.#playing = false
  }

  seek(seconds: number) {
    this.#at = seconds
    this.#since = this.#now()
  }
}

/** A weight that goes from one value to another. */
export class Fade {
  #now: () => number
  #from: number
  #to: number
  #start: number
  #seconds: number

  constructor(now: () => number, from: number, to: number, seconds: number) {
    this.#now = now
    this.#from = from
    this.#to = to
    this.#start = now()
    this.#seconds = seconds
  }

  get done() { return this.#now() >= this.#start + this.#seconds }

  get value() {
    const part = this.#seconds > 0 ? Math.min(Math.max((this.#now() - this.#start) / this.#seconds, 0), 1) : 1
    return this.#from + (this.#to - this.#from) * part * part * (3 - 2 * part)
  }
}
