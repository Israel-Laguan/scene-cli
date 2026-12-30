import { type JSONDocument, WebIO } from '@gltf-transform/core'
import { ALL_EXTENSIONS, EXTMeshoptCompression, EXTTextureWebP, KHRMeshQuantization } from '@gltf-transform/extensions'
import { compressTexture, dedup, dequantize, inspect, prune, resample, simplify, textureCompress, weld } from '@gltf-transform/functions'
import { MeshoptDecoder, MeshoptSimplifier } from 'meshoptimizer'
import { plain } from '../src/names'
import { type Files, repeat, serve } from './job'

/** `WebIO` reads files beside a GLB only from the network. */
function parse(files: Files): JSONDocument {
  const [[, glb], ...others] = files as [Files[0], ...Files]
  const view = new DataView(glb.buffer)
  const end = 20 + view.getUint32(12, true)
  const json = JSON.parse(new TextDecoder().decode(glb.subarray(20, end)))
  // Resources are found by the address as it is written in the model.
  const beside = new Map(others)
  const addresses: string[] = [...json.images ?? [], ...json.buffers ?? []].flatMap(({ uri }: { uri?: string }) => uri && !uri.startsWith('data:') ? [uri] : [])
  return { json, resources: { ...Object.fromEntries(addresses.map(uri => [uri, beside.get(plain(uri))!])), '@glb.bin': glb.slice(end + 8) } }
}

serve(async ({ files, step, runs }) => {
  await Promise.all([MeshoptDecoder.ready, MeshoptSimplifier.ready])
  const io = new WebIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({ 'meshopt.decoder': MeshoptDecoder })
  return repeat(runs, async () => {
    const document = await io.readJSON(parse(files))
    if (step === 'inspect') return [new TextEncoder().encode(JSON.stringify(inspect(document)))]
    // Bevy reads none of these, so both versions unpack them.
    const packed = document.getRoot().listExtensionsUsed().filter(e => [EXTMeshoptCompression, EXTTextureWebP, KHRMeshQuantization].some(type => e instanceof type))
    await document.transform(dequantize(), textureCompress({ targetFormat: 'png', formats: /webp/ }))
    for (const extension of packed) extension.dispose()
    if (step === 'cinematic') {
      await document.transform(weld(), simplify({ simplifier: MeshoptSimplifier, ratio: 0.75, error: 0.003 }))
      // Resizing also encodes textures again that are small enough, so leave those out. It cannot read KTX2.
      const large = document.getRoot().listTextures().filter(t => /png|jpeg/.test(t.getMimeType()) && Math.max(...t.getSize() ?? [0]) > 2048)
      await Promise.all(large.map(texture => compressTexture(texture, { resize: [2048, 2048] })))
    }
    await document.transform(dedup(), resample({ tolerance: step === 'cinematic' ? 1e-4 : 0 }), prune())
    return [await io.writeBinary(document)]
  })
})
