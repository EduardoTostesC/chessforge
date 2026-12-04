import type { GameOwnership } from '../domain/catalog'
import { desktop, describeError } from './desktop'
import type { WorkerReport } from './pgn-import.worker'

export type ImportProgress = {
  inserted: number
  duplicates: number
  rejected: number
  errors: string[]
}

export function importCatalogFile(
  file: File,
  signal: AbortSignal,
  onProgress: (progress: ImportProgress) => void,
  options?: { ownership?: GameOwnership | null; profileId?: number | null },
) {
  return new Promise<{ cancelled: boolean; error?: string }>((resolve) => {
    if (signal.aborted) return resolve({ cancelled: true })
    const worker = new Worker(new URL('./pgn-import.worker.ts', import.meta.url), { type: 'module' })
    let progress: ImportProgress = { inserted: 0, duplicates: 0, rejected: 0, errors: [] }
    let saving = false

    function finish(error?: string) {
      worker.terminate()
      signal.removeEventListener('abort', abort)
      resolve({ cancelled: signal.aborted, error })
    }

    function abort() {
      worker.terminate()
      if (!saving) finish()
    }

    signal.addEventListener('abort', abort, { once: true })
    worker.onerror = () => finish('O importador PGN foi interrompido.')
    worker.onmessage = async (event: MessageEvent<WorkerReport>) => {
      const report = event.data
      if (report.type === 'done') return finish()
      if (report.type === 'error') return finish(report.message)
      if (signal.aborted) return finish()

      saving = true
      try {
        const counts = report.games.length ? await desktop.importCatalogGames(report.games) : { inserted: 0, duplicates: 0 }
        progress = {
          inserted: progress.inserted + counts.inserted,
          duplicates: progress.duplicates + counts.duplicates,
          rejected: progress.rejected + report.rejected,
          errors: [...progress.errors, ...report.errors].slice(0, 4),
        }
        onProgress(progress)
        if (signal.aborted) finish()
        else worker.postMessage({ type: 'continue' })
      } catch (error) {
        finish(describeError(error))
      } finally {
        saving = false
      }
    }
    worker.postMessage({
      type: 'start',
      file,
      ownership: options?.ownership ?? null,
      profileId: options?.profileId ?? null,
    })
  })
}
