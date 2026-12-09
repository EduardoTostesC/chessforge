import { Chess } from 'chess.js'
import { describe, expect, it } from 'vitest'
import {
  classificationMeta,
  evalSnapshotToWhiteEval,
  formatClockSeconds,
  formatDurationSeconds,
  formatEvalDelta,
  formatScore,
  formatWhiteEvalCompact,
  formatWhiteEvalFull,
  formatWhiteScore,
  terminalWhiteEval,
  uciLineToWhiteEval,
  whiteAdvantageRatio,
  whiteAdvantageRatioFromWhiteEval,
  whiteWdl,
  whiteWinPercentFromScore,
} from './evaluation'

describe('evaluation formatting, perspective contracts, and probabilities', () => {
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

  it('normalizes UCI side-to-move lines and stored white snapshots without double-inverting', () => {
    // Stockfish reports +350 cp when Black is to move => Black is ahead => WhiteEval must be -350 cp!
    const blackAheadLine = {
      rank: 1,
      depth: 18,
      score: { kind: 'cp' as const, value: 350 },
      bound: null,
      pv: ['d8h4'],
      nodes: 42000,
      nps: 500000,
      wdl: [800, 150, 50] as [number, number, number],
    }
    const whiteEval = uciLineToWhiteEval(blackAheadLine, 'b')
    expect(whiteEval.score).toEqual({ kind: 'cp', value: -350 })
    expect(whiteEval.wdlWhite).toEqual([50, 150, 800])
    expect(formatWhiteEvalFull(whiteEval)).toBe('−3,50')
    expect(formatWhiteEvalCompact(whiteEval)).toBe('3,5')
    expect(whiteAdvantageRatioFromWhiteEval(whiteEval)).toBeLessThan(0.25)

    // Stored EvalSnapshot is already White-perspective: passing sideToMove='b' must NOT flip its sign.
    const snapEval = evalSnapshotToWhiteEval(
      { whiteScore: { kind: 'cp', value: 420 }, bound: null, depth: 16, nodes: 55000, wdlWhite: [860, 120, 20] },
      'b',
    )
    expect(snapEval?.score).toEqual({ kind: 'cp', value: 420 })
    expect(formatWhiteEvalFull(snapEval!)).toBe('+4,20')
    expect(whiteAdvantageRatioFromWhiteEval(snapEval!)).toBeGreaterThan(0.75)
  })

  it('detects terminal checkmates and draws deterministically without engine ambiguity', () => {
    // Fool's mate: White is checkmated (White to move => Black won => -M0, ratio 0)
    const whiteMated = new Chess()
    whiteMated.move('f3')
    whiteMated.move('e5')
    whiteMated.move('g4')
    whiteMated.move('Qh4#')
    const matedEval = terminalWhiteEval(whiteMated)
    expect(matedEval?.terminal).toBe('checkmate')
    expect(formatWhiteEvalFull(matedEval!)).toBe('−M0')
    expect(whiteAdvantageRatioFromWhiteEval(matedEval!)).toBe(0)

    // Scholar's mate: Black is checkmated (Black to move => White won => +M0, ratio 1)
    const blackMated = new Chess()
    blackMated.move('e4')
    blackMated.move('e5')
    blackMated.move('Qh5')
    blackMated.move('Nc6')
    blackMated.move('Bc4')
    blackMated.move('Nf6')
    blackMated.move('Qxf7#')
    const whiteWonEval = terminalWhiteEval(blackMated)
    expect(whiteWonEval?.terminal).toBe('checkmate')
    expect(formatWhiteEvalFull(whiteWonEval!)).toBe('+M0')
    expect(whiteAdvantageRatioFromWhiteEval(whiteWonEval!)).toBe(1)

    // Stalemate: 0,00 and 50%
    const stalemate = new Chess('7k/5Q2/6K1/8/8/8/8/8 b - - 0 1')
    const drawEval = terminalWhiteEval(stalemate)
    expect(drawEval?.terminal).toBe('draw')
    expect(formatWhiteEvalFull(drawEval!)).toBe('0,00')
    expect(whiteAdvantageRatioFromWhiteEval(drawEval!)).toBe(0.5)
  })

  it('formats mates, eval deltas, and calculates win probabilities consistently', () => {
    expect(formatWhiteScore({ kind: 'mate', value: 3 })).toBe('+M3')
    expect(formatWhiteScore({ kind: 'mate', value: -2 })).toBe('−M2')
    expect(formatWhiteScore({ kind: 'cp', value: 145 })).toBe('+1,45')
    expect(formatEvalDelta(
      { whiteScore: { kind: 'cp', value: 25 }, bound: null, depth: 16, nodes: null, wdlWhite: null },
      { whiteScore: { kind: 'cp', value: 420 }, bound: null, depth: 16, nodes: null, wdlWhite: null },
    )).toBe('+3,95')
    expect(whiteWinPercentFromScore({ kind: 'cp', value: 0 })).toBeCloseTo(50, 4)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 1 })).toBe(100)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: -1 })).toBe(0)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 0 }, 'w')).toBe(0)
    expect(whiteWinPercentFromScore({ kind: 'mate', value: 0 }, 'b')).toBe(100)
    expect(whiteAdvantageRatio({
      rank: 1, depth: 12, score: { kind: 'cp', value: 300 }, bound: null, pv: ['e2e4'], nodes: null, nps: null, wdl: null,
    }, 'w')).toBeGreaterThan(0.7)
  })

  it('formats clocks, durations, and standardized move classifications', () => {
    expect(formatClockSeconds(598)).toBe('9:58')
    expect(formatClockSeconds(3661)).toBe('1:01:01')
    expect(formatDurationSeconds(8.4)).toBe('8,4 s')
    expect(formatDurationSeconds(75)).toBe('1m 15s')
    expect(classificationMeta('blunder')).toEqual({ label: 'Erro grave', symbol: '??', tone: 'blunder' })
    expect(classificationMeta('blunder', { informalBlunder: true })).toEqual({ label: 'Capivarada', symbol: '??', tone: 'blunder' })
    expect(classificationMeta('incomplete').label).toBe('Análise incompleta')
    expect(classificationMeta('best').label).toBe('Melhor lance')
  })
})
