import { expect, test } from '@playwright/test'

/**
 * Suíte obrigatória de regressão (Etapa 18.1) para o bug crítico da análise de variantes
 * em GameReview: garante que a EvalBar nunca congele em 0,1 ou inverta artificialmente
 * ao explorar variantes, que respostas obsoletas/fora de ordem sejam descartadas, que o
 * histórico completo seja enviado à engine, que a inversão visual preserve a matemática,
 * que a troca rápida de partidas e conclusão da fila não corrompam a exploração e que a
 * engine embarcada (enginePath=null + embeddedEngineAvailable=true) funcione sem bloqueios.
 */
test('regressão 18.1: variantes na revisão disparam análise real, atualizam EvalBar corretamente, descartam respostas fora de ordem e preservam histórico', async ({ page }) => {
  const game1Pgn = `[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.01"]
[White "Eduardo"]
[Black "Rival"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 1-0`

  const game2Pgn = `[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.02"]
[White "Eduardo"]
[Black "SegundoRival"]
[Result "0-1"]

1. d4 d5 2. c4 e6 0-1`

  const makeDetail = (id: number, white: string, black: string, pgn: string, moves: unknown[]) => ({
    id: 100 + id,
    gameId: id,
    white,
    black,
    whiteElo: 1750,
    blackElo: 1740,
    result: id === 1 ? '1-0' : '0-1',
    playedOn: id === 1 ? '2026.12.01' : '2026.12.02',
    openingName: id === 1 ? 'Ruy Lopez' : 'Queen\'s Gambit Declined',
    eco: id === 1 ? 'C70' : 'D30',
    timeControlRaw: '600+0',
    pgn,
    engineName: 'Stockfish 19',
    nnueNetwork: 'nn-1c0000000000.nnue',
    algoVersion: 'cf-eval-v1',
    profileName: 'Padrão',
    budget: { profileName: 'Padrão', depth: 16, timeMs: 4000, multiPv: 3 },
    status: 'completed',
    summary: {
      totalPlies: moves.length,
      evaluatedPlies: moves.length,
      coveragePct: 100,
      lowConfidencePlies: 0,
      whiteAccuracy: 91.2,
      blackAccuracy: 88.4,
      whiteAcpl: 18,
      blackAcpl: 24,
      whiteAcplSamples: Math.ceil(moves.length / 2),
      blackAcplSamples: Math.floor(moves.length / 2),
      whiteCounts: { best: 2, good: 1, inaccuracy: 0, mistake: 0, blunder: 0, incomplete: 0 },
      blackCounts: { best: 2, good: 1, inaccuracy: 0, mistake: 0, blunder: 0, incomplete: 0 },
      criticalPlies: [2],
    },
    elapsedMs: 900,
    totalNodes: 120000,
    cacheHits: 0,
    errorMessage: '',
    createdAtMs: 1764450000000,
    updatedAtMs: 1764450000900,
    moves,
  })

  const detail1 = makeDetail(1, 'Eduardo', 'Rival', game1Pgn, [
    {
      ply: 1, side: 'white', moveUci: 'e2e4', moveSan: 'e4',
      fenBefore: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      fenAfter: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1',
      evalBefore: { whiteScore: { kind: 'cp', value: 20 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [240, 660, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 10 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [230, 670, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 51.8, winPctAfter: 50.9, winPctLoss: 0.9,
      wdlExpectedBefore: 57, wdlExpectedAfter: 56.5, cpl: 10, accuracy: 98.0,
      classification: 'best', bestMoveUci: 'e2e4', alternatives: [], reason: 'Melhor lance (+0,10).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 598, timeSpentSec: 2,
    },
    {
      ply: 2, side: 'black', moveUci: 'e7e5', moveSan: 'e5',
      fenBefore: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1',
      fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2',
      evalBefore: { whiteScore: { kind: 'cp', value: 10 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [230, 670, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 10 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [230, 670, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 49.1, winPctAfter: 49.1, winPctLoss: 0,
      wdlExpectedBefore: 43.5, wdlExpectedAfter: 43.5, cpl: 0, accuracy: 100.0,
      classification: 'best', bestMoveUci: 'e7e5',
      alternatives: [
        { rank: 1, moveUci: 'c7c5', moveSan: '1... c5', pvUci: ['c7c5', 'g1f3'], pvSan: '1... c5 2. Nf3', whiteScore: { kind: 'cp', value: 15 }, depth: 16, bound: null, wdlWhite: [235, 665, 100] },
      ],
      reason: 'Resposta principal (+0,10).',
      isCritical: true, lowConfidence: false, budgetComparable: true, clockSec: 595, timeSpentSec: 5,
    },
    {
      ply: 3, side: 'white', moveUci: 'g1f3', moveSan: 'Nf3',
      fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2',
      fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
      evalBefore: { whiteScore: { kind: 'cp', value: 10 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [230, 670, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 12 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [232, 668, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 50.9, winPctAfter: 51.1, winPctLoss: 0,
      wdlExpectedBefore: 56.5, wdlExpectedAfter: 56.6, cpl: 0, accuracy: 100,
      classification: 'best', bestMoveUci: 'g1f3', alternatives: [], reason: 'Desenvolvimento clássico (+0,12).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 590, timeSpentSec: 8,
    },
    {
      ply: 4, side: 'black', moveUci: 'b8c6', moveSan: 'Nc6',
      fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
      fenAfter: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3',
      evalBefore: { whiteScore: { kind: 'cp', value: 12 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [232, 668, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 12 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [232, 668, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 48.9, winPctAfter: 48.9, winPctLoss: 0,
      wdlExpectedBefore: 43.4, wdlExpectedAfter: 43.4, cpl: 0, accuracy: 100,
      classification: 'best', bestMoveUci: 'b8c6', alternatives: [], reason: 'Defende e5 (+0,12).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 585, timeSpentSec: 10,
    },
    {
      ply: 5, side: 'white', moveUci: 'f1b5', moveSan: 'Bb5',
      fenBefore: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3',
      fenAfter: 'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
      evalBefore: { whiteScore: { kind: 'cp', value: 12 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [232, 668, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 18 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [238, 662, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 51.1, winPctAfter: 51.6, winPctLoss: 0,
      wdlExpectedBefore: 56.6, wdlExpectedAfter: 56.8, cpl: 0, accuracy: 100,
      classification: 'best', bestMoveUci: 'f1b5', alternatives: [], reason: 'Ruy Lopez (+0,18).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 580, timeSpentSec: 10,
    },
    {
      ply: 6, side: 'black', moveUci: 'a7a6', moveSan: 'a6',
      fenBefore: 'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
      fenAfter: 'r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4',
      evalBefore: { whiteScore: { kind: 'cp', value: 18 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [238, 662, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 15 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [235, 665, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 48.4, winPctAfter: 48.6, winPctLoss: 0,
      wdlExpectedBefore: 43.2, wdlExpectedAfter: 43.3, cpl: 0, accuracy: 100,
      classification: 'best', bestMoveUci: 'a7a6', alternatives: [], reason: 'Defesa Morphy (+0,15).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 575, timeSpentSec: 10,
    },
  ])

  const detail2 = makeDetail(2, 'Eduardo', 'SegundoRival', game2Pgn, [
    {
      ply: 1, side: 'white', moveUci: 'd2d4', moveSan: 'd4',
      fenBefore: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      fenAfter: 'rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 1',
      evalBefore: { whiteScore: { kind: 'cp', value: 20 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [240, 660, 100] },
      evalAfter: { whiteScore: { kind: 'cp', value: 22 }, bound: null, depth: 16, nodes: 10000, wdlWhite: [242, 658, 100] },
      depthBefore: 16, depthAfter: 16, winPctBefore: 51.8, winPctAfter: 52.0, winPctLoss: 0,
      wdlExpectedBefore: 57, wdlExpectedAfter: 57.1, cpl: 0, accuracy: 100,
      classification: 'best', bestMoveUci: 'd2d4', alternatives: [], reason: 'Abertura sólida (+0,22).',
      isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: 598, timeSpentSec: 2,
    },
  ])

  await page.addInitScript(({ d1, d2 }) => {
    const analyzeCalls: { fen: string; history: unknown; requestId: number; profileDepth: number }[] = []
    const cancelledRequestIds: number[] = []
    let activeJobId: number | null = 99
    let queueCalls = 0
    ;(window as unknown as Record<string, unknown>).__TEST_ENGINE_LOG__ = {
      analyzeCalls,
      cancelledRequestIds,
    }

    const callbacks = new Map<number, (value: object) => void>()
    let nextCb = 1
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: (fn: (value: object) => void) => {
          const id = nextCb++
          callbacks.set(id, fn)
          return id
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        invoke: async (command: string, args: Record<string, unknown> = {}) => {
          if (command === 'get_platform_info') {
            return {
              os: 'windows',
              arch: 'x86_64',
              isMobile: false,
              embeddedEngineAvailable: true,
              embeddedEnginePath: 'C:\\Program Files\\ChessForge\\stockfish\\stockfish-windows-x86-64.exe',
              appVersion: '1.0.0-rc.3',
            }
          }
          if (command === 'load_local') {
            return {
              settings: {
                theme: 'dark',
                // Simula engine embarcada (enginePath=null + embeddedEngineAvailable=true)!
                enginePath: null,
                syncOnStartup: false,
                analysisThreads: 2,
                analysisHashMb: 64,
                backgroundAnalysisThreads: 1,
              },
              workspace: null,
            }
          }
          if (command === 'list_player_profiles') return []
          if (command === 'get_analysis_queue') {
            queueCalls += 1
            // Na 3ª consulta, o job em segundo plano de OUTRA partida (gameId=999) conclui!
            if (queueCalls >= 3) activeJobId = null
            return {
              paused: false,
              interactivePreempted: false,
              activeJobId,
              activeGameId: activeJobId ? 999 : null,
              activePly: activeJobId ? 2 : 0,
              activeTotalPlies: activeJobId ? 10 : 0,
              jobs: [
                {
                  id: 1, gameId: 1, white: 'Eduardo', black: 'Rival', playedOn: '2026.12.01',
                  profileName: 'Padrão', options: { depth: 16, timeMs: 4000, multiPv: 3, threads: 2, hashMb: 64 },
                  priorityScore: 1764450000, status: 'completed', currentPly: 6, totalPlies: 6,
                  forceReprocess: false, errorMessage: '', createdAtMs: 1764450000000, updatedAtMs: 1764450000900,
                },
                {
                  id: 2, gameId: 2, white: 'Eduardo', black: 'SegundoRival', playedOn: '2026.12.02',
                  profileName: 'Padrão', options: { depth: 16, timeMs: 4000, multiPv: 3, threads: 2, hashMb: 64 },
                  priorityScore: 1764450010, status: 'completed', currentPly: 1, totalPlies: 1,
                  forceReprocess: false, errorMessage: '', createdAtMs: 1764450010000, updatedAtMs: 1764450010900,
                },
              ],
              cacheStats: { entries: 12, totalHits: 2, analyzedGames: 2 },
              algoVersion: 'cf-eval-v1',
            }
          }
          if (command === 'load_game_analysis') {
            const gid = args.gameId as number
            // Simula latência maior para gameId=1 na segunda abertura (corrida de troca rápida)
            if (gid === 1) {
              await new Promise((r) => setTimeout(r, 80))
              return d1
            }
            if (gid === 2) {
              await new Promise((r) => setTimeout(r, 15))
              return d2
            }
            return null
          }
          if (command === 'cancel_analysis') {
            if (typeof args.requestId === 'number') cancelledRequestIds.push(args.requestId)
            return null
          }
          if (command === 'analyze_position') {
            const fen = String(args.fen ?? '')
            const requestId = Number(args.requestId ?? 0)
            const options = (args.options ?? {}) as { depth?: number }
            const history = (args.history ?? null) as { rootFen: string; moves: string[] } | null
            analyzeCalls.push({ fen, history, requestId, profileDepth: options.depth ?? 0 })

            const moves = history?.moves ?? []
            const last = moves.at(-1) ?? ''
            // Simula resposta lenta para o 1º lance de variante `d1h5` (para testar resposta fora de ordem!)
            const delayMs = last === 'd1h5' ? 420 : 35
            await new Promise((r) => setTimeout(r, delayMs))

            // Pontuação UCI sempre na perspectiva do LADO A JOGAR:
            // - Após 1. e4 c5 (alternativa): Brancas jogam -> +0.15
            // - Após 2. Qh5 (d1h5, Brancas jogaram): Pretas jogam -> +65 cp para Pretas (-0.65 Brancas)
            // - Após 2. Qh5 g6?? (g7g6): Brancas jogam -> +620 cp (+6.20 Brancas, golpe Qxe5+!)
            // - Após 3. Qxe5+ (h5e5): Pretas jogam -> mate em 2 contra Pretas -> score UCI -M2 (+M2 para Brancas!)
            // - Após 3. Bb5 f6?? (f7f6): Brancas jogam -> +380 cp (+3.80 Brancas!)
            let score = { kind: 'cp', value: 15 }
            let pv = ['g1f3', 'b8c6']
            if (last === 'd1h5') {
              score = { kind: 'cp', value: 65 } // Pretas jogam e estão ligeiramente melhores (-0,65 Brancas)
              pv = ['b8c6', 'f1c4']
            } else if (last === 'g7g6') {
              score = { kind: 'cp', value: 620 } // Brancas jogam: Qxe5+ ganha a torre (+6,20 Brancas)
              pv = ['h5e5', 'd8e7']
            } else if (last === 'h5e5') {
              score = { kind: 'mate', value: -2 } // Pretas jogam e levam mate em 2 (+M2 para Brancas!)
              pv = ['d8e7', 'e5h8']
            } else if (last === 'f7f6') {
              score = { kind: 'cp', value: 380 } // Brancas jogam (+3,80 Brancas)
              pv = ['f3e5', 'f6e5']
            } else if (last === 'c7c5') {
              score = { kind: 'cp', value: 18 } // Brancas jogam (+0,18 Brancas)
              pv = ['g1f3', 'd7d6']
            } else if (last === 'b5a4') {
              score = { kind: 'cp', value: -45 } // Pretas jogam (-45 para Pretas => +0,45 Brancas)
              pv = ['g8f6', 'e1g1']
            }

            return {
              requestId,
              engine: 'Stockfish 19',
              nnueNetwork: 'nn-1c0000000000.nnue',
              bestMove: pv[0],
              depth: options.depth ?? 18,
              seldepth: (options.depth ?? 18) + 4,
              nodes: 32000,
              nps: 480000,
              elapsedMs: delayMs,
              lines: [
                {
                  rank: 1,
                  depth: options.depth ?? 18,
                  seldepth: (options.depth ?? 18) + 4,
                  score,
                  bound: null,
                  pv,
                  nodes: 32000,
                  nps: 480000,
                  wdl: [700, 200, 100],
                },
              ],
            }
          }
          return null
        },
      },
    })
  }, { d1: detail1, d2: detail2 })

  await page.goto('/')
  await page.getByRole('button', { name: 'Revisões', exact: true }).click()
  await page.getByRole('button', { name: 'Eduardo × Rival' }).click()

  const evalBar = page.getByRole('meter', { name: 'Barra de avaliação da posição' })

  // 1) Posição inicial (cursor=0) deve usar `evalBefore` (+0,20) e NÃO ficar vazia nem 0,0!
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,20')

  // 2) Avança para lance 2 (1... e5 -> +0,10 histórico)
  await page.getByRole('button', { name: 'Próximo lance' }).click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,10')
  await page.getByRole('button', { name: 'Próximo lance' }).click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,10')

  // 3) Clica na alternativa 1... c5 -> entra em Modo Exploração e analisa a variante!
  await page.locator('.review-alternatives .pv-button').first().click()
  await expect(page.getByRole('heading', { name: 'Modo Exploração de Variante' })).toBeVisible()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,18')

  // 4) Volta à partida original -> restaura exatamente +0,10 e diagnóstico histórico!
  await page.getByRole('button', { name: 'Voltar à partida' }).first().click()
  await expect(page.getByRole('heading', { name: 'Lance 1... e5' })).toBeVisible()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,10')

  // 5) Joga lance alternativo das BRANCAS (2. Qh5 = d1->h5) e, ANTES da resposta lenta (420ms) voltar,
  //    joga imediatamente o erro das PRETAS (2... g6 = g7->g6, resposta rápida 35ms -> +6,20)!
  //    Prova: a resposta obsoleta lenta de 2. Qh5 (-0,65) NÃO pode sobrescrever +6,20!
  await page.locator('[data-square="d1"]').click()
  await page.locator('[data-square="h5"]').click()
  await expect(page.getByRole('heading', { name: 'Modo Exploração de Variante' })).toBeVisible()

  await page.locator('[data-square="g7"]').click()
  await page.locator('[data-square="g6"]').click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+6,20')
  // Espera além dos 420ms da resposta lenta anterior para provar que ela foi descartada!
  await page.waitForTimeout(550)
  await expect(evalBar).toHaveAttribute('data-eval-score', '+6,20')

  // 6) Explora a continuação recomendada pela engine na variante (3. Qxe5+ -> +M2)!
  await page.locator('.variant-analysis-panel .pv-button').first().click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+M2')
  await expect(evalBar).toHaveAttribute('aria-valuenow', '100')

  // 7) Inverter tabuleiro preserva exatamente o valor matemático (+M2 e aria-valuenow=100)!
  await page.getByRole('button', { name: 'Inverter' }).click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+M2')
  await expect(evalBar).toHaveAttribute('aria-valuenow', '100')
  await page.getByRole('button', { name: 'Inverter' }).click()

  // 8) Navegar para trás na variante volta para +6,20 (após 2... g6)!
  await page.getByRole('button', { name: 'Lance anterior' }).click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+6,20')

  // 9) Alterar perfil de análise na variante (Padrão -> Profundo) dispara nova requisição!
  const beforeProfileCount = await page.evaluate(
    () => ((window as unknown as Record<string, { analyzeCalls: unknown[] }>).__TEST_ENGINE_LOG__).analyzeCalls.length,
  )
  await page.getByLabel('Perfil de análise da variante').selectOption('Profundo')
  await expect.poll(async () => {
    return page.evaluate(
      () => ((window as unknown as Record<string, { analyzeCalls: { profileDepth: number }[] }>).__TEST_ENGINE_LOG__).analyzeCalls.length,
    )
  }).toBeGreaterThan(beforeProfileCount)
  const lastProfileDepth = await page.evaluate(
    () => ((window as unknown as Record<string, { analyzeCalls: { profileDepth: number }[] }>).__TEST_ENGINE_LOG__).analyzeCalls.at(-1)?.profileDepth,
  )
  expect(lastProfileDepth).toBe(24)

  // 10) Confirma que a conclusão do job de fila em background NÃO expulsou o usuário da variante!
  await page.waitForTimeout(1100)
  await expect(page.getByRole('heading', { name: 'Modo Exploração de Variante' })).toBeVisible()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+6,20')

  // 11) Retornar à partida original restaura +0,10 e confirma histórico completo enviado nas chamadas!
  await page.getByRole('button', { name: 'Voltar à partida' }).first().click()
  await expect(evalBar).toHaveAttribute('data-eval-score', '+0,10')

  const engineLog = await page.evaluate(
    () => (window as unknown as Record<string, { analyzeCalls: { history: { moves: string[] } | null }[] }>).__TEST_ENGINE_LOG__,
  )
  expect(engineLog.analyzeCalls.some((c) => c.history?.moves?.includes('g7g6'))).toBe(true)

  // 12) Troca rápida de partida (abre fila, clica em game 1 e imediatamente em game 2) -> game 2 vence!
  await page.getByRole('button', { name: 'Gerenciar fila' }).click()
  await page.getByRole('button', { name: 'Eduardo × Rival' }).click()
  await page.getByRole('button', { name: 'Eduardo × SegundoRival' }).click()
  await expect(page.getByRole('heading', { name: 'Eduardo × SegundoRival' })).toBeVisible()
  await page.waitForTimeout(150)
  await expect(page.getByRole('heading', { name: 'Eduardo × SegundoRival' })).toBeVisible()

  // 13) Sair da tela durante análise e reabrir mantém estado íntegro.
  await page.locator('aside.sidebar').getByRole('button', { name: 'Visão geral', exact: true }).click()
  await page.locator('aside.sidebar').getByRole('button', { name: 'Revisões', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Eduardo × SegundoRival' })).toBeVisible()
})
