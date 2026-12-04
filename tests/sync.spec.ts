import { expect, test } from '@playwright/test'
import type { GameSummary } from '../src/domain/catalog'
import type { SyncCounts, SyncRequest, ValidationReply } from '../src/infrastructure/sync'

test('valida o PGN recebido no worker, exibe sua origem e permite cancelar uma nova sincronização', async ({ page }) => {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (value: object) => void>()
    let nextCallback = 1
    const games: GameSummary[] = []
    let run = 0
    let current: { id: number; index: number; resolve: (counts: SyncCounts) => void } | undefined
    const empty: SyncCounts = { inserted: 0, duplicates: 0, rejected: 0, skipped: 0, cachedArchives: 0, cancelled: false }
    const send = (message: object) => {
      if (current) callbacks.get(current.id)?.({ index: current.index++, message })
    }
    const complete = (counts: SyncCounts) => {
      if (!current) throw new Error('Sem sincronização ativa')
      callbacks.get(current.id)?.({ index: current.index, end: true })
      current.resolve(counts)
      current = undefined
    }
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCallback++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string, payload: unknown) => {
          if (command === 'load_local') return { settings: { theme: 'dark', enginePath: null, syncOnStartup: false }, workspace: null }
          if (command === 'list_player_profiles') return []
          if (command === 'list_sync_runs') return []
          if (command === 'list_rejected_sync_games') return []
          if (command === 'list_deleted_tombstones') return []
          if (command === 'list_catalog_games') return { games, nextCursor: null, totalCount: games.length }
          if (command === 'sync_public_games') {
            const { request, updates } = payload as { request: SyncRequest; updates: { id: number } }
            if (request.platform !== 'lichess' || request.username !== 'alice') throw new Error('Conta inesperada')
            return new Promise<SyncCounts>((resolve) => {
              current = { id: updates.id, index: 0, resolve }
              run++
              send({ type: 'started', run })
              send({ type: 'status', text: 'Baixando partidas…' })
              if (run === 1) send({ type: 'validate', run, batch: 1, pgns: ['[White "Alice"]\n\n1. e4 1-0'] })
            })
          }
          if (command === 'validate_sync_batch') {
            const reply = payload as ValidationReply
            const game = reply.rows[0]
            if (reply.run !== run || reply.batch !== 1 || game?.moves[0] !== 'e2e4') {
              throw new Error('Lote inválido')
            }
            games.push({ ...game, id: 1, plyCount: 1, sources: ['lichess'] })
            complete({ ...empty, inserted: 1 })
            return
          }
          if (command === 'cancel_public_sync') {
            if ((payload as { run: number }).run !== run) throw new Error('Identificador de cancelamento errado')
            complete({ ...empty, cancelled: true })
            return
          }
          throw new Error(command)
        },
      },
    })
  })
  await page.goto('/')
  await page.getByRole('button', { name: 'Integrações', exact: true }).click()
  await page.getByLabel('Plataforma', { exact: true }).selectOption('lichess')
  await page.getByLabel('Nome de usuário', { exact: true }).fill('  alice  ')
  await page.getByRole('button', { name: 'Sincronizar partidas' }).click()
  await expect(page.getByText('Sincronização concluída.')).toBeVisible()
  await page.getByRole('button', { name: 'Banco de partidas', exact: true }).last().click()
  await expect(page.getByRole('cell', { name: 'Lichess' })).toBeVisible()
  await page.getByRole('button', { name: 'Integrações', exact: true }).click()
  await page.getByRole('button', { name: 'Sincronizar partidas' }).click()
  await expect(page.getByText('Baixando partidas…')).toBeVisible()
  await page.getByRole('button', { name: 'Cancelar sincronização' }).click()
  await expect(page.getByText('Sincronização cancelada.')).toBeVisible()
})

