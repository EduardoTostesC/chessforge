import { describe, expect, it } from 'vitest'
import {
  convertNotationLocallyWithChessJs,
  detectPdfEncryptionMarker,
  validateLibraryPgnWithChessJs,
} from './libraryNotation'
import {
  previewAuditEditorialManifest,
  previewLibraryGameDetail,
  previewSearchLibraryOverview,
} from './libraryPreview'

describe('ChessForge Library — validação chess.js, conversor de notação, DRM e bloqueio editorial', () => {
  it('valida as 12 partidas dos 12 GMs prioritários, os 14 livros de referência e a meta editorial de 825 partidas', () => {
    const ov = previewSearchLibraryOverview({})
    expect(ov.editorialGoalGames).toBe(825)
    expect(ov.playersCount).toBe(12)
    expect(ov.publishedHistoricalGames).toBe(12)
    expect(ov.referenceBooksCount).toBe(14)
    expect(ov.studiesCount).toBe(4)

    for (const g of ov.games) {
      const det = previewLibraryGameDetail(g.id)
      const check = validateLibraryPgnWithChessJs(det.pgn)
      expect(check.legal, `${g.id}: ${check.error}`).toBe(true)
      expect(det.summary.commentaryAuthor).toContain('ChessForge')
    }
  })

  it('converte notação descritiva histórica (EN e PT) e algébrica com figurinhas exigindo revisão humana', () => {
    const en = convertNotationLocallyWithChessJs(
      '1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4 4. O-O',
      'descriptive_english',
    )
    expect(en.movesSan).toEqual(['e4', 'e5', 'Nf3', 'Nc6', 'Bc4', 'Bc5', 'O-O'])
    expect(en.requiresHumanReview).toBe(true)

    const pt = convertNotationLocallyWithChessJs(
      '1. P-4R P-4R 2. C-3BR C-3BD 3. B-4BD',
      'descriptive_portuguese',
    )
    expect(pt.movesSan).toEqual(['e4', 'e5', 'Nf3', 'Nc6', 'Bc4'])

    const fig = convertNotationLocallyWithChessJs(
      '1. e4 c5 2. ♘f3 d6 3. d4 cxd4 4. Cxd4 {Siciliana}',
      'algebraic_pgn',
    )
    expect(fig.movesSan).toEqual(['e4', 'c5', 'Nf3', 'd6', 'd4', 'cxd4', 'Nxd4'])
    expect(fig.convertedPgn).toContain('{Siciliana}')
  })

  it('detecta PDF criptografado (/Encrypt) sem contornar DRM e bloqueia vazamento privado no pipeline editorial', () => {
    const enc = new TextEncoder().encode('%PDF-1.7\n1 0 obj << /Encrypt 2 0 R >> endobj\n%%EOF')
    const drmCheck = detectPdfEncryptionMarker(enc)
    expect(drmCheck.validHeader).toBe(true)
    expect(drmCheck.hasDrmOrEncryption).toBe(true)

    const clean = new TextEncoder().encode('%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n%%EOF')
    const okCheck = detectPdfEncryptionMarker(clean)
    expect(okCheck.validHeader).toBe(true)
    expect(okCheck.hasDrmOrEncryption).toBe(false)

    expect(() =>
      previewAuditEditorialManifest({
        packageId: 'pkg-priv',
        title: 'Privado',
        version: '1.0.0',
        origin: 'livro.pdf',
        author: 'Usuário',
        license: 'Privado',
        distributionPermission: 'private_local_only',
        targetCollectionId: 'col-bobby-fischer',
        containsPrivatePdf: true,
      }),
    ).toThrow(/BLOQUEIO EDITORIAL/)
  })
})
