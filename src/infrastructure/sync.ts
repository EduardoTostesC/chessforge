import { Channel, invoke } from '@tauri-apps/api/core'
import type { GameInput, NormalizedModality } from '../domain/catalog'
import { describeError } from './desktop'

export type Platform = 'chesscom' | 'lichess'
export type SyncMode = 'incremental' | 'full' | 'reconcile' | 'startup'

export type SyncRequest = {
  platform: Platform
  username: string
  fullHistory: boolean
  accountId?: number | null
  mode?: SyncMode
  resumeRunId?: number | null
  modalities?: NormalizedModality[] | null
}

export type SyncCounts = {
  inserted: number
  duplicates: number
  skipped: number
  rejected: number
  cachedArchives: number
  cancelled: boolean
}

export type SyncRunRecord = {
  id: number
  accountId: number | null
  platform: Platform
  username: string
  mode: SyncMode
  status: 'running' | 'completed' | 'cancelled' | 'failed'
  startedAtMs: number
  finishedAtMs: number | null
  inserted: number
  duplicates: number
  skipped: number
  rejected: number
  cachedArchives: number
  resumeCursor: string
  lastMessage: string
  errorMessage: string
}

export type RejectedSyncGame = {
  id: number
  runId: number | null
  accountId: number | null
  platform: Platform
  username: string
  externalId: string
  sourceUrl: string
  rawPgn: string
  reason: string
  attempts: number
  createdAtMs: number
  updatedAtMs: number
}

export type ValidationRequest = { run: number; batch: number; pgns: string[] }
export type ValidationReply = { run: number; batch: number; rows: (GameInput | null)[] }

type Update =
  | { type: 'started'; run: number }
  | { type: 'status'; text: string }
  | ({ type: 'validate' } & ValidationRequest)
  | { type: 'progress'; counts: SyncCounts }

export async function syncPublicGames(
  request: SyncRequest,
  signal: AbortSignal,
  onStatus: (text: string) => void,
  onProgress: (counts: SyncCounts) => void,
) {
  const peer = new Worker(new URL('./remote-validation.worker.ts', import.meta.url), { type: 'module' })
  const updates = new Channel<Update>()
  let run: number | undefined
  let validationError = ''

  function cancel() {
    peer.terminate()
    if (run !== undefined) {
      void invoke('cancel_public_sync', { run }).catch((error: unknown) => {
        validationError ||= describeError(error)
      })
    }
  }

  function fail(error: unknown) {
    if (signal.aborted) return
    validationError ||= describeError(error)
    cancel()
  }

  updates.onmessage = (update) => {
    if (update.type === 'started') {
      run = update.run
      if (signal.aborted || validationError) cancel()
    } else if (update.type === 'status' && !signal.aborted) {
      onStatus(update.text)
    } else if (update.type === 'progress') {
      onProgress(update.counts)
    } else if (update.type === 'validate' && !signal.aborted && !validationError) {
      peer.postMessage(update)
    }
  }
  peer.onmessage = (event: MessageEvent<ValidationReply>) => {
    if (signal.aborted || validationError) return
    void invoke('validate_sync_batch', event.data).catch(fail)
  }
  peer.onerror = () => fail('A validação das partidas foi interrompida.')
  signal.addEventListener('abort', cancel, { once: true })
  try {
    const result = await invoke<SyncCounts>('sync_public_games', { request, updates })
    if (validationError) throw new Error(validationError)
    return result
  } finally {
    signal.removeEventListener('abort', cancel)
    peer.terminate()
  }
}
