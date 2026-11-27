import { expect, test } from '@playwright/test'
import type { GameInput, GameSummary } from '../src/domain/catalog'

test('importa vários PGNs pelo worker e leva a partida escolhida à mesa', async ({ page }) => {
  await page.addInitScript(() => {
    const records: (GameInput & GameSummary)[] = []
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: async (command: string, args: { games: GameInput[]; id: number }) => {
          if (command === 'load_local') return { settings: { theme: 'dark', enginePath: null }, workspace: null }
          if (command === 'list_catalog_games') return { games: records, nextCursor: null }
          if (command === 'load_catalog_game') return records.find((record) => record.id === args.id)?.pgn
          if (command === 'import_catalog_games') {
            for (const game of args.games) records.push({ ...game, id: records.length + 1, plyCount: game.moves.length, sources: [] })
            return { inserted: args.games.length, duplicates: 0 }
          }
          throw new Error(command)
        },
      },
    })
  })
  await page.goto('/')
  await page.getByRole('button', { name: 'Banco de partidas' }).click()
  const pgn = '[White "Álvaro"]\n[Black "Beatriz"]\n\n1. e4 e5 1-0\n\n1. e5 *\n\n[White "Carla"]\n[Black "Diego"]\n\n1. d4 d5 1/2-1/2'
  await page.getByLabel('Selecionar PGN').setInputFiles({ name: 'partidas.pgn', mimeType: 'application/x-chess-pgn', buffer: Buffer.from(pgn) })
  await expect(page.getByText('Importação concluída.')).toBeVisible()
  await expect(page.getByRole('row')).toHaveCount(3)
  await expect(page.getByText('Primeiros registros rejeitados')).toBeVisible()
  await page.getByRole('button', { name: 'Abrir Álvaro × Beatriz' }).click()
  await expect(page.getByRole('heading', { name: 'Análise de partidas' })).toBeVisible()
  await expect(page.getByText('Álvaro × Beatriz')).toBeVisible()
  await expect(page.getByText('Brancas a jogar')).toBeVisible()
  await page.getByRole('button', { name: 'Último lance' }).click()
  await expect(page.locator('[data-square=e5] .piece')).toBeVisible()
})
