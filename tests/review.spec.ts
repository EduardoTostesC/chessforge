import { expect, test } from '@playwright/test'

test('tela de revisão exibe precisão, gráfico interativo, momentos críticos, alternativas exploráveis, relógios e exporta PGN anotado', async ({ page }) => {
  const samplePgn = `[Event "Partida Teste"]
[Date "2026.11.29"]
[White "Eduardo"]
[Black "Adversario"]
[Result "1-0"]
[TimeControl "600+5"]

1. e4 {[%clk 0:09:58]} e5 {[%clk 0:09:55]} 2. Nf3 {[%clk 0:09:49]} f6 {[%clk 0:09:30]} 3. Nxe5 {[%clk 0:09:42]} 1-0`

  const analysisDetail = {
    id: 10,
    gameId: 1,
    white: 'Eduardo',
    black: 'Adversario',
    whiteElo: 1920,
    blackElo: 1880,
    result: '1-0',
    playedOn: '2026.11.29',
    openingName: 'Damiano Defense',
    eco: 'C40',
    timeControlRaw: '600+5',
    pgn: samplePgn,
    engineName: 'Stockfish 19',
    nnueNetwork: 'nn-1c0000000000.nnue',
    algoVersion: 'cf-eval-v1',
    profileName: 'Padrão',
    budget: { profileName: 'Padrão', depth: 16, timeMs: 4000, multiPv: 3 },
    status: 'completed',
    summary: {
      totalPlies: 5,
      evaluatedPlies: 5,
      coveragePct: 100,
      lowConfidencePlies: 0,
      whiteAccuracy: 98.4,
      blackAccuracy: 52.1,
      whiteAcpl: 6.0,
      blackAcpl: 185.0,
      whiteAcplSamples: 3,
      blackAcplSamples: 2,
      whiteCounts: { best: 3, good: 0, inaccuracy: 0, mistake: 0, blunder: 0, incomplete: 0 },
      blackCounts: { best: 1, good: 0, inaccuracy: 0, mistake: 0, blunder: 1, incomplete: 0 },
      criticalPlies: [4],
    },
    elapsedMs: 1240,
    totalNodes: 250000,
    cacheHits: 1,
    errorMessage: '',
    createdAtMs: 1764450000000,
    updatedAtMs: 1764450001240,
    moves: [
      {
        ply: 1,
        side: 'white',
        moveUci: 'e2e4',
        moveSan: 'e4',
        fenBefore: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
        fenAfter: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1',
        evalBefore: { whiteScore: { kind: 'cp', value: 25 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [250, 650, 100] },
        evalAfter: { whiteScore: { kind: 'cp', value: 24 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [248, 652, 100] },
        depthBefore: 16,
        depthAfter: 16,
        winPctBefore: 52.3,
        winPctAfter: 52.2,
        winPctLoss: 0,
        wdlExpectedBefore: 57.5,
        wdlExpectedAfter: 57.4,
        cpl: 0,
        accuracy: 100,
        classification: 'best',
        bestMoveUci: 'e2e4',
        alternatives: [],
        reason: 'Coincide com a melhor linha da engine (+0,24).',
        isCritical: false,
        lowConfidence: false,
        budgetComparable: true,
        clockSec: 598,
        timeSpentSec: null,
      },
      {
        ply: 2,
        side: 'black',
        moveUci: 'e7e5',
        moveSan: 'e5',
        fenBefore: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1',
        fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2',
        evalBefore: { whiteScore: { kind: 'cp', value: 24 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [248, 652, 100] },
        evalAfter: { whiteScore: { kind: 'cp', value: 22 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [245, 655, 100] },
        depthBefore: 16,
        depthAfter: 16,
        winPctBefore: 47.8,
        winPctAfter: 48.0,
        winPctLoss: 0,
        wdlExpectedBefore: 42.6,
        wdlExpectedAfter: 42.8,
        cpl: 0,
        accuracy: 100,
        classification: 'best',
        bestMoveUci: 'e7e5',
        alternatives: [],
        reason: 'Coincide com a melhor linha da engine (+0,22).',
        isCritical: false,
        lowConfidence: false,
        budgetComparable: true,
        clockSec: 595,
        timeSpentSec: null,
      },
      {
        ply: 3,
        side: 'white',
        moveUci: 'g1f3',
        moveSan: 'Nf3',
        fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2',
        fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
        evalBefore: { whiteScore: { kind: 'cp', value: 22 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [245, 655, 100] },
        evalAfter: { whiteScore: { kind: 'cp', value: 25 }, bound: null, depth: 16, nodes: 40000, wdlWhite: [250, 650, 100] },
        depthBefore: 16,
        depthAfter: 16,
        winPctBefore: 52.0,
        winPctAfter: 52.3,
        winPctLoss: 0,
        wdlExpectedBefore: 57.2,
        wdlExpectedAfter: 57.5,
        cpl: 0,
        accuracy: 100,
        classification: 'best',
        bestMoveUci: 'g1f3',
        alternatives: [],
        reason: 'Coincide com a melhor linha da engine (+0,25).',
        isCritical: false,
        lowConfidence: false,
        budgetComparable: true,
        clockSec: 589,
        timeSpentSec: 14,
      },
      {
        ply: 4,
        side: 'black',
        moveUci: 'f7f6',
        moveSan: 'f6',
        fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
        fenAfter: 'rnbqkbnr/pppp2pp/5p2/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3',
        evalBefore: { whiteScore: { kind: 'cp', value: 25 }, bound: null, depth: 16, nodes: 50000, wdlWhite: [250, 650, 100] },
        evalAfter: { whiteScore: { kind: 'cp', value: 420 }, bound: null, depth: 16, nodes: 55000, wdlWhite: [860, 120, 20] },
        depthBefore: 16,
        depthAfter: 16,
        winPctBefore: 47.7,
        winPctAfter: 17.6,
        winPctLoss: 30.1,
        wdlExpectedBefore: 42.5,
        wdlExpectedAfter: 8.0,
        cpl: 395,
        accuracy: 24.7,
        classification: 'blunder',
        bestMoveUci: 'b8c6',
        alternatives: [
          {
            rank: 1,
            moveUci: 'b8c6',
            moveSan: '2... Nc6',
            pvUci: ['b8c6', 'f1b5', 'a7a6'],
            pvSan: '2... Nc6 3. Bb5 a6',
            whiteScore: { kind: 'cp', value: 25 },
            depth: 16,
            bound: null,
            wdlWhite: [250, 650, 100],
          },
        ],
        reason: 'Capivarada: queda severa de 30,1% na probabilidade esperada (−395 cp). A alternativa 2... Nc6 mantinha +0,25.',
        isCritical: true,
        lowConfidence: false,
        budgetComparable: true,
        clockSec: 570,
        timeSpentSec: 30,
      },
      {
        ply: 5,
        side: 'white',
        moveUci: 'f3e5',
        moveSan: 'Nxe5',
        fenBefore: 'rnbqkbnr/pppp2pp/5p2/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3',
        fenAfter: 'rnbqkbnr/pppp2pp/5p2/4N3/4P3/8/PPPP1PPP/RNBQKB1R b KQkq - 0 3',
        evalBefore: { whiteScore: { kind: 'cp', value: 420 }, bound: null, depth: 16, nodes: 55000, wdlWhite: [860, 120, 20] },
        evalAfter: { whiteScore: { kind: 'cp', value: 430 }, bound: null, depth: 16, nodes: 55000, wdlWhite: [870, 110, 20] },
        depthBefore: 16,
        depthAfter: 16,
        winPctBefore: 82.4,
        winPctAfter: 82.9,
        winPctLoss: 0,
        wdlExpectedBefore: 92.0,
        wdlExpectedAfter: 92.5,
        cpl: 0,
        accuracy: 100,
        classification: 'best',
        bestMoveUci: 'f3e5',
        alternatives: [],
        reason: 'Coincide com a melhor linha da engine (+4,30).',
        isCritical: false,
        lowConfidence: false,
        budgetComparable: true,
        clockSec: 582,
        timeSpentSec: 12,
      },
    ],
  }

  await page.addInitScript(({ detail }) => {
    let paused = false
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: async (command: string) => {
          if (command === 'load_local') {
            return {
              settings: {
                theme: 'dark',
                enginePath: 'C:\\stockfish.exe',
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
            return {
              paused,
              interactivePreempted: false,
              activeJobId: null,
              activeGameId: null,
              activePly: 0,
              activeTotalPlies: 0,
              jobs: [
                {
                  id: 1,
                  gameId: 1,
                  white: 'Eduardo',
                  black: 'Adversario',
                  playedOn: '2026.11.29',
                  profileName: 'Padrão',
                  options: { depth: 16, timeMs: 4000, multiPv: 3, threads: 2, hashMb: 64 },
                  priorityScore: 1764450000,
                  status: 'completed',
                  currentPly: 5,
                  totalPlies: 5,
                  forceReprocess: false,
                  errorMessage: '',
                  createdAtMs: 1764450000000,
                  updatedAtMs: 1764450001240,
                },
              ],
              cacheStats: { entries: 6, totalHits: 1, analyzedGames: 1 },
              algoVersion: 'cf-eval-v1',
            }
          }
          if (command === 'pause_analysis_queue') { paused = true; return null }
          if (command === 'resume_analysis_queue') { paused = false; return null }
          if (command === 'load_game_analysis') return detail
          if (command === 'export_annotated_pgn') {
            return '[Annotator "ChessForge (Stockfish 19 / nn-1c0000000000.nnue / cf-eval-v1)"]\n\n1. e4 e5 2. Nf3 f6 $4 { [%eval 4.20] [%clk 0:09:30] Capivarada } ( 2... Nc6 3. Bb5 a6 ) 3. Nxe5 1-0\n'
          }
          return null
        },
      },
    })
  }, { detail: analysisDetail })

  await page.goto('/')
  await page.getByRole('button', { name: 'Revisões', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Fila de análise' })).toBeVisible()

  // Abre a revisão a partir do item concluído na fila.
  await page.getByRole('button', { name: 'Eduardo × Adversario' }).click()
  await expect(page.getByText('98,4%')).toBeVisible()
  await expect(page.getByText('52,1%')).toBeVisible()
  await expect(page.getByText('Cobertura 100% (5/5)')).toBeVisible()

  // Navega diretamente para o momento crítico (2... f6) e valida motivo, relógio e alternativa explorável.
  await page.getByRole('button', { name: 'Próximo crítico' }).click()
  await expect(page.getByText(/Capivarada: queda severa de 30,1%/)).toBeVisible()
  await expect(page.getByText('9:30')).toBeVisible()
  await expect(page.getByText('30 s', { exact: true }).first()).toBeVisible()

  // Clica na alternativa 2... Nc6 para explorar sem alterar a partida.
  await page.locator('.review-alternatives .pv-button').first().click()
  await expect(page.getByRole('heading', { name: 'Modo Exploração de Variante' })).toBeVisible()

  // Exporta PGN anotado sem substituir o original.
  const downloadPromise = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Exportar PGN anotado' }).click()
  const download = await downloadPromise
  expect(download.suggestedFilename()).toBe('chessforge-eduardo-x-adversario-anotada.pgn')
})
