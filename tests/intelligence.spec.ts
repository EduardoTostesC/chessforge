import { expect, test } from '@playwright/test'

test('dashboard Player Intelligence exibe cobertura, aviso de ratings, prioridades explicáveis e navega até a posição de evidência', async ({ page }) => {
  const samplePgn = '[Event "Blitz"]\n[Date "2026.11.29"]\n[White "Eduardo"]\n[Black "Rival"]\n[Result "0-1"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 0-1'

  const reportMock = {
    aggregated: {
      quality: {
        totalMatchingGames: 60,
        analyzedGames: 48,
        compatibleGames: 48,
        partialAnalyses: 2,
        outdatedAnalyses: 0,
        analysisCoveragePct: 80,
        gamesWithClocks: 45,
        clockCoveragePct: 93.8,
        totalPlayerPlies: 1480,
        evaluatedComparablePlies: 1420,
        excludedLowConfidencePlies: 60,
        uncertaintyLevel: 'low',
        uncertaintyNote: 'Amostra consistente (48 partidas analisadas, 1420 lances comparáveis).',
        crossPlatformRatingWarning: 'Suas partidas combinam Chess.com e Lichess: os ratings médios são apresentados separadamente por plataforma por não serem equivalentes.',
        algoVersion: 'cf-intel-v1',
        evalVersion: 'cf-eval-v1',
      },
      totalErrors: 142,
      totalBlunders: 28,
      errorsPer100Moves: 10.0,
      avgAccuracy: 83.4,
      avgWinLossAllMoves: 2.15,
      avgCplAllMoves: 38.2,
      advantageConversion: { successes: 18, opportunities: 22, ratePct: 81.8, ci95Low: 61.5, ci95High: 92.7 },
      recoveryRate: { successes: 6, opportunities: 15, ratePct: 40.0, ci95Low: 19.8, ci95High: 64.3 },
      phasePerformance: [
        { phase: 'opening', label: 'Abertura', plies: 420, errors: 21, blunders: 2, errorsPer100Moves: 5.0, avgAccuracy: 90.2, avgWinLoss: 1.1, avgCpl: 19.4 },
        { phase: 'middlegame', label: 'Meio-jogo', plies: 720, errors: 86, blunders: 19, errorsPer100Moves: 11.94, avgAccuracy: 80.1, avgWinLoss: 2.8, avgCpl: 46.5 },
        { phase: 'endgame', label: 'Final', plies: 280, errors: 35, blunders: 7, errorsPer100Moves: 12.5, avgAccuracy: 81.5, avgWinLoss: 2.3, avgCpl: 41.0 },
      ],
      patterns: [],
      longitudinalWindows: [
        { label: 'Janela 1', dateRange: '2026.09.01 – 2026.10.01', games: 24, plies: 700, avgAccuracy: 81.2, errorsPer100Moves: 11.4, avgCpl: 42.0, avgWinLoss: 2.4, conversionRatePct: 75.0, recoveryRatePct: 33.3 },
        { label: 'Janela 2', dateRange: '2026.10.02 – 2026.11.29', games: 24, plies: 720, avgAccuracy: 85.6, errorsPer100Moves: 8.6, avgCpl: 34.4, avgWinLoss: 1.9, conversionRatePct: 88.0, recoveryRatePct: 45.0 },
      ],
      selfComparison: {
        available: true,
        recentGames: 24,
        previousGames: 24,
        accuracyDelta: 4.4,
        errorsPer100Delta: -2.8,
        acplDelta: -7.6,
        conversionDelta: 13.0,
        recoveryDelta: 11.7,
        summary: 'Melhora de +4,4 pp na precisão média nas últimas 24 partidas frente às 24 anteriores.',
      },
      modalityBreakdown: [
        { modality: 'Blitz', games: 36, plies: 1020, avgAccuracy: 82.0, errorsPer100Moves: 10.8, avgWinLoss: 2.3 },
        { modality: 'Rapid', games: 12, plies: 400, avgAccuracy: 87.1, errorsPer100Moves: 8.0, avgWinLoss: 1.7 },
      ],
      platformBreakdown: [
        { platform: 'chesscom', games: 30, plies: 900, avgAccuracy: 82.8, errorsPer100Moves: 10.3, avgPlayerRating: 1620 },
        { platform: 'lichess', games: 18, plies: 520, avgAccuracy: 84.5, errorsPer100Moves: 9.4, avgPlayerRating: 1940 },
      ],
    },
    priorities: [
      {
        pattern: 'unanswered_threat',
        label: 'Ameaças adversárias não respondidas',
        priorityScore: 68.4,
        reliabilityLabel: 'Padrão recorrente consistente',
        occurrences: 12,
        relevantOpportunities: 40,
        errorsPer100Moves: 0.85,
        errorsPerOpportunity: 0.3,
        avgWinLoss: 21.4,
        avgCpl: 265,
        avgConfidence: 0.9,
        breakdown: {
          recurrence: 0.5,
          severity: 0.86,
          recency: 0.67,
          confidence: 0.9,
          improvementOpportunity: 0.36,
          sampleShrinkage: 0.71,
        },
        narrative: 'Nas últimas 48 partidas analisadas de Blitz, foram identificados 12 casos de ameaças adversárias não respondidas. Consulte as 1 posições associadas para revisão.',
        actionHint: 'Identifique a ameaça imediata do último lance adversário antes de executar seu próprio plano.',
        evidences: [
          {
            gameId: 42,
            ply: 5,
            side: 'white',
            phase: 'opening',
            moveSan: 'Bb5',
            white: 'Eduardo',
            black: 'Rival',
            playedOn: '2026.11.29',
            modality: 'Blitz',
            platform: 'chesscom',
            winPctLoss: 24.5,
            cpl: 280,
            confidence: 0.92,
            evidence: 'Ameaça prévia contra cavalo em f3 permaneceu sem resposta.',
            fenBefore: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3',
            underTimePressure: false,
          },
        ],
      },
    ],
    strengths: [
      {
        area: 'Consistência em Abertura',
        metricSummary: 'Precisão 90,2% · 5,0 erros/100 lances',
        sampleSize: 420,
        detail: 'Em 420 lances avaliados de abertura, a perda média foi de apenas 1,10% de probabilidade esperada.',
      },
    ],
  }

  const reviewMock = {
    id: 420,
    gameId: 42,
    white: 'Eduardo',
    black: 'Rival',
    whiteElo: 1620,
    blackElo: 1615,
    result: '0-1',
    playedOn: '2026.11.29',
    openingName: 'Ruy Lopez',
    eco: 'C65',
    timeControlRaw: '180+0',
    pgn: samplePgn,
    engineName: 'Stockfish 19',
    nnueNetwork: 'nn-1a298aa575a0.nnue',
    algoVersion: 'cf-eval-v1',
    profileName: 'Padrão',
    budget: { profileName: 'Padrão', depth: 16, timeMs: 4000, multiPv: 3 },
    status: 'completed',
    summary: {
      totalPlies: 6,
      evaluatedPlies: 6,
      coveragePct: 100,
      lowConfidencePlies: 0,
      whiteAccuracy: 74.2,
      blackAccuracy: 91.0,
      whiteAcpl: 58.0,
      blackAcpl: 15.0,
      whiteAcplSamples: 3,
      blackAcplSamples: 3,
      whiteCounts: { best: 2, good: 0, inaccuracy: 0, mistake: 0, blunder: 1, incomplete: 0 },
      blackCounts: { best: 3, good: 0, inaccuracy: 0, mistake: 0, blunder: 0, incomplete: 0 },
      criticalPlies: [5],
    },
    elapsedMs: 900,
    totalNodes: 150000,
    cacheHits: 0,
    errorMessage: '',
    createdAtMs: 1764450000000,
    updatedAtMs: 1764450000900,
    moves: [
      { ply: 1, side: 'white', moveUci: 'e2e4', moveSan: 'e4', fenBefore: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1', fenAfter: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 52, winPctAfter: 52, winPctLoss: 0, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 0, accuracy: 100, classification: 'best', bestMoveUci: 'e2e4', alternatives: [], reason: 'Melhor lance.', isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
      { ply: 2, side: 'black', moveUci: 'e7e5', moveSan: 'e5', fenBefore: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1', fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 48, winPctAfter: 48, winPctLoss: 0, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 0, accuracy: 100, classification: 'best', bestMoveUci: 'e7e5', alternatives: [], reason: 'Melhor lance.', isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
      { ply: 3, side: 'white', moveUci: 'g1f3', moveSan: 'Nf3', fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2', fenAfter: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 52, winPctAfter: 52, winPctLoss: 0, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 0, accuracy: 100, classification: 'best', bestMoveUci: 'g1f3', alternatives: [], reason: 'Melhor lance.', isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
      { ply: 4, side: 'black', moveUci: 'b8c6', moveSan: 'Nc6', fenBefore: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2', fenAfter: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 48, winPctAfter: 48, winPctLoss: 0, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 0, accuracy: 100, classification: 'best', bestMoveUci: 'b8c6', alternatives: [], reason: 'Melhor lance.', isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
      { ply: 5, side: 'white', moveUci: 'f1b5', moveSan: 'Bb5', fenBefore: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3', fenAfter: 'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 52, winPctAfter: 27.5, winPctLoss: 24.5, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 280, accuracy: 30, classification: 'blunder', bestMoveUci: 'f1c4', alternatives: [], reason: 'Capivarada: ameaça adversária não respondida.', isCritical: true, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
      { ply: 6, side: 'black', moveUci: 'a7a6', moveSan: 'a6', fenBefore: 'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3', fenAfter: 'r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4', evalBefore: null, evalAfter: null, depthBefore: 16, depthAfter: 16, winPctBefore: 72.5, winPctAfter: 72.5, winPctLoss: 0, wdlExpectedBefore: null, wdlExpectedAfter: null, cpl: 0, accuracy: 100, classification: 'best', bestMoveUci: 'a7a6', alternatives: [], reason: 'Melhor lance.', isCritical: false, lowConfidence: false, budgetComparable: true, clockSec: null, timeSpentSec: null },
    ],
  }

  await page.addInitScript(({ report, review }) => {
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: async (command: string) => {
          if (command === 'load_local') {
            return { settings: { theme: 'dark', enginePath: 'C:\\stockfish.exe', syncOnStartup: false }, workspace: null }
          }
          if (command === 'list_player_profiles') return []
          if (command === 'load_player_intelligence') return report
          if (command === 'get_analysis_queue') {
            return { paused: false, interactivePreempted: false, activeJobId: null, activeGameId: null, activePly: 0, activeTotalPlies: 0, jobs: [], cacheStats: { entries: 6, totalHits: 0, analyzedGames: 1 }, algoVersion: 'cf-eval-v1' }
          }
          if (command === 'load_game_analysis') return review
          return null
        },
      },
    })
  }, { report: reportMock, review: reviewMock })

  await page.goto('/')
  await page.getByRole('button', { name: 'Treinador pessoal', exact: true }).click()
  await page.getByRole('tab', { name: /Diagnóstico do jogador/ }).click()

  await expect(page.getByText('Cobertura: 48/60 partidas (80%)')).toBeVisible()
  await expect(page.getByText(/não serem equivalentes/)).toBeVisible()
  await expect(page.getByText('81,8%')).toBeVisible()
  await expect(page.getByText('Prioridade 68,4')).toBeVisible()
  await expect(page.getByText('Consistência em Abertura')).toBeVisible()
  // Ratings médios separados por plataforma (Chess.com 1620 vs Lichess 1940).
  await expect(page.getByText('1620')).toBeVisible()
  await expect(page.getByText('1940')).toBeVisible()

  // Expande as posições associadas e abre a revisão diretamente no lance 5 (3. Bb5)!
  await page.getByRole('button', { name: /Consultar 1 posição/ }).click()
  await expect(page.getByText(/Ameaça prévia contra cavalo em f3/)).toBeVisible()
  await page.getByRole('button', { name: 'Revisar posição' }).click()

  await expect(page.getByRole('heading', { name: 'Lance 3. Bb5' })).toBeVisible()
})
