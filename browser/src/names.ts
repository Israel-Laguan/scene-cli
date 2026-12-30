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
