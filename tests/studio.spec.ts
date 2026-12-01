import { expect, test } from '@playwright/test'

test('lances válidos por clique e arraste, histórico e inversão', async ({ page }) => {
  await page.goto('/')
  await page.locator('[data-square=e2]').click()
  await expect(page.locator('[data-square=e4] .target')).toBeVisible()
  await page.locator('[data-square=e5]').click()
  await expect(page.getByText('0 meios-lances')).toBeVisible()
  await page.locator('[data-square=e2]').click()
  await page.locator('[data-square=e4]').click()
  await expect(page.getByText('Pretas a jogar')).toBeVisible()
  await page.locator('[data-square=e7] .piece').dragTo(page.locator('[data-square=e5]'))
  await expect(page.getByText('2 meios-lances')).toBeVisible()
  await page.getByRole('button', { name: 'Lance anterior' }).click()
  await expect(page.locator('[data-square=e7] .piece')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await expect(page.locator('[data-square=e5] .piece')).toBeVisible()
  await page.getByRole('button', { name: 'Inverter' }).click()
  await expect(page.locator('.board .square').first()).toHaveAttribute('data-square', 'h1')
})

test('importa PGN, mantém posição após FEN inválida e oferece promoção', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByLabel('Texto PGN').fill('1. e4 e5 2. Nf3 *')
  await page.getByRole('button', { name: 'Importar PGN' }).click()
  await expect(page.getByRole('button', { name: '2. Nf3', exact: true })).toHaveAttribute('aria-current', 'step')
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByRole('button', { name: 'FEN', exact: true }).click()
  await page.getByLabel('Texto FEN').fill('casas inválidas')
  await page.getByRole('button', { name: 'Importar FEN' }).click()
  await expect(page.getByRole('alert')).toContainText('FEN inválida')
  await page.getByLabel('Texto FEN').fill('4k3/P7/8/8/8/8/8/4K3 w - - 0 18')
  await page.getByRole('button', { name: 'Importar FEN' }).click()
  await page.locator('[data-square=a7]').click()
  await page.locator('[data-square=a8]').click()
  await page.getByRole('button', { name: 'Cavalo' }).click()
  await expect(page.getByRole('button', { name: '18. a8=N', exact: true })).toBeVisible()
})

test('exporta PGN e navega pela visão geral e pela aparência', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  const exportEvent = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Exportar PGN atual' }).click()
  expect((await exportEvent).suggestedFilename()).toBe('chessforge-partida.pgn')
  await page.getByRole('button', { name: 'Fechar' }).click()
  await page.getByRole('button', { name: 'Visão geral', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Estudo salvo' })).toBeVisible()
  await page.getByRole('button', { name: 'Configurações', exact: true }).click()
  await page.getByRole('button', { name: 'Claro', exact: true }).click()
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'light')
  await page.getByRole('button', { name: 'Análise de partidas', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Tabuleiro de análise' })).toBeVisible()
})

test('cancela análise automaticamente ao mudar de posição sem exibir erro e mantém tema desbloqueado', async ({ page }) => {
  const consoleErrors: string[] = []
  page.on('console', (msg) => { if (msg.type() === 'error') consoleErrors.push(msg.text()) })

  await page.addInitScript(() => {
    let rejectPending: ((reason?: unknown) => void) | null = null
    let cancelledCount = 0
    const callbacks = new Map<number, (value: object) => void>()
    let nextCallback = 1
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCallback++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string) => {
          if (command === 'load_local') {
            return { settings: { theme: 'dark', enginePath: 'C:\\stockfish.exe' }, workspace: null }
          }
          if (command === 'save_settings') return null
          if (command === 'list_player_profiles') return []
          if (command === 'analyze_position') {
            return new Promise((_resolve, reject) => { rejectPending = reject })
          }
          if (command === 'cancel_analysis') {
            cancelledCount++
            rejectPending?.('Análise cancelada.')
            rejectPending = null
            return null
          }
          throw new Error(command)
        },
      },
      __getCancelledCount: () => cancelledCount,
    })
  })

  await page.goto('/')
  await page.getByRole('button', { name: 'Analisar posição' }).click()
  await expect(page.getByRole('button', { name: 'Cancelar análise' })).toBeVisible()
  // Tema continua acessível em Configurações mesmo durante análise.
  await page.getByRole('button', { name: 'Configurações', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Claro', exact: true })).toBeEnabled()
  await page.getByRole('button', { name: 'Claro', exact: true }).click()
  await expect(page.locator('.app')).toHaveAttribute('data-theme', 'light')
  // Voltar e jogar um lance cancela a análise anterior sem erro vermelho.
  await page.getByRole('button', { name: 'Análise de partidas', exact: true }).click()
  await page.locator('[data-square=e2]').click()
  await page.locator('[data-square=e4]').click()
  await expect(page.getByRole('button', { name: 'Analisar posição' })).toBeVisible()
  await expect(page.locator('.engine-panel .error')).toHaveCount(0)
  expect(await page.evaluate(() => (window as unknown as { __getCancelledCount: () => number }).__getCancelledCount())).toBe(1)
  expect(consoleErrors).toEqual([])
})

