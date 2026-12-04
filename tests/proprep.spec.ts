import { expect, test } from '@playwright/test'

test('Preparação Competitiva Pro: Banco FTS5/Posicional, Torneios, Adversários, Engines UCI, Syzygy e Relatórios', async ({ page }) => {
  await page.addInitScript(() => {
    ;(window as unknown as Record<string, unknown>).isTauri = true
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => 1,
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case 'get_platform_info':
            return {
              os: 'windows',
              isMobile: false,
              isAndroid: false,
              isWindows: true,
              supportsExternalEngineExe: true,
              supportsEmbeddedMobileEngine: false,
              embeddedEngineAvailable: false,
              embeddedEnginePath: null,
              backendName: 'desktop-persistent-uci',
            }
          case 'load_local':
            return {
              settings: {
                enginePath: 'C:\\Engines\\stockfish.exe',
                theme: 'dark',
                syncOnStartup: false,
                analysisThreads: 2,
                analysisHashMb: 64,
                backgroundAnalysisThreads: 1,
              },
              workspace: null,
            }
          case 'load_studio_overview':
            return {
              totalGames: 12,
              personalGames: 10,
              referenceGames: 2,
              analyzedGames: 8,
              linkedAccounts: 1,
              repertoires: 2,
              dueSrsCards: 3,
              recentGames: [],
            }
          case 'list_player_profiles':
            return []
          case 'get_analysis_queue':
            return { jobs: [], running: false, paused: false, cacheEntries: 0 }
          case 'get_pro_index_status':
            return {
              totalGames: 1500,
              indexedGames: 1500,
              pendingGames: 0,
              totalPositionsIndexed: 16500,
              fts5Enabled: true,
              fts5Rows: 1500,
              indexVersion: 1,
            }
          case 'search_pro_database':
            return {
              items: [
                {
                  gameId: 42,
                  white: 'Eduardo Tostes',
                  black: 'GM Rival',
                  whiteElo: 2150,
                  blackElo: 2210,
                  result: '1-0',
                  playedOn: '2026.11.20',
                  event: 'Aberto Paulista',
                  modality: 'Classical',
                  timeControl: '5400+30',
                  eco: 'B90',
                  openingName: 'Sicilian Defense: Najdorf',
                  ownership: 'personal',
                  plyCount: 64,
                  matchedPly: 10,
                },
              ],
              totalMatches: 1,
              hasMore: false,
              nextCursor: null,
              elapsedMs: 3,
              usedFts5: Boolean((args.query as Record<string, unknown>)?.textQuery),
              usedPositionHash: Boolean((args.query as Record<string, unknown>)?.exactFen),
              usedPawnHash: false,
              usedMoveSequence: false,
              collisionVerified: true,
            }
          case 'list_tournaments':
            return [
              {
                id: 1,
                name: 'Aberto Estadual 2027',
                startDate: '2027-02-15',
                endDate: '2027-02-20',
                modality: 'Classical',
                objectives: 'Consistência e gestão de relógio',
                roundsCount: 7,
                dailyTrainingMinutes: 60,
                status: 'upcoming',
                notes: '',
                prepTotalItems: 6,
                prepCompletedItems: 2,
                prepCompletionPct: 33.3,
                reviewedRounds: 0,
                updatedAtMs: Date.now(),
              },
            ]
          case 'get_tournament_detail':
            return {
              tournament: {
                id: 1,
                name: 'Aberto Estadual 2027',
                startDate: '2027-02-15',
                endDate: '2027-02-20',
                modality: 'Classical',
                objectives: 'Consistência e gestão de relógio',
                roundsCount: 7,
                dailyTrainingMinutes: 60,
                status: 'upcoming',
                notes: '',
                prepTotalItems: 6,
                prepCompletedItems: 2,
                prepCompletionPct: 33.3,
                reviewedRounds: 0,
                updatedAtMs: Date.now(),
              },
              prepItems: [
                {
                  id: 10,
                  tournamentId: 1,
                  category: 'repertoire',
                  title: 'Revisão de repertório ativo (Brancas e Pretas)',
                  description: 'Revisar linhas FSRS-5',
                  targetMinutes: 45,
                  completedMinutes: 45,
                  completed: true,
                  priority: 1,
                  evidenceNote: '2 repertórios, 3 cartões FSRS-5 vencidos.',
                  updatedAtMs: Date.now(),
                },
              ],
              rounds: [
                {
                  id: 101,
                  tournamentId: 1,
                  roundNumber: 1,
                  opponentName: 'FM Exemplo',
                  opponentRating: 2300,
                  playerColor: 'white',
                  result: '*',
                  gameId: null,
                  timeManagementNote: '',
                  postRoundReview: '',
                  keyTakeaways: '',
                  reviewed: false,
                  updatedAtMs: Date.now(),
                },
              ],
              targetMinutesTotal: 270,
              completedMinutesTotal: 90,
              studyOnlyDisclaimer: 'Uso exclusivo para estudo prévio e revisão pós-rodada.',
            }
          case 'list_opponents':
            return [
              {
                id: 7,
                displayName: 'GM Adversário',
                platform: 'lichess',
                username: 'gm_adversario',
                notes: '',
                linkedGamesCount: 6,
                updatedAtMs: Date.now(),
              },
            ]
          case 'generate_opponent_prep_report':
            return {
              opponent: {
                id: 7,
                displayName: 'GM Adversário',
                platform: 'lichess',
                username: 'gm_adversario',
                notes: '',
                linkedGamesCount: 6,
                updatedAtMs: Date.now(),
              },
              modalityFilter: 'all',
              totalGames: 6,
              analyzedGames: 2,
              whiteGames: 3,
              blackGames: 3,
              whiteScorePct: 66.7,
              blackScorePct: 50.0,
              avgPlyCount: 72.5,
              endgameReachPct: 66.7,
              modalities: [],
              whiteRepertoire: [
                {
                  eco: 'B90',
                  openingName: 'Sicilian Defense',
                  variation: 'Najdorf',
                  games: 3,
                  sharePct: 100,
                  wins: 2,
                  draws: 0,
                  losses: 1,
                  scorePct: 66.7,
                  scoreCiLow: 20.8,
                  scoreCiHigh: 93.9,
                  smallSampleWarning: 'Amostra pequena (n=3).',
                  evidenceGameIds: [1, 2, 3],
                },
              ],
              blackRepertoire: [],
              recurrentDeviations: [],
              observablePatterns: [
                {
                  label: 'Tendência a finais longos (≥ 35 lances)',
                  category: 'endgame',
                  sampleSize: 6,
                  ratePct: 66.7,
                  summary: '4 de 6 partidas ultrapassaram 70 meios-lances.',
                  evidenceGameIds: [1, 2],
                },
              ],
              sampleWarning: 'Amostra reduzida (6 partidas).',
              uncertaintyDisclaimer: 'Frequências passadas não garantem escolhas futuras.',
              isolatedFromPersonalStats: true,
            }
          case 'list_configured_engines':
            return [
              {
                id: 1,
                name: 'Stockfish 19',
                executablePath: 'C:\\Engines\\stockfish.exe',
                resourceProfile: 'equilibrado',
                threads: 2,
                hashMb: 64,
                limitStrength: false,
                uciElo: null,
                skillLevel: null,
                isPrimary: true,
                notes: '',
                executableExists: true,
                updatedAtMs: Date.now(),
              },
            ]
          case 'compare_engines_on_position':
            return {
              fen: String((args.request as Record<string, unknown>)?.fen ?? ''),
              entries: [
                {
                  engineId: 1,
                  engineLabel: 'Stockfish 19',
                  engineUciName: 'Stockfish 19',
                  resourceProfile: 'equilibrado',
                  bestMove: 'e2e4',
                  depth: 14,
                  nodes: 120000,
                  nps: 450000,
                  tbHits: 0,
                  elapsedMs: 280,
                  score: { kind: 'cp', value: 32 },
                  wdl: [400, 510, 90],
                  lines: [],
                  error: null,
                },
              ],
              consensusBestMove: 'e2e4',
              maxCpSpread: null,
              summary: 'Consenso entre as engines para o lance e2e4.',
              studyOnlyNotice: 'Comparação destinada exclusivamente ao estudo offline.',
            }
          case 'inspect_syzygy_inventory':
            return {
              settings: { paths: ['C:\\Syzygy34'], probeLimit: 5, fiftyMoveRule: true },
              validWdlFiles: 35,
              validDtzFiles: 35,
              invalidFiles: 0,
              missingDtzCompanions: 0,
              maxPiecesInstalled: 4,
              piecesBreakdown: { '3': 5, '4': 30 },
              totalBytes: 72000000,
              installedSignatures: ['KQvK', 'KRvK'],
              recommendedPacks: [
                {
                  id: 'syzygy-3-4',
                  label: 'Conjunto Compacto (3–4 peças)',
                  maxPieces: 4,
                  approxSize: '~70 MB',
                  recommendedFor: 'Android e notebooks',
                },
              ],
              licensingNote: 'Arquivos Syzygy permanecem fora do repositório.',
            }
          case 'probe_syzygy_position':
            return {
              fen: String(args.fen ?? ''),
              materialSignature: 'KQvK',
              pieceCount: 3,
              castlingRightsPresent: false,
              halfmoveClock: 90,
              fiftyMoveRuleEnabled: true,
              fiftyMoveRuleApplies: true,
              wdl: 'cursed_win',
              dtz: 20,
              mateInMoves: null,
              localTableAvailable: true,
              probeSource: 'elementary_exact_oracle',
              tbHits: null,
              bestMoves: [
                {
                  moveUci: 'c2d3',
                  wdlAfter: 'cursed_win',
                  zeroesFiftyMoveClock: false,
                  isCheckmate: false,
                  note: 'Mantém a dama segura.',
                },
              ],
              explanation: 'Vitória amaldiçoada: regra dos 50 lances pode forçar empate.',
            }
          case 'generate_competitive_report':
            return {
              metadata: {
                reportKind: 'competitive_performance',
                title: 'Relatório de Desempenho Competitivo',
                generatedAtIso: '2026-12-01T19:00:00Z',
                filtersSummary: 'Todos os registros aplicáveis',
                totalGamesInScope: 10,
                analyzedGamesInScope: 8,
                analysisCoveragePct: 80.0,
                methodology: 'cf-eval-v1 + cf-intel-v1 (Wilson CI 95%)',
                dataSource: 'Banco local SQLite (chessforge.sqlite3)',
                fairPlayNotice: 'Uso exclusivo para estudo offline e preparação prévia.',
              },
              format: 'markdown',
              suggestedFilename: 'chessforge-relatorio-competitive_performance-2026-12-01.md',
              mimeType: 'text/markdown',
              content: '# Relatório de Desempenho Competitivo\n\nCobertura: 8/10 (80.0%)',
            }
          default:
            return null
        }
      },
    }
  })

  await page.goto('/')
  await page.getByRole('button', { name: 'Campeonatos', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Campeonatos', exact: true })).toBeVisible()

  // 1) Banco Profissional FTS5 + Posição (também acessível via aba Banco Profissional dentro de Campeonatos)
  await page.getByRole('tab', { name: 'Banco Profissional' }).click()
  await page.getByLabel('Busca textual indexada (SQLite FTS5)').fill('Paulista')
  await page.getByRole('button', { name: 'Executar busca profissional' }).click()
  await expect(page.getByTestId('prodb-results')).toContainText('Sicilian Defense: Najdorf')
  await expect(page.getByTestId('prodb-search-meta')).toContainText('FTS5')

  // 2) Torneios
  await page.getByRole('tab', { name: 'Torneios', exact: true }).click()
  await expect(page.getByTestId('tournament-detail')).toContainText('Aberto Estadual 2027')
  await expect(page.getByTestId('tournament-detail')).toContainText('Revisão de repertório ativo')

  // 3) Adversários
  await page.getByRole('tab', { name: 'Adversários', exact: true }).click()
  await page.getByRole('button', { name: /GM Adversário/ }).click()
  await expect(page.getByTestId('opponent-prep-report')).toContainText('Frequências passadas não garantem escolhas futuras')

  // 4) Engines UCI
  await page.getByRole('tab', { name: 'Engines UCI', exact: true }).click()
  await page.getByRole('button', { name: 'Comparar engines configuradas' }).click()
  await expect(page.getByTestId('engine-compare-report')).toContainText('Consenso entre as engines para o lance e2e4')

  // 5) Syzygy (WDL, DTZ e regra dos 50 lances)
  await page.getByRole('tab', { name: 'Syzygy', exact: true }).click()
  await page.getByRole('button', { name: /Consultar Syzygy/ }).click()
  await expect(page.getByTestId('syzygy-probe-result')).toContainText('Vitória amaldiçoada')
  await expect(page.getByTestId('syzygy-probe-result')).toContainText('Regra dos 50 lances ativa')

  // 6) Relatórios exportáveis
  await page.getByRole('tab', { name: 'Relatórios', exact: true }).click()
  await page.getByRole('button', { name: 'Visualizar relatório' }).click()
  await expect(page.getByTestId('generated-report-preview')).toContainText('Relatório de Desempenho Competitivo')
  await expect(page.getByTestId('generated-report-preview')).toContainText('Cobertura: 8/10 (80%)')
})
