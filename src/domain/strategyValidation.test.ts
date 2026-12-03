import { describe, expect, it } from 'vitest'
import {
  previewCalculationExercises,
  previewStrategyAcademyOverview,
  previewStrategyConceptDetail,
} from './strategyAcademyPreview'
import {
  classifyGuessMoveWithChessJs,
  evalDirectionMatches,
  parseAndValidateVariationWithChessJs,
} from './strategyValidation'

describe('ChessForge Strategy Academy — validação independente chess.js', () => {
  it('valida todos os 28 conceitos (12+10+6) e os 9 exercícios de cálculo do preview offline', () => {
    const ov = previewStrategyAcademyOverview()
    expect(ov.totalConcepts).toBe(28)
    expect(ov.evaluationStructuresCount).toBe(12)
    expect(ov.piecesDynamicsCount).toBe(10)
    expect(ov.operationsTransitionsCount).toBe(6)
    expect(ov.calculationCategories).toHaveLength(9)

    const calc = previewCalculationExercises(null)
    expect(calc).toHaveLength(9)
    expect(calc.some((c) => c.category === 'blind_calculation' && c.isBlindMode)).toBe(true)

    for (const c of ov.concepts) {
      const det = previewStrategyConceptDetail(c.slug)
      const m = det.modelGame.criticalMoment
      const checkMaster = classifyGuessMoveWithChessJs(m, m.masterMoveUci)
      expect(checkMaster.legal, `${c.slug} master (${m.masterMoveUci}): ${checkMaster.error}`).toBe(true)
      expect(checkMaster.category).toBe('master_played')
      const checkEngine = classifyGuessMoveWithChessJs(m, m.enginePreferredUci)
      expect(checkEngine.legal, `${c.slug} engine (${m.enginePreferredUci}): ${checkEngine.error}`).toBe(true)
      for (const u of [...m.equivalentMovesUci, ...m.practicalAcceptableUci, ...m.objectiveErrorUci]) {
        const chk = classifyGuessMoveWithChessJs(m, u)
        expect(chk.legal, `${c.slug} move (${u}): ${chk.error}`).toBe(true)
      }
      const varCheck = parseAndValidateVariationWithChessJs(m.fen, m.illustrativeVariation)
      expect(varCheck.legal, `${c.slug} illustrative (${m.illustrativeVariation}): ${varCheck.error}`).toBe(true)
    }
  })

  it('valida variantes livres propostas em SAN com números de lance e em UCI rejeitando lances ilegais', () => {
    const blindEx = previewCalculationExercises('blind_calculation')[0]
    const sanRes = parseAndValidateVariationWithChessJs(
      blindEx.fen,
      '9. Bb5+ Bd7 10. Bxd7+ Kxd7 11. Qxd4',
    )
    expect(sanRes.legal).toBe(true)
    expect(sanRes.movesSan).toEqual(['Bb5+', 'Bd7', 'Bxd7+', 'Kxd7', 'Qxd4'])
    expect(sanRes.resultingFen).toBeTruthy()

    const uciRes = parseAndValidateVariationWithChessJs(blindEx.fen, 'd3b5 c8d7 b5d7 e8d7 d1d4')
    expect(uciRes.legal).toBe(true)
    expect(uciRes.resultingFen).toBe(sanRes.resultingFen)

    const illegal = parseAndValidateVariationWithChessJs(blindEx.fen, 'Qh8+')
    expect(illegal.legal).toBe(false)
    expect(illegal.error).toContain('inválido')
  })

  it('distingue todas as 5 categorias de decisão no modo Adivinhe o Lance', () => {
    const det = previewStrategyConceptDetail('positional_evaluation')
    const m = det.modelGame.criticalMoment

    expect(classifyGuessMoveWithChessJs(m, 'f6e4').category).toBe('master_played')
    expect(classifyGuessMoveWithChessJs(m, 'd6').category).toBe('engine_preferred')
    expect(classifyGuessMoveWithChessJs(m, 'Nc6').category).toBe('equivalent_alternative')
    expect(classifyGuessMoveWithChessJs(m, 'd5').category).toBe('practical_acceptable')
    expect(classifyGuessMoveWithChessJs(m, 'f4').category).toBe('objective_error')
    expect(classifyGuessMoveWithChessJs(m, 'g5').legal).toBe(false)
  })

  it('verifica consistência direcional de avaliações posicionais', () => {
    expect(evalDirectionMatches('white_winning', 'white_better')).toBe(true)
    expect(evalDirectionMatches('black_better', 'white_winning')).toBe(false)
    expect(evalDirectionMatches('equal_dynamic', 'equal_dynamic')).toBe(true)
  })
})