test('permite explorar variantes no meio da partida, indica captura en passant, atalhos e PV clicável', async ({ page }) => {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (value: object) => void>()
    let nextCallback = 1
    let progressDelivered = 0
    const lines = [
      { rank: 1, depth: 18, score: { kind: 'cp', value: 45 }, bound: null, pv: ['g1f3', 'b8c6'], nodes: 10000, nps: 500000, wdl: [280, 620, 100] },
      { rank: 2, depth: 18, score: { kind: 'cp', value: 20 }, bound: null, pv: ['f1c4', 'g8f6'], nodes: 10000, nps: 500000, wdl: [220, 680, 100] },
    ]
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCallback++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string, payload?: unknown) => {
          if (command === 'load_local') {
            return { settings: { theme: 'dark', enginePath: 'C:\\stockfish.exe' }, workspace: null }
          }
          if (command === 'analyze_position') {
            const { updates, requestId } = payload as { updates: { id: number }; requestId: number }
            // Evento de outra requisição (obsoleto) deve ser ignorado pela interface.
            callbacks.get(updates.id)?.({ index: 0, message: { event: 'progress', requestId: requestId + 999, engine: 'Stockfish 19', nnueNetwork: null, depth: 30, seldepth: null, nodes: 1, nps: 1, elapsedMs: 1, bestMove: 'a2a3', lines: [{ ...lines[0], score: { kind: 'cp', value: -900 }, pv: ['a2a3'] }] } })
            callbacks.get(updates.id)?.({ index: 1, message: { event: 'progress', requestId, engine: 'Stockfish 19', nnueNetwork: 'nn-test.nnue', depth: 18, seldepth: 24, nodes: 10000, nps: 500000, elapsedMs: 20, bestMove: 'g1f3', lines } })
            progressDelivered++
            return { requestId, engine: 'Stockfish 19', nnueNetwork: 'nn-test.nnue', bestMove: 'g1f3', depth: 18, lines }
          }
          return null
        },
      },
      __getProgressDelivered: () => progressDelivered,
    })
  })

  await page.goto('/')
  // Importa uma partida e volta ao meio dela para testar exploração sem destruir a linha principal.
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByLabel('Texto PGN').fill('1. e4 e5 2. d4 d5 3. exd5 Qxd5 *')
  await page.getByRole('button', { name: 'Importar PGN' }).click()
  await page.getByRole('button', { name: '1... e5', exact: true }).click()

  // Analisa na posição após 1... e5: exibe barra de avaliação, seta do melhor lance e PVs clicáveis.
  await page.getByRole('button', { name: 'Analisar posição' }).click()
  await expect(page.locator('.eval-bar')).toHaveAttribute('aria-valuetext', 'Avaliação +0,45')
  await expect(page.locator('.eval-bar')).toContainText('0,5')
  await expect(page.locator('.board-arrows .arrow-engine')).toHaveCount(1)
  await expect(page.locator('.wdl-bar')).toBeVisible()
  // O evento de progresso da requisição correta foi entregue pelo Channel; o obsoleto (−9,00) nunca foi exibido.
  expect(await page.evaluate(() => (window as unknown as { __getProgressDelivered: () => number }).__getProgressDelivered())).toBe(1)
  await expect(page.locator('.engine-results')).not.toContainText('−9,00')

  // Clicar na linha da engine joga 2. Nf3 abrindo Linha de exploração sem perder 2. d4 d5.
  await page.locator('.pv-button').first().click()
  await expect(page.getByText('Linha de exploração', { exact: true })).toBeVisible()
  await expect(page.locator('[data-square=f3] .piece')).toBeVisible()

  // Voltar à linha principal restaura a partida original intacta.
  await page.getByRole('button', { name: 'Voltar à linha principal' }).click()
  await expect(page.getByText('Linha de exploração', { exact: true })).toHaveCount(0)
  await page.keyboard.press('End')
  await expect(page.locator('[data-square=d5] .piece')).toBeVisible()

  // Atalho F inverte o tabuleiro.
  await page.keyboard.press('f')
  await expect(page.locator('.board .square').first()).toHaveAttribute('data-square', 'h1')

  // En passant exibe anel de captura (.target.capture) na casa vazia d6.
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByLabel('Texto PGN').fill('1. e4 a6 2. e5 d5 *')
  await page.getByRole('button', { name: 'Importar PGN' }).click()
  await page.locator('[data-square=e5]').click()
  await expect(page.locator('[data-square=d6] .target.capture')).toBeVisible()
})

