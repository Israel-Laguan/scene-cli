import { Box3, Color, DirectionalLight, HemisphereLight, type Object3D, PerspectiveCamera, Scene, Vector3, WebGLRenderer } from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import type { Files } from './job'
import { dispose, parse } from './model'

export class Preview {
  #canvas: HTMLCanvasElement
  #renderer?: WebGLRenderer
  #scene = new Scene()
  #camera = new PerspectiveCamera(35, 4 / 3)
  #controls: OrbitControls
  #model?: Object3D
  #wanted = 0

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas
    this.#scene.background = new Color('#59616e')
    const sun = new DirectionalLight('#ffffff', 2.5)
    sun.position.set(1, 2, 2)
    this.#scene.add(new HemisphereLight('#ffffff', '#777777', 2), sun)
    this.#controls = new OrbitControls(this.#camera, canvas)
    this.#controls.listenToKeyEvents(canvas)
    this.#controls.addEventListener('change', () => this.#draw())
    new ResizeObserver(() => this.#draw()).observe(canvas)
  }

  clear() {
    this.#wanted++
    if (this.#model) dispose(this.#model)
    this.#model = undefined
    this.#draw()
  }

  /** Returns a note for the reader if something cannot be shown. The files themselves are never changed. */
  async show(files: Files): Promise<string> {
    this.clear()
    const wanted = this.#wanted
    try {
      this.#renderer ??= new WebGLRenderer({ canvas: this.#canvas, antialias: true })
      const { gltf: { scene }, missing } = await parse(files)
      if (wanted !== this.#wanted) {
        dispose(scene)
        return ''
      }
      this.#model = scene
      this.#scene.add(scene)
      this.#frame(scene)
      return missing ? 'This preview cannot show some textures or materials, such as KTX2 and specular-glossiness. The file itself keeps them.' : ''
    } catch (error) {
      return `This model has no preview: ${error instanceof Error ? error.message : error}`
    }
  }

  #frame(scene: Object3D) {
    const box = new Box3().setFromObject(scene, true)
    const [center, size] = [box.getCenter(new Vector3()), box.getSize(new Vector3()).length() || 1]
    this.#controls.target.copy(center)
    this.#camera.position.copy(center).add(new Vector3(.25, .1, 1).multiplyScalar(size * 1.6))
    this.#camera.near = size / 100
    this.#camera.far = size * 20
    this.#controls.update()
    this.#draw()
  }

  #draw() {
    const { clientWidth: width, clientHeight: height } = this.#canvas
    if (!this.#renderer || !width || !height) return
    this.#renderer.setPixelRatio(devicePixelRatio)
    this.#renderer.setSize(width, height, false)
    this.#camera.aspect = width / height
    this.#camera.updateProjectionMatrix()
    this.#renderer.render(this.#scene, this.#camera)
  }
}
