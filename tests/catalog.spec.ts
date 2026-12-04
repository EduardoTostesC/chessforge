import { expect, test } from '@playwright/test'
import type { GameInput, GameQuery, GameSummary } from '../src/domain/catalog'

test('importa vários PGNs pelo worker, exibe metadados, exclui partida e atualiza a visão geral', async ({ page }) => {
  await page.addInitScript(() => {
    const records: (GameInput & GameSummary)[] = []
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: async (command: string, args: { games?: GameInput[]; id?: number; query?: GameQuery }) => {
          if (command === 'load_local') return { settings: { theme: 'dark', enginePath: null }, workspace: null }
          if (command === 'list_catalog_games') {
            const filtered = records.filter((record) => {
              if (args.query?.result && record.result !== args.query.result) return false
              if (args.query?.source === 'pgn' && record.sources.length > 0) return false
              return true
            })
            return { games: filtered, nextCursor: null, totalCount: filtered.length }
          }
          if (command === 'load_catalog_game') return records.find((record) => record.id === args.id)?.pgn
          if (command === 'delete_catalog_game') {
            const index = records.findIndex((record) => record.id === args.id)
            if (index >= 0) records.splice(index, 1)
            return null
          }
          if (command === 'load_studio_overview') {
            return {
              totalGames: records.length,
              localPgnGames: records.length,
              chesscomGames: 0,
              lichessGames: 0,
              recentGames: records.slice(0, 5),
            }
          }
          if (command === 'import_catalog_games') {
            for (const game of args.games ?? []) {
              records.push({
                ...game,
                id: records.length + 1,
                plyCount: game.moves.length,
                sources: [],
                whiteRating: game.whiteElo ?? null,
                blackRating: game.blackElo ?? null,
              })
            }
            return { inserted: args.games?.length ?? 0, duplicates: 0 }
          }
          throw new Error(command)
        },
      },
    })
  })
  await page.goto('/')
  await page.getByRole('button', { name: 'Banco de partidas' }).click()
  const pgn = '[White "Álvaro"]\n[Black "Beatriz"]\n[WhiteElo "1810"]\n[ECO "C20"]\n[TimeControl "600+0"]\n\n1. e4 e5 1-0\n\n1. e5 *\n\n[White "Carla"]\n[Black "Diego"]\n\n1. d4 d5 1/2-1/2'
  await page.getByLabel('Selecionar PGN').setInputFiles({ name: 'partidas.pgn', mimeType: 'application/x-chess-pgn', buffer: Buffer.from(pgn) })
  await expect(page.getByText('Importação concluída.')).toBeVisible()
  await expect(page.getByRole('row')).toHaveCount(3)
  await expect(page.getByText('C20')).toBeVisible()
  await expect(page.getByText('1810')).toBeVisible()
  await expect(page.getByText('10+0')).toBeVisible()
  await expect(page.getByText('Primeiros registros rejeitados')).toBeVisible()

  // Exclui a partida Carla × Diego com confirmação em 2 passos.
  await page.getByRole('button', { name: 'Excluir Carla × Diego' }).click()
  await page.getByRole('button', { name: 'Confirmar' }).click()
  await expect(page.getByRole('row')).toHaveCount(2)

  // Verifica painel de Visão geral com resumo real do banco e abertura direta.
  await page.getByRole('button', { name: 'Visão geral', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Partidas recentes no banco' })).toBeVisible()
  await expect(page.locator('.overview-layout').getByText('Álvaro')).toBeVisible()

  // Abre pelo catálogo e verifica tabuleiro.
  await page.getByRole('button', { name: 'Banco de partidas', exact: true }).first().click()
  await page.getByRole('button', { name: 'Abrir Álvaro × Beatriz' }).click()
  await expect(page.getByRole('heading', { name: 'Análise', exact: true })).toBeVisible()
  await expect(page.getByText('Álvaro × Beatriz')).toBeVisible()
  await expect(page.getByText('Brancas a jogar')).toBeVisible()
  await page.getByRole('button', { name: 'Último lance' }).click()
  await expect(page.locator('[data-square=e5] .piece')).toBeVisible()
})
