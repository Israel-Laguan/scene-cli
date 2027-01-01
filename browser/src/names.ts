/** The name of a file that a model refers to, as the tools ask for it: decoded, without `./` and doubled slashes. */
export function plain(uri: string): string {
  let name = uri
  try {
    name = decodeURIComponent(uri)
  } catch {
    // A stray percent sign is a part of the name.
  }
  return name.split('/').filter(part => part !== '' && part !== '.').join('/')
}

export const isModel = (path: string) => /\.(glb|gltf)$/i.test(path)

/** The files in the folder of a model and below it, with names relative to it. */
export function beside<T>(model: string, chosen: Map<string, T>): Map<string, T> {
  const folder = model.slice(0, model.lastIndexOf('/') + 1)
  return new Map([...chosen].filter(([path]) => path.startsWith(folder)).map(([path, file]) => [path.slice(folder.length), file]))
}
