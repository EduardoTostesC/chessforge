import { expect, test } from '@playwright/test'

test('Opening Intelligence exibe explorador com base CC0, repertório editável com transposição e treino ativo FSRS-5', async ({ page }) => {
  await page.addInitScript(() => {
    let rated = false
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        invoke: async (command: string) => {
          if (command === 'load_local') {
            return { settings: { theme: 'dark', enginePath: null, syncOnStartup: false }, workspace: null }
          }
          if (command === 'list_player_profiles') return []
          if (command === 'get_opening_dataset_metadata') {
            return {
              source: 'https://github.com/lichess-org/chess-openings',
              commit: '48a8c0e733facfdc9a3723fe882e51ec28014074',
              license: 'CC0-1.0',
              version: 'lichess-eco-48a8c0e-v1',
              entryCount: 3865,
              uniquePositions: 3800,
            }
          }
          if (command === 'list_repertoires') {
            return [
              {
                id: 1,
                profileId: null,
                name: 'Repertório Brancas D4',
                color: 'white',
                description: '',
                rootFen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
                nodeCount: 4,
                edgeCount: 4,
                referenceCount: 0,
                createdAtMs: 1764450000000,
                updatedAtMs: 1764450000000,
              },
            ]
          }
          if (command === 'load_repertoire_tree') {
            return {
              repertoire: {
                id: 1,
                profileId: null,
                name: 'Repertório Brancas D4',
                color: 'white',
                description: '',
                rootFen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
                nodeCount: 2,
                edgeCount: 1,
                referenceCount: 0,
                createdAtMs: 1764450000000,
                updatedAtMs: 1764450000000,
              },
              rootPosKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
              nodes: [
                {
                  posKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
                  fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
                  comment: 'Posição inicial do repertório',
                  markings: [],
                  eco: '',
                  openingName: '',
                  inDegree: 2,
                  isTransposition: true,
                },
              ],
              edges: [
                {
                  id: 10,
                  parentPosKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
                  moveUci: 'd2d4',
                  moveSan: 'd4',
                  childPosKey: 'rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq -',
                  isMainline: true,
                  isPreferred: true,
                  priorityOrder: 0,
                  comment: 'Peão da dama',
                  nag: '',
                },
              ],
              referenceGames: [],
            }
          }
          if (command === 'explore_opening') {
            return {
              posKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
              fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
              opening: {
                eco: 'E20',
                fullName: 'Nimzo-Indian Defense',
                openingName: 'Nimzo-Indian Defense',
                variation: 'Classical',
                subvariation: '',
                posKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
                pgn: '1. d4 Nf6 2. c4 e6 3. Nc3 Bb4',
                uciMoves: ['d2d4'],
              },
              totalGames: 4,
              analyzedGames: 4,
              smallSampleWarning: 'Apenas 4 partidas neste recorte. Considere força dos adversários, período e modalidade.',
              crossPlatformWarning: null,
              continuations: [
                {
                  moveUci: 'd2d4',
                  moveSan: 'd4',
                  nextPosKey: 'rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq -',
                  games: 3,
                  sharePct: 75,
                  wins: 2,
                  draws: 1,
                  losses: 0,
                  scorePct: 83.3,
                  scoreCi: { successes: 3, opportunities: 3, ratePct: 100, ci95Low: 43.9, ci95High: 100 },
                  smallSampleWarning: 'Amostra pequena (n=3)',
                  avgOpeningAccuracy: 91.5,
                  avgWinLoss: 0.8,
                  avgCpl: 14,
                  avgOpponentRating: 1840,
                  opponentRatingNote: null,
                  isInRepertoire: true,
                  isRepertoirePreferred: true,
                  isDeviation: false,
                  recurrentErrors: 0,
                },
              ],
              modalityBreakdown: [
                { modality: 'Rapid', games: 2, wins: 1, draws: 1, losses: 0, scorePct: 75, avgOpeningAccuracy: 92 },
                { modality: 'Blitz', games: 2, wins: 1, draws: 0, losses: 1, scorePct: 50, avgOpeningAccuracy: 85 },
              ],
              matchingGames: [],
              referenceGames: [],
              studyAlerts: [],
              repertoirePreferredMoves: ['d2d4'],
            }
          }
          if (command === 'list_srs_deck') {
            return {
              totalCards: 1,
              dueNow: rated ? 0 : 1,
              newCards: rated ? 0 : 1,
              learningCards: 0,
              reviewCards: rated ? 1 : 0,
              openingErrorCards: 1,
              reviewedToday: rated ? 1 : 0,
              retentionRatePct: rated ? 100 : null,
              algoVersion: 'fsrs-5-v1',
              cards: rated ? [] : [
                {
                  id: 77,
                  repertoireId: 1,
                  posKey: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -',
                  fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
                  color: 'white',
                  expectedMoves: [{ moveUci: 'd2d4', moveSan: 'd4', note: 'Linha principal' }],
                  explanation: 'Erro real em Sicilian Defense (B90): responda com d4.',
                  sourceKind: 'opening_error',
                  sourceGameId: 1,
                  sourcePly: 1,
                  eco: 'B90',
                  openingName: 'Sicilian Defense',
                  algoVersion: 'fsrs-5-v1',
                  state: 'new',
                  stability: 0,
                  difficulty: 0,
                  elapsedDays: 0,
                  scheduledDays: 0,
                  reps: 0,
                  lapses: 0,
                  lastReviewMs: null,
                  dueMs: Date.now() - 1000,
                  isDue: true,
                  intervalPreview: { againDays: 0.007, hardDays: 0.5, goodDays: 3, easyDays: 16 },
                },
              ],
            }
          }
          if (command === 'submit_srs_review') {
            rated = true
            return {
              cardId: 77,
              correct: true,
              matchedMoveSan: 'd4',
              expectedMoves: [{ moveUci: 'd2d4', moveSan: 'd4', note: '' }],
              explanation: 'Erro real em Sicilian Defense (B90): responda com d4.',
              schedule: {
                state: 'review',
                stability: 3.173,
                difficulty: 5.2,
                retrievability: 1,
                scheduledDays: 3,
                reps: 1,
                lapses: 0,
              },
              nextDueMs: Date.now() + 3 * 86400000,
              algoVersion: 'fsrs-5-v1',
            }
          }
          return null
        },
      },
    })
  })

  await page.goto('/')
  await page.getByRole('button', { name: 'Aberturas', exact: true }).click()
  await page.getByRole('tab', { name: 'Explorador ECO, Repertório & FSRS-5' }).click()

  // Aba Explorador: base oficial CC0, abertura identificada, aviso de amostra pequena e ritmos separados.
  await expect(page.getByText(/lichess-org\/chess-openings \(CC0-1\.0/)).toBeVisible()
  await expect(page.getByText('E20 · Nimzo-Indian Defense')).toBeVisible()
  await expect(page.getByText(/Apenas 4 partidas neste recorte/)).toBeVisible()
  await expect(page.getByText('★ Preferido')).toBeVisible()

  // Aba Repertório editável: badge de transposição e continuação salva.
  await page.getByRole('tab', { name: 'Repertório editável' }).click()
  await expect(page.getByText(/Transposição \(2 caminhos\)/)).toBeVisible()
  await expect(page.getByText('Linha principal', { exact: true })).toBeVisible()

  // Aba Treino FSRS-5: executa lance d2->d4 no tabuleiro, recebe feedback e reagenda no FSRS-5!
  await page.getByRole('tab', { name: /Treino FSRS-5/ }).click()
  await expect(page.getByText('B90 · Sicilian Defense')).toBeVisible()
  await page.locator('[data-square=d2]').click()
  await page.locator('[data-square=d4]').click()
  await expect(page.getByText(/Correto! Você jogou/)).toBeVisible()
  await page.getByRole('button', { name: /Bom \(3 dias\)/ }).click()
  await expect(page.getByText(/Reagendado para/)).toBeVisible()
})
