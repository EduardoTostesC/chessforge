import { describe, expect, it } from 'vitest'
import { evaluateFiftyMoveRisk, validateEndgameSequenceWithChessJs } from './endgameValidation'

describe('endgameValidation (validação independente em chess.js)', () => {
  it('valida toda a sequência de 13 meios-lances do Estudo de Saavedra (1895) incluindo subpromoção c8=T!', () => {
    const saavedra = validateEndgameSequenceWithChessJs('8/8/1KP5/3r4/8/8/8/k7 w - - 0 1', [
      'c6c7',
      'd5d6',
      'b6b5',
      'd6d5',
      'b5b4',
      'd5d4',
      'b4b3',
      'd4d3',
      'b3c2',
      'd3d4',
      'c7c8r',
      'd4a4',
      'c2b3',
    ])
    expect(saavedra.valid, saavedra.error ?? undefined).toBe(true)
    expect(saavedra.movesSan[10]).toBe('c8=R')
    expect(saavedra.movesSan[12]).toBe('Kb3')
    expect(saavedra.isStalemate).toBe(false)
  })

  it('valida Estudo de Réti (1921), mate de Bispo+Cavalo no canto certo e subpromoção a Cavalo com garfo', () => {
    const reti = validateEndgameSequenceWithChessJs('7K/8/k1P5/7p/8/8/8/8 w - - 0 1', ['h8g7', 'h5h4', 'g7f6', 'a6b6', 'f6e5'])
    expect(reti.valid).toBe(true)

    const kbnMate = validateEndgameSequenceWithChessJs('7k/4N3/6K1/8/5B2/8/8/8 w - - 0 1', ['f4e5'])
    expect(kbnMate.valid).toBe(true)
    expect(kbnMate.isCheckmate).toBe(true)

    const knightPromo = validateEndgameSequenceWithChessJs('8/2q1P1k1/8/3K4/8/8/8/8 w - - 0 1', ['e7e8n'])
    expect(knightPromo.valid).toBe(true)
    expect(knightPromo.movesSan[0]).toBe('e8=N+')
  })

  it('detecta afogamento, regra dos 50 lances (Cursed Win) e rejeita lances ilegais', () => {
    const stalemate = validateEndgameSequenceWithChessJs('7k/4Q3/5K2/8/8/8/8/8 w - - 0 1', ['e7f7'])
    expect(stalemate.valid).toBe(true)
    expect(stalemate.isStalemate).toBe(true)

    const illegal = validateEndgameSequenceWithChessJs('6k1/8/6K1/8/8/8/8/Q7 w - - 0 1', ['a1b3'])
    expect(illegal.valid).toBe(false)

    const fiftyOk = evaluateFiftyMoveRisk(20, 32)
    expect(fiftyOk.isCursedOrDrawn).toBe(false)

    const fiftyCursed = evaluateFiftyMoveRisk(90, 32)
    expect(fiftyCursed.isCursedOrDrawn).toBe(true)
  })
})
