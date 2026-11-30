import { catalogGame, type GameInput, type GameOwnership } from '../domain/catalog'
import { MAX_PGN_BYTES } from '../domain/chess'
import { pgnRecords } from '../domain/pgn-stream'

export type ImportBatch = {
  type: 'batch'
  games: GameInput[]
  rejected: number
  errors: string[]
}
export type WorkerReport = ImportBatch | { type: 'done' } | { type: 'error'; message: string }
type WorkerRequest =
  | { type: 'start'; file: File; ownership?: GameOwnership | null; profileId?: number | null }
  | { type: 'continue' }

const MAX_BATCH_BYTES = 1024 * 1024
const BATCH_SIZE = 40
const encoder = new TextEncoder()
let resume: (() => void) | undefined

self.onmessage = (event: MessageEvent<WorkerRequest>) => {
  const request = event.data
  if (request.type === 'continue') {
    resume?.()
  } else {
    void importFile(request.file, { ownership: request.ownership ?? null, profileId: request.profileId ?? null }).catch((error: unknown) => {
      postMessage({ type: 'error', message: error instanceof TypeError
        ? 'Não foi possível ler o arquivo. Selecione um PGN em UTF-8.'
        : error instanceof Error ? error.message : String(error),
      } satisfies WorkerReport)
    })
  }
}

async function* fileText(file: File) {
  const reader = file.stream().pipeThrough(new TextDecoderStream('utf-8', { fatal: true })).getReader()
  try {
    for (;;) {
      const chunk = await reader.read()
      if (chunk.done) return
      yield chunk.value
    }
  } finally {
    await reader.cancel()
    reader.releaseLock()
  }
}

async function importFile(file: File, options: { ownership?: GameOwnership | null; profileId?: number | null }) {
  let batch: ImportBatch = { type: 'batch', games: [], rejected: 0, errors: [] }
  let bytes = 0
  let count = 0

  async function flush() {
    if (!batch.games.length && !batch.rejected) return
    await new Promise<void>((resolve) => {
      resume = resolve
      postMessage(batch)
    })
    resume = undefined
    batch = { type: 'batch', games: [], rejected: 0, errors: [] }
    bytes = 0
  }

  for await (const record of pgnRecords(fileText(file))) {
    count++
    const size = encoder.encode(record.pgn).length
    if (batch.games.length + batch.rejected >= BATCH_SIZE || bytes + size > MAX_BATCH_BYTES) await flush()
    try {
      if (record.truncated || size > MAX_PGN_BYTES) throw new Error('PGN acima de 256 KiB.')
      batch.games.push(catalogGame(record.pgn, options))
      bytes += size
    } catch (error) {
      batch.rejected++
      if (batch.errors.length < 4) {
        batch.errors.push(`Registro ${count} · ${error instanceof Error ? error.message : String(error)}`)
      }
    }
  }
  await flush()
  postMessage({ type: 'done' } satisfies WorkerReport)
}
