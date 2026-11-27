import { expect, it } from 'vitest'
import { formatScore, whiteWdl } from './evaluation'
import type { EngineLine } from '../infrastructure/desktop'

it('normaliza avaliação, limite e WDL para a perspectiva das brancas', () => {
  const line: EngineLine = {
    rank: 1, depth: 18, score: { kind: 'cp', value: 123 }, bound: 'lower',
    pv: ['e7e5'], nodes: 1000, nps: null, wdl: [600, 300, 100],
  }
  expect(formatScore(line, 'w')).toBe('≥ +1,23')
  expect(formatScore(line, 'b')).toBe('≤ -1,23')
  expect(whiteWdl(line, 'b')).toEqual([100, 300, 600])
  expect(formatScore({ ...line, bound: null, score: { kind: 'mate', value: 3 } }, 'b')).toBe('−M3')
})
