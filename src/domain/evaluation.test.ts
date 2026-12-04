import { describe, expect, it } from 'vitest'
import {
  classificationMeta,
  formatClockSeconds,
  formatDurationSeconds,
  formatScore,
  formatWhiteScore,
  whiteAdvantageRatio,
  whiteWdl,
  whiteWinPercentFromScore,
} from './evaluation'

describe('evaluation formatting and probabilities', () => {
  it('inverts score, bounds, and WDL for black to move', () => {
    const line = {
      rank: 1,
      depth: 16,
      score: { kind: 'cp' as const, value: -125 },
      bound: 'upper' as const,
      pv: ['e7e5'],
      nodes: 1000,
      nps: 20000,
      wdl: [150, 350, 500] as [number, number, number],
    }
    expect(formatScore(line, 'w')).toBe('≤ −1,25')
    expect(formatScore(line, 'b')).toBe('≥ +1,25')
    expect(whiteWdl(line, 'w')).toEqual([150, 350, 500])
    expect(whiteWdl(line, 'b')).toEqual([500, 350, 150])
  })

  it('formats mates and calculates win probabilities consistently', () => {
    expect(formatWhiteScore({ kind: 'mate', value: 3 })).toBe('+M3')
    expect(formatWhiteScore({ kind: 'mate', value: -2 })).toBe('−M2')
    expect(formatWhiteScore({ kind: 'cp', value: 145 })).toBe('+1,45')
    expect(whiteWinPercentFromScore({ kind: 'cp', value: 0 })).toBeCloseTo(50, 4)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 1 })).toBe(100)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: -1 })).toBe(0)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 0 }, 'w')).toBe(0)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 0 }, 'b')).toBe(100)
    expect(whiteAdvantageRatio({
      rank: 1, depth: 12, score: { kind: 'cp', value: 300 }, bound: null, pv: ['e2e4'], nodes: null, nps: null, wdl: null,
    }, 'w')).toBeGreaterThan(0.7)
  })

  it('formats clocks, durations, and move classifications', () => {
    expect(formatClockSeconds(598)).toBe('9:58')
    expect(formatClockSeconds(3661)).toBe('1:01:01')
    expect(formatDurationSeconds(8.4)).toBe('8,4 s')
    expect(formatDurationSeconds(75)).toBe('1m 15s')
    expect(classificationMeta('blunder')).toEqual({ label: 'Capivarada', symbol: '??', tone: 'blunder' })
    expect(classificationMeta('best').label).toBe('Melhor lance')
  })
})
