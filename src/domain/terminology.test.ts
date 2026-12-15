import { describe, expect, it } from 'vitest'
import {
  formatAlternativeLinesLabel,
  formatAverageMoveLossLabel,
  formatCentipawnLoss,
  formatExperienceLevel,
  formatModalityDisplay,
  formatPlatformDisplay,
  formatPrimaryGoal,
  formatSpacedReviewsLabel,
  formatTacticalRating,
  formatWinChanceDrop,
  SIMPLE_MODE_FORBIDDEN_JARGON,
} from './terminology'

describe('terminology (Modo Simples vs. Modo Avançado)', () => {
  it('oculta RD ±220 no Modo Simples e explica incerteza em linguagem natural', () => {
    const provisional = formatTacticalRating(1420, 220, 4, false)
    expect(provisional.label).toBe('Rating de táticas')
    expect(provisional.valueText).toBe('1420')
    expect(provisional.isProvisional).toBe(true)
    expect(provisional.subtitle).toContain('ainda está sendo estimado')
    expect(provisional.subtitle).not.toMatch(/RD/i)
    expect(provisional.technicalDetail).toBeNull()

    const established = formatTacticalRating(1685, 85, 42, false)
    expect(established.isProvisional).toBe(false)
    expect(established.subtitle).toContain('Estimativa consolidada')
    expect(established.subtitle).not.toMatch(/RD/i)
  })

  it('exibe RD e número de amostras somente quando Modo Avançado está ativado', () => {
    const advanced = formatTacticalRating(1420, 220, 4, true)
    expect(advanced.technicalDetail).toBe('RD ±220 · 4 amostras')
    expect(advanced.subtitle).toContain('RD ±220')
  })

  it('jamais vaza siglas internas proibidas nos formatadores do Modo Simples', () => {
    const outputs = [
      formatTacticalRating(1500, 210, 3, false).label,
      formatTacticalRating(1500, 210, 3, false).subtitle,
      formatSpacedReviewsLabel(7, false),
      formatAverageMoveLossLabel(false),
      formatCentipawnLoss(85, false),
      formatWinChanceDrop(14.5, false),
      formatAlternativeLinesLabel(3, false),
    ]
    for (const text of outputs) {
      for (const pattern of SIMPLE_MODE_FORBIDDEN_JARGON) {
        expect(text, `Jargão técnico "${pattern}" vazou no texto "${text}"`).not.toMatch(pattern)
      }
    }
  })

  it('exibe siglas especializadas corretamente no Modo Avançado', () => {
    expect(formatSpacedReviewsLabel(5, true)).toContain('FSRS-5')
    expect(formatAverageMoveLossLabel(true)).toContain('ACPL')
    expect(formatCentipawnLoss(120, true)).toBe('120 CPL')
    expect(formatWinChanceDrop(11.2, true)).toContain('ΔW')
    expect(formatAlternativeLinesLabel(3, true)).toContain('MultiPV 3')
  })

  it('formata níveis, plataformas, modalidades e objetivos em português brasileiro', () => {
    expect(formatExperienceLevel('intermediate')).toBe('Intermediário')
    expect(formatPlatformDisplay('chesscom')).toBe('Chess.com')
    expect(formatPlatformDisplay('cbx')).toBe('CBX')
    expect(formatModalityDisplay('Classical')).toBe('Pensadas')
    expect(formatModalityDisplay('Rapid')).toBe('Rápidas')
    expect(formatPrimaryGoal('improve_all')).toBe('Melhorar em todos os aspectos')
    expect(formatPrimaryGoal('custom', 'Chegar a 1800 FIDE')).toBe('Chegar a 1800 FIDE')
  })
})
