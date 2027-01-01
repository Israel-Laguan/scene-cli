/** Models of Three.js, for the previews and the playground. */
import { Line, LoadingManager, Mesh, type Object3D, Points, SkinnedMesh, Texture, TextureLoader } from 'three'
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js'
import { type GLTF, GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import type { KTX2Loader } from 'three/addons/loaders/KTX2Loader.js'
import type { Files } from './job.ts'
import { plain } from './names.ts'

/** Three.js frees none of this by itself. */
export function dispose(model: Object3D) {
  model.traverse(node => {
    if (!(node instanceof Mesh || node instanceof Line || node instanceof Points)) return
    if (node instanceof SkinnedMesh) node.skeleton.dispose()
    node.geometry.dispose()
    for (const material of [node.material].flat()) {
      for (const value of Object.values(material)) {
        if (!(value instanceof Texture)) continue
        value.dispose()
        if (globalThis.ImageBitmap && value.image instanceof ImageBitmap) value.image.close()
      }
      material.dispose()
    }
  })
  model.removeFromParent()
}

/** `missing` says that some textures or materials cannot be shown, such as KTX2 and specular-glossiness. */
export async function parse([model, ...others]: Files, textures?: KTX2Loader): Promise<{ gltf: GLTF, missing: boolean }> {
  const manager = new LoadingManager()
  const blobs = new Map(others.map(([name, bytes]) => [name, URL.createObjectURL(new Blob([bytes]))]))
  const missing = new Set<string>()
  manager.setURLModifier(url => /^(blob|data):/.test(url) ? url : blobs.get(plain(url)) ?? 'data:,')
  manager.onError = url => missing.add(url)
  try {
    const [name, bytes] = model!
    const isText = name.toLowerCase().endsWith('.gltf')
    // The plain loader cannot read KTX2 either, but then only the texture is missing. Without a loader, a model that requires KTX2 is refused.
    const loader = new GLTFLoader(manager).setMeshoptDecoder(MeshoptDecoder).setKTX2Loader(textures ?? new TextureLoader(manager) as unknown as KTX2Loader)
    const data = isText ? new TextDecoder().decode(bytes) : bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength)
    const gltf = await loader.parseAsync(data, '')
    const { json, extensions, plugins } = gltf.parser
    // The loader only warns about these on the console, and says nothing about a material that could do without.
    const materials = ((json.materials ?? []) as { extensions?: object }[]).flatMap(m => Object.keys(m.extensions ?? {})).filter(name => name.includes('_materials_'))
    const unknown = [...(json.extensionsRequired ?? []) as string[], ...materials].some(name => !extensions[name] && !plugins[name])
    return { gltf, missing: missing.size > 0 || unknown }
  } finally {
    for (const url of blobs.values()) URL.revokeObjectURL(url)
  }
}