test('bloqueia atalhos por trás do modal de promoção, protege PGN ao clicar em PV e salva estudo', async ({ page }) => {
  await page.addInitScript(() => {
    let savedWorkspace: { pgn: string; cursor: number; flipped: boolean } | null = null
    const callbacks = new Map<number, (value: object) => void>()
    let nextCallback = 1
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCallback++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string, payload?: unknown) => {
          if (command === 'load_local') {
            return { settings: { theme: 'dark', enginePath: 'C:\\stockfish.exe' }, workspace: savedWorkspace }
          }
          if (command === 'save_workspace') {
            savedWorkspace = (payload as { workspace: { pgn: string; cursor: number; flipped: boolean } }).workspace
            return null
          }
          if (command === 'analyze_position') {
            return {
              engine: 'Stockfish 19',
              bestMove: 'd7d5',
              lines: [
                { rank: 1, depth: 14, score: { kind: 'cp', value: 15 }, bound: null, pv: ['d7d5'], nodes: 5000, nps: 400000, wdl: null },
              ],
            }
          }
          return null
        },
      },
      __getSavedWorkspace: () => savedWorkspace,
    })
  })

  await page.goto('/')
  // Estudo aberto no último lance: clicar na PV abre exploração sem mutar o PGN salvo.
  await page.locator('[data-square=e2]').click()
  await page.locator('[data-square=e4]').click()
  await page.getByRole('button', { name: 'Salvar estudo' }).click()
  await expect(page.getByRole('button', { name: 'Estudo salvo' })).toBeVisible()

  await page.getByRole('button', { name: 'Analisar posição' }).click()
  await page.locator('.pv-button').first().click()
  await expect(page.getByText('Linha de exploração', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Voltar à linha principal' }).click()
  await expect(page.getByRole('button', { name: 'Estudo salvo' })).toBeVisible()

  // Modal de promoção bloqueia atalhos globais (ArrowLeft e Shift+F) por trás do diálogo.
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByRole('button', { name: 'FEN', exact: true }).click()
  await page.getByLabel('Texto FEN').fill('4k3/P7/8/8/8/8/8/4K3 w - - 0 1')
  await page.getByRole('button', { name: 'Importar FEN' }).click()
  await page.locator('[data-square=a7]').click()
  await page.locator('[data-square=a8]').click()
  await expect(page.getByRole('dialog', { name: 'Escolha da promoção' })).toBeVisible()
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Shift+F')
  await expect(page.getByRole('dialog', { name: 'Escolha da promoção' })).toBeVisible()
  await expect(page.locator('.board .square').first()).toHaveAttribute('data-square', 'a8')
  await page.getByRole('button', { name: 'Dama' }).click()
  await expect(page.getByText('a8=Q')).toBeVisible()
})
