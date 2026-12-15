import { expect, test } from '@playwright/test'

test('ChessForge Academy (Cálculo sem mover peças, Gerador 7 critérios, Guias Originais) e Treinador Adaptativo funcionam de ponta a ponta', async ({ page }) => {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (payload: unknown) => void>()
    let nextCb = 1
    let profile = {
      dailyMinutes: 45,
      trainingDays: ['mon', 'tue', 'wed', 'thu', 'fri', 'sat'],
      primaryModality: 'Rapid',
      chessGoal: 'Reduzir erros recorrentes e dominar finais essenciais',
      nextTournamentName: '',
      nextTournamentDate: '',
      studyPreferences: {
        tactics: 1.0,
        calculation: 1.2,
        opening: 1.0,
        middlegame: 1.0,
        endgame: 1.1,
        review: 1.0,
      },
      weeklyExerciseGoal: 35,
      weeklyReviewGamesGoal: 3,
      weeklySrsGoal: 40,
      updatedAtMs: Date.now(),
    }
    let completedMinutes = 0
    const sessions: unknown[] = []

    const exercises = [
      {
        id: 101,
        externalKey: 'curriculum:calculation-back-rank-deflection',
        sourceKind: 'original_curriculum',
        sourceAttribution: 'ChessForge (Conteúdo Didático Original)',
        sourceLicense: 'original_chessforge',
        sourceUrl: '',
        sourceGameId: null,
        sourcePly: null,
        title: 'Cálculo sem mover peças: mate de corredor em 2 lances',
        promptFen: '2r1r1k1/3Q1ppp/8/q7/8/8/5PPP/4R1K1 w - - 1 2',
        setupFen: '2r1r1k1/3Q1ppp/1q6/8/8/8/5PPP/4R1K1 b - - 0 1',
        setupMoveUci: 'b6a5',
        setupMoveSan: 'Qa5',
        posKey: '2r1r1k1/3Q1ppp/8/q7/8/8/5PPP/4R1K1 w - -',
        playerColor: 'white',
        solutionUci: ['d7e8', 'c8e8', 'e1e8'],
        solutionSan: ['Qxe8+', 'Rxe8', 'Rxe8#'],
        equivalentFirstMoves: [
          {
            moveUci: 'e1e8',
            moveSan: 'Rxe8+',
            winPctDiff: 0,
            note: 'Txe8+ também força mate em 2 lances.',
          },
        ],
        category: 'calculation',
        phase: 'Middlegame',
        themes: ['mate', 'mateIn2', 'backRankMate'],
        errorPattern: 'missed_mate',
        endgameType: '',
        openingEco: '',
        openingTags: '',
        difficultyRating: 1350,
        popularity: 100,
        pedagogicalScore: 94,
        priorityScore: 80,
        objective: 'Calcular a sequência forçada de xeque-mate em 2 lances sem mover as peças.',
        explanation: 'Tanto 1.Dxe8+ Txe8 2.Txe8# quanto 1.Txe8+ Txe8 2.Dxe8# dão mate forçado.',
        hintText: 'Verifique a sobrecarga da torre em c8 na oitava fileira.',
        srsState: 'new',
        srsStability: 0,
        srsDifficulty: 0,
        srsReps: 0,
        srsLapses: 0,
        srsDueAtMs: Date.now() - 1000,
        srsScheduledDays: 0,
        isDue: true,
        srsAlgoVersion: 'fsrs-5-v1',
      },
    ]

    function buildPlan() {
      return {
        id: 1,
        planVersion: 'cf-coach-v1',
        generatedAtMs: Date.now(),
        triggerReason: 'profile_updated',
        dailyMinutes: profile.dailyMinutes,
        trainingDaysCount: profile.trainingDays.length,
        primaryModality: profile.primaryModality,
        daysToTournament: profile.nextTournamentDate ? 12 : null,
        disclaimer:
          'Compromisso técnico ChessForge: este plano organiza hábitos verificáveis a partir de suas partidas e revisões FSRS-5, sem prometer ganhos específicos de rating.',
        allocations: [
          {
            pillar: 'tactics',
            label: 'Tática',
            sharePct: 24,
            dailyMinutes: Math.round(profile.dailyMinutes * 0.24),
            weeklyMinutes: Math.round(profile.dailyMinutes * 0.24) * profile.trainingDays.length,
            diagnosticSignal: 0.72,
            backlogSignal: 0.1,
            tournamentAdjustment: 0.05,
            preferenceWeight: profile.studyPreferences.tactics,
            reason: 'Ajustado por: alta prioridade diagnóstica (72%).',
          },
          {
            pillar: 'calculation',
            label: 'Cálculo',
            sharePct: 22,
            dailyMinutes: Math.round(profile.dailyMinutes * 0.22),
            weeklyMinutes: Math.round(profile.dailyMinutes * 0.22) * profile.trainingDays.length,
            diagnosticSignal: 0.55,
            backlogSignal: 0.0,
            tournamentAdjustment: 0.0,
            preferenceWeight: profile.studyPreferences.calculation,
            reason: 'Ajustado por: ocorrência moderada nos diagnósticos (55%).',
          },
        ],
        dailyRoutine: [
          {
            order: 1,
            pillar: 'calculation',
            title: 'Laboratório de cálculo sem mover peças',
            minutes: 15,
            actionDescription: 'Visualizar linhas forçadas completas antes de submeter.',
            targetView: 'academy',
            targetCategory: 'calculation',
          },
        ],
        weeklyRoutine: profile.trainingDays.map((d) => ({
          dayCode: d,
          dayLabel: d.toUpperCase(),
          totalMinutes: profile.dailyMinutes,
          focus: 'Ênfase em Tática e Cálculo',
          blocks: [],
        })),
        monthlyMilestones: [
          {
            weekNumber: 1,
            focusTitle: 'Diagnóstico ativo e ataque a Tática',
            objective: 'Reduzir erros imediatos.',
            measurableTarget: 'Concluir 35 exercícios na semana.',
          },
        ],
        rationale: ['Distribuição baseada na modalidade principal e sinais reais do Player Intelligence.'],
        signals: {
          analyzedGames: 6,
          unanalyzedPersonalGames: 2,
          dueOpeningSrs: 4,
          dueAcademyReviews: 3,
          recentAttempts7d: 5,
          recentSolveRate7d: 80,
          topWeaknesses: ['Mate perdido (prioridade 72/100, conf. 92%)'],
          daysToTournament: profile.nextTournamentDate ? 12 : null,
        },
      }
    }

    ;(window as unknown as Record<string, unknown>).isTauri = true
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: (fn: (p: unknown) => void) => {
        const id = nextCb++
        callbacks.set(id, fn)
        return id
      },
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        if (cmd === 'load_local') {
          return {
            settings: {
              enginePath: null,
              theme: 'dark',
              syncOnStartup: false,
              analysisThreads: 2,
              analysisHashMb: 64,
              backgroundAnalysisThreads: 1,
            },
            workspace: {
              pgn: '',
              cursor: 0,
              flipped: false,
              updatedAt: new Date().toISOString(),
            },
          }
        }
        if (cmd === 'get_academy_overview') {
          return {
            dataset: {
              sourceUrl: 'https://database.lichess.org/#puzzles',
              downloadUrl: 'https://database.lichess.org/lichess_db_puzzle.csv.zst',
              license: 'CC0-1.0',
              format: 'CSV / Zstandard (.csv, .csv.zst)',
              notes: 'Streaming incremental offline.',
              localLichessCount: 120,
              localOwnGameCount: 8,
              localCurriculumCount: 6,
              dueReviewsCount: 1,
            },
            categories: [],
            totalExercises: 134,
            totalAttempts: 4,
            solvedAttempts: 3,
            solveRatePct: 75,
            avgElapsedSec: 12.4,
            avgRetentionPct: 91.5,
            guides: [
              {
                slug: 'guia-calculo-sem-mover',
                pillar: 'calculation',
                title: 'Cálculo limpo sem mover peças (árvore enxuta)',
                summary: 'Visualização disciplinada de linhas forçadas.',
                checklist: ['1. Liste lances candidatos forçados.'],
                attribution: 'ChessForge (Conteúdo Didático Original)',
                license: 'original_chessforge',
              },
            ],
            recentImports: [],
          }
        }
        if (cmd === 'list_academy_exercises') {
          return exercises
        }
        if (cmd === 'evaluate_academy_attempt') {
          return {
            exerciseId: 101,
            solved: true,
            usedEquivalentAlt: true,
            matchedMoveSan: 'Rxe8+',
            feedback: 'Correto (alternativa equivalente aceita: Rxe8+)! Linha principal de referência: Qxe8+ Rxe8 Rxe8#.',
            expectedLineSan: ['Qxe8+', 'Rxe8', 'Rxe8#'],
            equivalentAlternatives: exercises[0].equivalentFirstMoves,
            fsrsRating: 3,
            nextState: 'review',
            nextStability: 3.17,
            nextDifficulty: 5.2,
            retrievabilityBefore: 1.0,
            scheduledDays: 3.0,
            nextDueAtMs: Date.now() + 3 * 86_400_000,
            preview: { againDays: 0.007, hardDays: 1, goodDays: 8, easyDays: 14 },
            algoVersion: 'fsrs-5-v1',
          }
        }
        if (cmd === 'generate_own_game_exercises') {
          return {
            candidatesScanned: 12,
            generatedOrUpdated: 4,
            rejectedIllegalOrTerminal: 0,
            rejectedLowStockfishQuality: 3,
            rejectedNoRelevantSolution: 2,
            rejectedAmbiguousObjective: 2,
            rejectedLowPedagogicalValue: 1,
          }
        }
        if (cmd === 'get_coach_report') {
          return {
            profile,
            activePlan: buildPlan(),
            planHistoryCount: 2,
            adherence7dPct: completedMinutes > 0 ? 15.0 : 0.0,
            plannedMinutes7d: profile.dailyMinutes * profile.trainingDays.length,
            completedMinutes7d: completedMinutes,
            exercisesSolved7d: 12,
            srsReviews7d: 18,
            gamesAnalyzed7d: 2,
            weeklyExerciseProgressPct: 34.3,
            weeklySrsProgressPct: 45.0,
            weeklyGamesProgressPct: 66.7,
            recentSessions: sessions,
            adaptationNotices: ['Plano recalculado automaticamente com evidências recentes.'],
          }
        }
        if (cmd === 'save_coach_profile') {
          profile = args.profile as typeof profile
          return buildPlan()
        }
        if (cmd === 'log_coach_session') {
          const req = args.request as Record<string, unknown>
          completedMinutes += Number(req.completedMinutes ?? 0)
          sessions.unshift({
            id: sessions.length + 1,
            planId: 1,
            dateYmd: '2026-12-01',
            blockPillar: String(req.blockPillar ?? 'calculation'),
            title: String(req.title ?? ''),
            plannedMinutes: Number(req.plannedMinutes ?? 15),
            completedMinutes: Number(req.completedMinutes ?? 15),
            completed: true,
            notes: String(req.notes ?? ''),
            loggedAtMs: Date.now(),
          })
          return sessions[0]
        }
        if (cmd === 'list_edu_courses') return []
        return null
      },
    }
  })

  await page.goto('/')

  // 1) Abre Táticas -> Laboratório e testa Cálculo sem mover peças com alternativa equivalente
  await page.getByRole('button', { name: 'Táticas', exact: true }).click()
  await page.getByRole('tab', { name: /Laboratório e base aberta/ }).click()
  await expect(page.getByText('Exercícios offline')).toBeVisible()
  await expect(page.getByText('134', { exact: true })).toBeVisible()
  await expect(page.getByText('Laboratório de Cálculo sem mover peças:')).toBeVisible()

  await page.getByLabel('Sequência calculada sem mover peças').fill('e1e8 c8e8 d7e8')
  await page.getByRole('button', { name: 'Validar cálculo' }).click()
  await expect(page.getByText(/alternativa equivalente aceita: Rxe8\+/)).toBeVisible()
  await expect(page.getByText(/FSRS-5 \(fsrs-5-v1\)/)).toBeVisible()

  // 2) Aba Base Lichess CC0, Gerador 7 critérios e Guias Originais
  await page.getByRole('tab', { name: /Base Lichess CC0/ }).click()
  await expect(page.getByText(/CC0-1\.0 \(Domínio Público\)/)).toBeVisible()
  await page.getByRole('button', { name: /Gerar exercícios das minhas partidas analisadas/ }).click()
  await expect(page.getByText(/4 exercício\(s\) validado\(s\)/)).toBeVisible()
  await expect(page.getByText('Cálculo limpo sem mover peças (árvore enxuta)')).toBeVisible()

  // 3) Abre o Treinador pessoal -> Plano detalhado, verifica aviso sem promessa de rating, registra conclusão e confere aderência
  await page.getByRole('navigation').getByRole('button', { name: 'Treinador pessoal', exact: true }).click()
  await page.getByRole('tab', { name: 'Plano detalhado' }).click()
  await expect(page.getByText(/sem prometer ganhos específicos de rating/)).toBeVisible()
  await expect(page.getByText(/Distribuição adaptativa do tempo/)).toBeVisible()

  await page.getByRole('button', { name: /Marcar concluído/ }).first().click()
  await expect(page.getByText(/registrado na aderência semanal/)).toBeVisible()

  await page.getByRole('tab', { name: /Evolução e aderência/ }).click()
  await expect(page.getByText('15.0%')).toBeVisible()
  await expect(
    page.getByRole('cell', { name: 'Laboratório de cálculo sem mover peças' }),
  ).toBeVisible()
})
