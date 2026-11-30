import { expect, it } from 'vitest'
import { formatScore, whiteAdvantageRatio, whiteWdl } from './evaluation'
import type { EngineLine } from '../infrastructure/desktop'

it('normaliza avaliação, limite, mate zero e WDL para a perspectiva das brancas', () => {
  const line: EngineLine = {
    rank: 1, depth: 18, score: { kind: 'cp', value: 123 }, bound: 'lower',
    pv: ['e7e5'], nodes: 1000, nps: null, wdl: [600, 300, 100],
  }
  expect(formatScore(line, 'w')).toBe('≥ +1,23')
  expect(formatScore(line, 'b')).toBe('≤ −1,23')
  expect(whiteWdl(line, 'b')).toEqual([100, 300, 600])
  expect(formatScore({ ...line, bound: null, score: { kind: 'mate', value: 3 } }, 'b')).toBe('−M3')
  expect(formatScore({ ...line, bound: null, score: { kind: 'mate', value: 0 } }, 'w')).toBe('−M0')
  expect(formatScore({ ...line, bound: null, score: { kind: 'mate', value: 0 } }, 'b')).toBe('+M0')
})

it('calcula a proporção visual da barra de avaliação sem saturar precocemente', () => {
  const base: EngineLine = {
    rank: 1, depth: 18, score: { kind: 'cp', value: 0 }, bound: null,
    pv: ['e2e4'], nodes: null, nps: null, wdl: null,
  }
  expect(whiteAdvantageRatio(base, 'w')).toBeCloseTo(0.5, 4)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'cp', value: 200 } }, 'w')).toBeGreaterThan(0.65)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'cp', value: 200 } }, 'b')).toBeLessThan(0.35)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'mate', value: 2 } }, 'w')).toBe(1)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'mate', value: 2 } }, 'b')).toBe(0)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'mate', value: 0 } }, 'w')).toBe(0)
  expect(whiteAdvantageRatio({ ...base, score: { kind: 'mate', value: 0 } }, 'b')).toBe(1)
})
