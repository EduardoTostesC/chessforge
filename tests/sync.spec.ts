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
          if (command === 'load_local') return { settings: { theme: 'dark', enginePath: null }, workspace: null }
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