test('cria perfil local, vincula múltiplas contas, persiste vínculos, exibe histórico e retoma sincronização falha', async ({ page }) => {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (value: object) => void>()
    let nextCallback = 1
    let nextProfileId = 1
    let nextAccountId = 1
    const profiles: {
      id: number
      displayName: string
      isPrimary: boolean
      personalGameCount: number
      accounts: {
        id: number
        profileId: number
        platform: 'chesscom' | 'lichess'
        username: string
        displayUsername: string
        autoSync: boolean
        lastSyncedAtMs: number | null
        lastReconciledAtMs: number | null
        gameCount: number
      }[]
    }[] = []
    const runs: {
      id: number
      accountId: number | null
      platform: 'chesscom' | 'lichess'
      username: string
      mode: 'incremental' | 'full' | 'reconcile' | 'startup'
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
    }[] = [{
      id: 99,
      accountId: null,
      platform: 'chesscom',
      username: 'edu_cc',
      mode: 'full',
      status: 'failed',
      startedAtMs: Date.now() - 60_000,
      finishedAtMs: Date.now() - 30_000,
      inserted: 4,
      duplicates: 0,
      skipped: 0,
      rejected: 0,
      cachedArchives: 1,
      resumeCursor: 'month:2025/08',
      lastMessage: 'Interrompida',
      errorMessage: 'HTTP 429',
    }]
    let resumedFrom: number | null = null

    Object.assign(window, {
      isTauri: true,
      __getResumedFrom: () => resumedFrom,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCallback++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string, payload: Record<string, unknown>) => {
          if (command === 'load_local') return { settings: { theme: 'dark', enginePath: null, syncOnStartup: false }, workspace: null }
          if (command === 'list_player_profiles') return structuredClone(profiles)
          if (command === 'save_player_profile') {
            const input = payload.profile as { displayName: string; isPrimary?: boolean }
            const created = { id: nextProfileId++, displayName: input.displayName, isPrimary: true, personalGameCount: 0, accounts: [] }
            profiles.push(created)
            return structuredClone(created)
          }
          if (command === 'upsert_player_account') {
            const input = payload.account as { profileId: number; platform: 'chesscom' | 'lichess'; username: string; autoSync?: boolean }
            const prof = profiles.find((p) => p.id === input.profileId)!
            const acc = {
              id: nextAccountId++,
              profileId: input.profileId,
              platform: input.platform,
              username: input.username.toLowerCase(),
              displayUsername: input.username,
              autoSync: input.autoSync ?? true,
              lastSyncedAtMs: null,
              lastReconciledAtMs: null,
              gameCount: 0,
            }
            prof.accounts.push(acc)
            return structuredClone(acc)
          }
          if (command === 'list_sync_runs') return structuredClone(runs)
          if (command === 'list_rejected_sync_games') return []
          if (command === 'list_deleted_tombstones') return []
          if (command === 'list_catalog_games') return { games: [], nextCursor: null, totalCount: 0 }
          if (command === 'sync_public_games') {
            const req = payload.request as { platform: 'chesscom' | 'lichess'; username: string; resumeRunId?: number | null }
            const updates = payload.updates as { id: number }
            if (req.resumeRunId) resumedFrom = req.resumeRunId
            callbacks.get(updates.id)?.({ index: 0, message: { type: 'started', run: 1 } })
            callbacks.get(updates.id)?.({ index: 1, end: true })
            runs.unshift({
              id: 100 + runs.length,
              accountId: null,
              platform: req.platform,
              username: req.username,
              mode: 'full',
              status: 'completed',
              startedAtMs: Date.now(),
              finishedAtMs: Date.now(),
              inserted: 2,
              duplicates: 0,
              skipped: 0,
              rejected: 0,
              cachedArchives: 0,
              resumeCursor: '',
              lastMessage: 'Concluída',
              errorMessage: '',
            })
            return { inserted: 2, duplicates: 0, skipped: 0, rejected: 0, cachedArchives: 0, cancelled: false }
          }
          throw new Error(command)
        },
      },
    })
  })

  await page.goto('/')
  await page.getByRole('button', { name: 'Integrações', exact: true }).click()

  // Cria perfil local e vincula conta Chess.com e conta Lichess ao mesmo perfil.
  await page.getByLabel('Novo perfil local').fill('Eduardo')
  await page.getByRole('button', { name: 'Criar perfil' }).click()
  await expect(page.getByText('Perfil "Eduardo" salvo.')).toBeVisible()

  await page.getByLabel('Usuário para vincular a Eduardo').fill('edu_cc')
  await page.getByRole('button', { name: 'Vincular conta' }).click()
  await expect(page.locator('.account-card').getByText('edu_cc')).toBeVisible()

  await page.getByLabel('Plataforma da conta').selectOption('lichess')
  await page.getByLabel('Usuário para vincular a Eduardo').fill('edu_li')
  await page.getByRole('button', { name: 'Vincular conta' }).click()
  await expect(page.locator('.account-card').getByText('edu_li')).toBeVisible()

  // Retoma execução interrompida por HTTP 429 diretamente pelo histórico.
  await expect(page.getByRole('heading', { name: 'Histórico de sincronizações' })).toBeVisible()
  await page.getByRole('button', { name: 'Retomar' }).click()
  await expect(page.getByText('Sincronização concluída.')).toBeVisible()
  expect(await page.evaluate(() => (window as unknown as { __getResumedFrom: () => number | null }).__getResumedFrom())).toBe(99)
})
