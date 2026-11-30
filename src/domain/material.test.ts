import { describe, expect, it } from 'vitest'
import { Chess } from 'chess.js'
import { computeMaterial } from './material'

describe('cálculo de material e peças capturadas', () => {
  it('retorna equilíbrio zero e nenhuma captura na posição inicial', () => {
    const summary = computeMaterial(new Chess())
    expect(summary.whiteScore).toBe(39)
    expect(summary.blackScore).toBe(39)
    expect(summary.balance).toBe(0)
    expect(summary.capturedByWhite).toEqual([])
    expect(summary.capturedByBlack).toEqual([])
  })

  it('ordena peças capturadas por valor e calcula vantagem corretamente', () => {
    const game = new Chess()
    game.loadPgn('1. e4 d5 2. exd5 Qxd5 3. Nc3 Qe5+ 4. Be2 Bg4 5. Nf3 Bxf3 6. gxf3 *')
    const summary = computeMaterial(game)
    // Brancas perderam peão e4? Não: brancas capturaram d5 (p) e f3 (b) = 4; pretas capturaram d5 (p) e f3 (n) = 4.
    expect(summary.balance).toBe(0)
    expect(summary.capturedByWhite).toEqual(['b', 'p'])
    expect(summary.capturedByBlack).toEqual(['n', 'p'])
  })

  it('lida com promoções extras sem gerar contagens negativas de capturas', () => {
    const promoted = new Chess('4k3/8/8/8/8/8/8/3QQ2K w - - 0 1')
    const summary = computeMaterial(promoted)
    expect(summary.balance).toBe(18)
    expect(summary.capturedByBlack).not.toContain('q')
    expect(summary.capturedByWhite).toEqual(['q', 'r', 'r', 'b', 'b', 'n', 'n', 'p', 'p', 'p', 'p', 'p', 'p', 'p', 'p'])
  })
})
