import init, { type Output, Source } from '../pkg/model_tools_browser.js'
import type { Converted, Files, Job, Opened, Reply } from './job'

function text(error: unknown): string {
  // After a crash, freeing fails too. The first error is the useful one.
  if (error instanceof Error && 'suppressed' in error) return text(error.suppressed)
  return typeof error === 'string' ? error : `The tools stopped unexpectedly: ${error}`
}

async function open(source: Source, model: Files[0], beside: Map<string, File>): Promise<Opened> {
  const files = [model]
  for (const name of source.needs()) {
    const file = beside.get(name)
    if (!file) continue
    const bytes = new Uint8Array(await file.arrayBuffer())
    source.add(name, bytes)
    files.push([name, bytes])
  }
  const { summary } = JSON.parse(source.inspect())
  try {
    return { summary, files, ...JSON.parse(source.joints()) }
  } catch (error) {
    // The report explains a file that cannot be converted.
    return { summary, files, controls: [], joints: [], refused: text(error) }
  }
}

function converted(output: Output): Converted {
  // The model comes last there and first here.
  const files = output.names().map((name, i): Files[0] => [name, output.bytes(i) as Uint8Array<ArrayBuffer>]).reverse()
  return { ...JSON.parse(output.report()), files }
}

/** The page gets its own copy of each result, whose buffer moves to it. */
self.onmessage = async ({ data: { files, job } }: MessageEvent<{ files: Files, job: Job }>) => {
  let reply: Reply<Opened | Converted>
  try {
    await init()
    const [model, ...others] = files
    // Freed on every way out, so that a refused model leaves nothing behind in the module.
    using source = new Source(...model!)
    for (const file of others) source.add(...file)
    if (job.kind === 'open') reply = { value: await open(source, model!, job.beside) }
    else {
      using output = job.kind === 'optimize' ? source.optimize(job.profile, job.simplify) : source.canonicalize(job.map)
      reply = { value: converted(output) }
    }
  } catch (error) {
    reply = { error: text(error) }
  }
  self.postMessage(reply, { transfer: 'value' in reply ? reply.value.files.map(([, bytes]) => bytes.buffer) : [] })
}
