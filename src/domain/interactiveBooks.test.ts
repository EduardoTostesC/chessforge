import { describe, expect, it } from 'vitest'
import {
  ALL_BOOK_CATEGORIES,
  getPreviewAllBooks,
  parseFreeVariationChessJs,
  previewAddBookAnnotation,
  previewGetBookDetail,
  previewImportBookPackJson,
  previewLinkBookPdfAndPage,
  previewSaveBookCheckpoint,
  previewSubmitBookAttempt,
  UNIT_TYPE_LABELS,
  validateBookUnitsWithChessJs,
} from './interactiveBooksPreview'

describe('ChessForge Interactive Books — validação chess.js, pedagogia e integridade', () => {
  it('valida todas as 11 categorias e todos os 20 tipos de unidades pedagógicas em chess.js', () => {
    const books = getPreviewAllBooks()
    expect(books.length).toBe(11)

    const seenCategories = new Set(books.map((b) => b.summary.category))
    for (const cat of ALL_BOOK_CATEGORIES) {
      expect(seenCategories.has(cat)).toBe(true)
    }

    const foundations = previewGetBookDetail('book-fundamentos-vivos')
    expect(foundations.units.length).toBe(20)

    const seenUnitTypes = new Set(foundations.units.map((u) => u.unitType))
    for (const ut of Object.keys(UNIT_TYPE_LABELS)) {
      expect(seenUnitTypes.has(ut)).toBe(true)
    }

    for (const b of books) {
      const check = validateBookUnitsWithChessJs(b.units)
      expect(check.errors).toEqual([])
      expect(check.valid).toBe(true)
    }
  })

  it('impede domínio apenas por leitura (teto 15%), valida variantes pessoais não destrutivas e critérios específicos', () => {
    const foundations = previewGetBookDetail('book-fundamentos-vivos')
    let lastProg = foundations.summary.progress
    for (const u of foundations.units) {
      lastProg = previewSaveBookCheckpoint({
        bookId: 'book-fundamentos-vivos',
        studyMode: 'interactive_course',
        unitId: u.id,
        positionId: u.positions[0]!.id,
        ply: 2,
        physicalPdfPage: 10,
        printedPage: u.positions[0]!.printedPage,
        markUnitRead: true,
        addedStudySeconds: 30,
      })
    }

    expect(lastProg.readPct).toBe(100)
    expect(lastProg.masteryStatus).toBe('reading')
    expect(lastProg.demonstratedMasteryPct).toBeLessThanOrEqual(15)

    // Variante pessoal separada não altera a linha principal original
    const unit6 = foundations.units.find((u) => u.unitType === 'variation_exploration')!
    const origMainline = [...unit6.positions[0]!.mainlineSan]
    const ann = previewAddBookAnnotation({
      bookId: 'book-fundamentos-vivos',
      unitId: unit6.id,
      positionId: unit6.positions[0]!.id,
      ply: 0,
      annotationLayer: 'personal_variation',
      body: 'Minha análise da Defesa Húngara',
      baseFen: unit6.positions[0]!.originalFen,
      personalVariationInput: '3... Be7 4. d4 d6',
    })
    expect(ann.personalVariationSan).toBe('Be7 d4 d6')
    const afterDetail = previewGetBookDetail('book-fundamentos-vivos')
    expect(
      afterDetail.units.find((u) => u.id === unit6.id)!.positions[0]!.mainlineSan,
    ).toEqual(origMainline)

    // Cálculo sem mover peças (3 meios-lances forçados)
    const blindRes = previewSubmitBookAttempt({
      bookId: 'book-fundamentos-vivos',
      unitId: 'unit-fund-11',
      exerciseId: 'ex-fund-11',
      studyMode: 'training',
      submittedLine: '1. Qe8+ Rxe8 2. Rxe8#',
      hintsUsed: 0,
      elapsedMs: 4200,
    })
    expect(blindRes.passed).toBe(true)

    // Identificação de sacrifício incorreto + refutação
    const sacRes = previewSubmitBookAttempt({
      bookId: 'book-fundamentos-vivos',
      unitId: 'unit-fund-16',
      exerciseId: 'ex-fund-16',
      studyMode: 'training',
      submittedVerdict: 'unsound',
      submittedMove: 'Rxf7',
      hintsUsed: 0,
      elapsedMs: 3500,
    })
    expect(sacRes.passed).toBe(true)

    // Transferência inédita bloqueia uso de dicas
    expect(() =>
      previewSubmitBookAttempt({
        bookId: 'book-fundamentos-vivos',
        unitId: 'unit-fund-20',
        exerciseId: 'ex-fund-20',
        studyMode: 'training',
        submittedMove: 'Rg4',
        hintsUsed: 1,
      }),
    ).toThrow(/não permite uso de dicas/)
  })

  it('registra metadados FEN ausentes sem inventar histórico e bloqueia empacotamento de PDF privado', () => {
    const parsedLine = parseFreeVariationChessJs(
      'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      '1. e4 e5 2. Cf3 Cc6',
    )
    expect(parsedLine.movesSan).toEqual(['e4', 'e5', 'Nf3', 'Nc6'])

    const pref = previewLinkBookPdfAndPage({
      bookId: 'book-finais-torre-essenciais',
      physicalPdfPage: 34,
      printedPageLabel: '28',
      diagramIdentifier: 'Diag. 19',
      diagramFen: '4k3/8/4K3/4P3/8/8/8/8 b - - 0 1',
      castlingExplicitInSource: false,
      enPassantExplicitInSource: false,
      moveCountersExplicitInSource: false,
    })
    expect(pref.linkedPositionId).toBeTruthy()
    const detail = previewGetBookDetail('book-finais-torre-essenciais')
    const addedPos = detail.units[0]!.positions.find((p) => p.id === pref.linkedPositionId)!
    expect(addedPos.validationStatus).toBe('partial_metadata')
    expect(addedPos.missingFenFields.length).toBeGreaterThanOrEqual(3)

    expect(() =>
      previewImportBookPackJson(
        JSON.stringify({
          formatVersion: 'cf-book-pack-v1',
          bookId: 'book-leak-test',
          title: 'Tentativa Inválida',
          containsPrivatePdf: true,
          permissionLevel: 'private_local_only',
        }),
      ),
    ).toThrow(/BLOQUEIO DE CONTEÚDO/)
  })
})
