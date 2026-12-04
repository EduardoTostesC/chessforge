import { Chess, type Square } from 'chess.js'
import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent } from 'react'
import type { Promotion } from '../domain/chess'
import {
  ALL_BOOK_CATEGORIES,
  LEVEL_LABELS,
  parseFreeVariationChessJs,
  PERMISSION_DISPLAY,
  previewAddBookAnnotation,
  previewExportDemoBookPackJson,
  previewGetBookDetail,
  previewImportBookPackJson,
  previewLinkBookPdfAndPage,
  previewListBookReviewQueue,
  previewListBooksShelfOverview,
  previewSaveBookCheckpoint,
  previewSetBookInstalled,
  previewSubmitBookAttempt,
  previewToggleBookFavorite,
  UNIT_TYPE_LABELS,
} from '../domain/interactiveBooksPreview'
import { detectPdfEncryptionMarker } from '../domain/libraryNotation'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  type Analysis,
  type BookDetailView,
  type BookExerciseView,
  type BookPositionView,
  type BookReviewItemView,
  type BooksShelfOverview,
  type BookStudyMode,
  type PrivatePdfView,
  type SubmitBookAttemptResult,
} from '../infrastructure/desktop'
import { Board } from './Board'

type Props = {
  active: boolean
  isMobile: boolean
  engineConfigured: boolean
  onOpenModule: (
    target:
      | 'tactics'
      | 'openings'
      | 'middlegame'
      | 'endgames'
      | 'library'
      | 'coach'
      | 'tournaments'
      | 'catalog'
      | 'analysis',
  ) => void
  onOpenFenInAnalysis: (fen: string) => void
  onOpenPgnInAnalysis: (pgn: string) => void
}

function safeChess(fen: string): Chess {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
  }
}

function formatDuration(sec: number): string {
  if (sec <= 0) return '0 min'
  const mins = Math.floor(sec / 60)
  const hrs = Math.floor(mins / 60)
  if (hrs > 0) return `${hrs}h ${mins % 60}min`
  return `${Math.max(1, mins)} min`
}

function formatRelativeDate(ms: number): string {
  if (!ms || ms <= 0) return 'Nenhuma atividade registrada'
  try {
    return new Date(ms).toLocaleString('pt-BR', {
      day: '2-digit',
      month: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
    })
  } catch {
    return 'Recente'
  }
}

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer)
  let binary = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk))
  }
  return btoa(binary)
}

function base64ToBlobUrl(b64: string): string {
  const binary = atob(b64)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i)
  }
  return URL.createObjectURL(new Blob([bytes], { type: 'application/pdf' }))
}

export function InteractiveBooksView({
  active,
  isMobile,
  engineConfigured,
  onOpenModule,
  onOpenFenInAnalysis,
  onOpenPgnInAnalysis,
}: Props) {
  // Visão: estante vs. livro aberto
  const [shelf, setShelf] = useState<BooksShelfOverview | null>(null)
  const [selectedBookId, setSelectedBookId] = useState<string | null>(null)
  const [bookDetail, setBookDetail] = useState<BookDetailView | null>(null)
  const [globalReviews, setGlobalReviews] = useState<BookReviewItemView[]>([])

  // Filtros da estante
  const [query, setQuery] = useState('')
  const [categoryFilter, setCategoryFilter] = useState('all')
  const [levelFilter, setLevelFilter] = useState('all')
  const [onlyInstalled, setOnlyInstalled] = useState(false)
  const [onlyFavorites, setOnlyFavorites] = useState(false)
  const [sortBy, setSortBy] = useState('default')
  const [showPackManager, setShowPackManager] = useState(false)
  const [packJsonDraft, setPackJsonDraft] = useState('')

  // Estado do Leitor Enxadrístico Interativo & 4 Modos
  const [studyMode, setStudyMode] = useState<BookStudyMode>('interactive_course')
  const [selectedMethodSlug, setSelectedMethodSlug] = useState('guided_companion_reading')
  const [unitIndex, setUnitIndex] = useState(0)
  const [positionIndex, setPositionIndex] = useState(0)
  const [ply, setPly] = useState(0)
  const [activeLineId, setActiveLineId] = useState<'mainline' | string>('mainline')
  const [flipped, setFlipped] = useState(false)
  const [autoPlay, setAutoPlay] = useState(false)
  const [speedMultiplier, setSpeedMultiplier] = useState<'0.5x' | '1x' | '2x'>('1x')

  // Exploração livre NÃO destrutiva
  const [freeExplorationMovesSan, setFreeExplorationMovesSan] = useState<string[]>([])
  const [freeExplorationAnchorPly, setFreeExplorationAnchorPly] = useState<number | null>(null)

  // Camada de anotações e variantes pessoais
  const [personalNoteBody, setPersonalNoteBody] = useState('')
  const [personalVarInput, setPersonalVarInput] = useState('')

  // Avaliação Stockfish MultiPV no leitor
  const [sfAnalysis, setSfAnalysis] = useState<Analysis | null>(null)
  const [sfBusy, setSfBusy] = useState(false)

  // Modo 1 — Leitura acompanhada (PDF pessoal legítimo + painéis adaptativos Android)
  const [privatePdfs, setPrivatePdfs] = useState<PrivatePdfView[]>([])
  const [companionPdfId, setCompanionPdfId] = useState<string>('')
  const [companionPdfUrl, setCompanionPdfUrl] = useState<string | null>(null)
  const [mobileCompanionPane, setMobileCompanionPane] = useState<'pdf' | 'board'>('pdf')
  const [physicalPdfPage, setPhysicalPdfPage] = useState(1)
  const [printedPageInput, setPrintedPageInput] = useState('1')
  const [diagramIdInput, setDiagramIdInput] = useState('')
  const [excerptNoteInput, setExcerptNoteInput] = useState('')
  const [diagramFenInput, setDiagramFenInput] = useState('')
  const [castlingExplicit, setCastlingExplicit] = useState(false)
  const [epExplicit, setEpExplicit] = useState(false)
  const [clocksExplicit, setClocksExplicit] = useState(false)
  const [previewPdfBlobs, setPreviewPdfBlobs] = useState<Record<string, string>>({})

  // Modo 3 — Treinamento & Modo 4 — Revisão
  const [exerciseIndex, setExerciseIndex] = useState(0)
  const [reviewIndex, setReviewIndex] = useState(0)
  const [attemptActive, setAttemptActive] = useState(true)
  const [revealedHintsCount, setRevealedHintsCount] = useState(0)
  const [moveDraft, setMoveDraft] = useState('')
  const [blindLineDraft, setBlindLineDraft] = useState('')
  const [choiceDraft, setChoiceDraft] = useState('')
  const [verdictDraft, setVerdictDraft] = useState('')
  const [targetSquareDraft, setTargetSquareDraft] = useState('')
  const [reasoningDraft, setReasoningDraft] = useState('')
  const [attemptStartedAtMs, setAttemptStartedAtMs] = useState(() => Date.now())
  const [attemptResult, setAttemptResult] = useState<SubmitBookAttemptResult | null>(null)

  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const sessionStartRef = useRef<number>(Date.now())

  const refreshShelf = useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      const filter = {
        query,
        category: categoryFilter,
        level: levelFilter,
        onlyInstalled,
        onlyFavorites,
        sortBy,
      }
      if (desktopAvailable) {
        const [ov, pdfs, revs] = await Promise.all([
          desktop.listBooksShelfOverview(filter),
          desktop.listPrivatePdfs().catch(() => [] as PrivatePdfView[]),
          desktop.listBookReviewQueue(null).catch(() => [] as BookReviewItemView[]),
        ])
        setShelf(ov)
        setPrivatePdfs(pdfs)
        setGlobalReviews(revs)
      } else {
        setShelf(previewListBooksShelfOverview(filter))
        setGlobalReviews(previewListBookReviewQueue(null))
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [query, categoryFilter, levelFilter, onlyInstalled, onlyFavorites, sortBy])

  useEffect(() => {
    if (!active && shelf) return
    void refreshShelf()
  }, [active, refreshShelf])

  useEffect(() => {
    return () => {
      if (companionPdfUrl) URL.revokeObjectURL(companionPdfUrl)
    }
  }, [companionPdfUrl])

  const resetAttemptInputs = useCallback(() => {
    setAttemptActive(true)
    setRevealedHintsCount(0)
    setMoveDraft('')
    setBlindLineDraft('')
    setChoiceDraft('')
    setVerdictDraft('')
    setTargetSquareDraft('')
    setReasoningDraft('')
    setAttemptResult(null)
    setAttemptStartedAtMs(Date.now())
  }, [])

  const openBook = useCallback(
    async (bookId: string, initialMode?: BookStudyMode, resumeExact = false, targetUnitId?: string) => {
      setError(null)
      setNotice(null)
      setAutoPlay(false)
      setSfAnalysis(null)
      setFreeExplorationMovesSan([])
      setFreeExplorationAnchorPly(null)
      resetAttemptInputs()
      try {
        const detail = desktopAvailable
          ? await desktop.getBookDetail(bookId)
          : previewGetBookDetail(bookId)
        setSelectedBookId(bookId)
        setBookDetail(detail)
        sessionStartRef.current = Date.now()

        let nextMode: BookStudyMode = initialMode ?? 'interactive_course'
        let nextUnitIdx = 0
        let nextPosIdx = 0
        let nextPly = 0

        if (targetUnitId) {
          const foundIdx = detail.units.findIndex((u) => u.id === targetUnitId)
          if (foundIdx >= 0) nextUnitIdx = foundIdx
        } else if (resumeExact && detail.summary.progress.lastUnitId) {
          const savedMode = detail.summary.progress.lastMode as BookStudyMode
          if (
            savedMode === 'companion_reading' ||
            savedMode === 'interactive_course' ||
            savedMode === 'training' ||
            savedMode === 'review'
          ) {
            nextMode = savedMode
          }
          const uIdx = detail.units.findIndex((u) => u.id === detail.summary.progress.lastUnitId)
          if (uIdx >= 0) {
            nextUnitIdx = uIdx
            const pIdx = detail.units[uIdx]!.positions.findIndex(
              (p) => p.id === detail.summary.progress.lastPositionId,
            )
            if (pIdx >= 0) nextPosIdx = pIdx
          }
          nextPly = Math.max(0, detail.summary.progress.lastPly)
          setPhysicalPdfPage(Math.max(1, detail.summary.progress.lastPhysicalPdfPage))
          if (detail.summary.progress.lastPrintedPage) {
            setPrintedPageInput(detail.summary.progress.lastPrintedPage)
          }
        }

        const firstUnit = detail.units[nextUnitIdx]
        const firstPos = firstUnit?.positions[nextPosIdx]
        setStudyMode(nextMode)
        setUnitIndex(nextUnitIdx)
        setPositionIndex(nextPosIdx)
        setPly(nextPly)
        setActiveLineId('mainline')
        setFlipped(firstPos?.boardOrientation === 'black')
        setExerciseIndex(0)
        setReviewIndex(0)

        if (detail.summary.linkedPrivatePdfId) {
          setCompanionPdfId(detail.summary.linkedPrivatePdfId)
        }
      } catch (err) {
        setError(describeError(err))
      }
    },
    [resetAttemptInputs],
  )

  const currentUnit = bookDetail?.units[unitIndex] ?? null
  const currentReviewItem = bookDetail?.reviewQueue[reviewIndex] ?? globalReviews[reviewIndex] ?? null

  const currentPosition: BookPositionView | null = useMemo(() => {
    if (studyMode === 'review' && currentReviewItem) {
      return currentReviewItem.position
    }
    if (!currentUnit) return null
    return currentUnit.positions[positionIndex] ?? currentUnit.positions[0] ?? null
  }, [studyMode, currentReviewItem, currentUnit, positionIndex])

  const currentExercise: BookExerciseView | null = useMemo(() => {
    if (studyMode === 'review' && currentReviewItem) {
      return currentReviewItem.exercise
    }
    if (!currentUnit) return null
    return currentUnit.exercises[exerciseIndex] ?? currentUnit.exercises[0] ?? null
  }, [studyMode, currentReviewItem, currentUnit, exerciseIndex])

  // Linha ativa (principal, variante oficial ou variante pessoal salva)
  const personalVariationsForPosition = useMemo(
    () =>
      (bookDetail?.annotations ?? []).filter(
        (a) =>
          a.annotationLayer === 'personal_variation' &&
          (!currentPosition || a.positionId === currentPosition.id || a.positionId === ''),
      ),
    [bookDetail, currentPosition],
  )

  const activeMovesSan = useMemo(() => {
    if (!currentPosition) return []
    if (activeLineId === 'mainline') return currentPosition.mainlineSan
    const officialVar = currentPosition.variations.find((v) => v.id === activeLineId)
    if (officialVar) {
      return [
        ...currentPosition.mainlineSan.slice(0, Math.max(0, officialVar.anchorPly)),
        ...officialVar.movesSan,
      ]
    }
    const personalVar = personalVariationsForPosition.find((pv) => pv.id === activeLineId)
    if (personalVar && personalVar.personalVariationSan) {
      return personalVar.personalVariationSan.split(/\s+/).filter(Boolean)
    }
    return currentPosition.mainlineSan
  }, [currentPosition, activeLineId, personalVariationsForPosition])

  // Em Modo 3 (Treinamento) ou Modo 4 (Revisão), durante tentativa avaliativa ativa, mantém na posição inicial!
  const isEvaluativeAttemptRunning =
    (studyMode === 'training' || studyMode === 'review') && attemptActive && !attemptResult

  const isBlindCalculationMode =
    isEvaluativeAttemptRunning &&
    (currentExercise?.activityType === 'blind_calculation' ||
      currentUnit?.unitType === 'blind_calculation' ||
      selectedMethodSlug === 'deliberate_calculation_protocol')

  // Constrói o objeto Chess da posição exibida (incluindo exploração livre não destrutiva)
  const displayedChess = useMemo(() => {
    if (!currentPosition) return new Chess()
    const board = safeChess(currentPosition.originalFen)
    if (isEvaluativeAttemptRunning) {
      return board
    }
    const anchor =
      freeExplorationAnchorPly !== null
        ? Math.min(freeExplorationAnchorPly, activeMovesSan.length)
        : Math.min(ply, activeMovesSan.length)
    for (let i = 0; i < anchor; i++) {
      try {
        board.move(activeMovesSan[i]!)
      } catch {
        break
      }
    }
    if (freeExplorationAnchorPly !== null) {
      for (const expSan of freeExplorationMovesSan) {
        try {
          board.move(expSan)
        } catch {
          break
        }
      }
    }
    return board
  }, [
    currentPosition,
    isEvaluativeAttemptRunning,
    freeExplorationAnchorPly,
    freeExplorationMovesSan,
    ply,
    activeMovesSan,
  ])

  const displayedFen = displayedChess.fen({ forceEnpassantSquare: true })
  const sideToPlayLabel =
    displayedChess.turn() === 'w' ? 'Brancas jogam' : 'Pretas jogam'

  const synthesizedPgn = useMemo(() => {
    if (!currentPosition) return ''
    const headerFen = `[SetUp "1"]\n[FEN "${currentPosition.originalFen}"]\n\n`
    const movesFormatted = activeMovesSan
      .map((san, idx) => (idx % 2 === 0 ? `${Math.floor(idx / 2) + 1}. ${san}` : san))
      .join(' ')
    return `${headerFen}${movesFormatted || '*'}`
  }, [currentPosition, activeMovesSan])

  // Reprodução automática com controle de velocidade
  useEffect(() => {
    if (!autoPlay || isEvaluativeAttemptRunning) return
    if (ply >= activeMovesSan.length) {
      setAutoPlay(false)
      return
    }
    const intervalMs =
      speedMultiplier === '0.5x' ? 1800 : speedMultiplier === '2x' ? 500 : 1000
    const timer = window.setInterval(() => {
      setPly((prev) => {
        if (prev >= activeMovesSan.length) {
          setAutoPlay(false)
          return prev
        }
        return prev + 1
      })
    }, intervalMs)
    return () => window.clearInterval(timer)
  }, [autoPlay, isEvaluativeAttemptRunning, ply, activeMovesSan.length, speedMultiplier])

  // Salvar checkpoint e leitura
  async function persistCheckpoint(markRead = false, nextUnitId?: string, nextPosId?: string, nextPlyVal?: number) {
    if (!bookDetail) return
    const elapsedSec = Math.max(
      1,
      Math.min(600, Math.round((Date.now() - sessionStartRef.current) / 1000)),
    )
    sessionStartRef.current = Date.now()
    const req = {
      bookId: bookDetail.summary.id,
      studyMode,
      unitId: nextUnitId ?? currentUnit?.id ?? '',
      positionId: nextPosId ?? currentPosition?.id ?? '',
      ply: nextPlyVal ?? ply,
      physicalPdfPage,
      printedPage: printedPageInput || currentPosition?.printedPage || '1',
      markUnitRead: markRead,
      addedStudySeconds: elapsedSec,
    }
    try {
      const updatedProg = desktopAvailable
        ? await desktop.saveBookCheckpoint(req)
        : previewSaveBookCheckpoint(req)
      setBookDetail((prev) =>
        prev
          ? {
              ...prev,
              summary: { ...prev.summary, progress: updatedProg },
              units: prev.units.map((u) =>
                markRead && u.id === req.unitId ? { ...u, isRead: true } : u,
              ),
            }
          : prev,
      )
      if (markRead) {
        setNotice(
          `Leitura da unidade registrada (${updatedProg.readPct}% lido · Domínio prático permanece separado em ${updatedProg.demonstratedMasteryPct}%).`,
        )
      }
      await refreshShelf()
    } catch (err) {
      setError(describeError(err))
    }
  }

  // Manipulação de lance no tabuleiro (exploração livre nos modos 1/2; resposta avaliativa nos modos 3/4)
  function handleBoardMove(from: Square, to: Square, promotion?: Promotion) {
    if (isBlindCalculationMode) return
    const uci = `${from}${to}${promotion ?? ''}`

    if (isEvaluativeAttemptRunning && currentExercise) {
      setMoveDraft(uci)
      if (currentExercise.evaluationCriteria.mode === 'pattern_square_and_move') {
        setTargetSquareDraft(to)
      }
      const needsExtraSelection =
        currentExercise.evaluationCriteria.mode === 'plan_and_move' ||
        currentExercise.evaluationCriteria.mode === 'threat_and_defense' ||
        currentExercise.evaluationCriteria.mode === 'verdict_and_move' ||
        currentExercise.evaluationCriteria.mode === 'unsound_verdict_and_refutation'

      if (needsExtraSelection && !choiceDraft && !verdictDraft) {
        setNotice(
          `Lance ${uci} selecionado. Marque também a opção conceitual/veredito correspondente e clique em 'Submeter resposta'.`,
        )
        return
      }
      void handleSubmitAttempt(uci)
      return
    }

    // Exploração livre não destrutiva!
    const clone = safeChess(displayedFen)
    const mv = clone.move({ from, to, promotion })
    if (!mv) return
    setAutoPlay(false)
    if (freeExplorationAnchorPly === null) {
      setFreeExplorationAnchorPly(Math.min(ply, activeMovesSan.length))
      setFreeExplorationMovesSan([mv.san])
    } else {
      setFreeExplorationMovesSan((prev) => [...prev, mv.san])
    }
  }

  function handleResetPosition() {
    setAutoPlay(false)
    setPly(0)
    setActiveLineId('mainline')
    setFreeExplorationAnchorPly(null)
    setFreeExplorationMovesSan([])
    setSfAnalysis(null)
    resetAttemptInputs()
  }

  async function handleSavePersonalAnnotation(layer: 'personal_note' | 'personal_variation') {
    if (!bookDetail || !currentPosition) return
    setError(null)
    try {
      const varSource =
        layer === 'personal_variation'
          ? personalVarInput.trim() || freeExplorationMovesSan.join(' ')
          : ''
      const baseFenForVar = (() => {
        if (freeExplorationAnchorPly !== null && freeExplorationMovesSan.length > 0 && !personalVarInput.trim()) {
          const b = safeChess(currentPosition.originalFen)
          for (let i = 0; i < freeExplorationAnchorPly; i++) {
            b.move(activeMovesSan[i]!)
          }
          return b.fen()
        }
        return currentPosition.originalFen
      })()

      const created = desktopAvailable
        ? await desktop.addBookAnnotation({
            bookId: bookDetail.summary.id,
            unitId: currentUnit?.id ?? '',
            positionId: currentPosition.id,
            ply,
            annotationLayer: layer,
            body: personalNoteBody,
            baseFen: baseFenForVar,
            personalVariationInput: varSource,
            physicalPdfPage,
            printedPage: currentPosition.printedPage,
          })
        : previewAddBookAnnotation({
            bookId: bookDetail.summary.id,
            unitId: currentUnit?.id ?? '',
            positionId: currentPosition.id,
            ply,
            annotationLayer: layer,
            body: personalNoteBody,
            baseFen: baseFenForVar,
            personalVariationInput: varSource,
            physicalPdfPage,
            printedPage: currentPosition.printedPage,
          })

      setBookDetail((prev) =>
        prev ? { ...prev, annotations: [...prev.annotations, created] } : prev,
      )
      setPersonalNoteBody('')
      setPersonalVarInput('')
      setNotice(
        layer === 'personal_variation'
          ? 'Variante pessoal salva separadamente sem alterar a linha principal!'
          : 'Anotação pessoal gravada com sucesso.',
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleRunStockfishMultiPv() {
    if (isEvaluativeAttemptRunning) return
    if (!desktopAvailable || !engineConfigured) {
      setNotice(
        'Configure o executável local do Stockfish em Configurações para análise MultiPV ao vivo (a camada computacional permanece isolada das notas editoriais).',
      )
      return
    }
    setSfBusy(true)
    setError(null)
    try {
      const res = await desktop.analyze(displayedFen, {
        depth: 15,
        timeMs: 1500,
        multiPv: 3,
        threads: 2,
        hashMb: 64,
      })
      setSfAnalysis(res)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setSfBusy(false)
    }
  }

  async function handleSubmitAttempt(overrideMoveUci?: string) {
    if (!bookDetail || !currentExercise) return
    const targetUnitId =
      studyMode === 'review' && currentReviewItem
        ? currentReviewItem.unitId
        : (currentUnit?.id ?? currentExercise.unitId)
    const targetBookId =
      studyMode === 'review' && currentReviewItem
        ? currentReviewItem.bookId
        : bookDetail.summary.id

    setError(null)
    try {
      const req = {
        bookId: targetBookId,
        unitId: targetUnitId,
        exerciseId: currentExercise.id,
        studyMode,
        submittedMove: overrideMoveUci ?? moveDraft,
        submittedLine: blindLineDraft,
        submittedChoice: choiceDraft,
        submittedVerdict: verdictDraft || choiceDraft,
        submittedTargetSquare: targetSquareDraft,
        submittedReasoning: reasoningDraft,
        hintsUsed: revealedHintsCount,
        elapsedMs: Math.max(250, Date.now() - attemptStartedAtMs),
      }
      const res = desktopAvailable
        ? await desktop.submitBookAttempt(req)
        : previewSubmitBookAttempt(req)

      setAttemptResult(res)
      setAttemptActive(false)
      setBookDetail((prev) =>
        prev && prev.summary.id === targetBookId
          ? { ...prev, summary: { ...prev.summary, progress: res.updatedProgress } }
          : prev,
      )
      await refreshShelf()
    } catch (err) {
      setError(describeError(err))
    }
  }

  // Modo 1: abrir ou importar PDF pessoal legítimo sem contorno de DRM
  async function handleCompanionPdfUpload(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file || !bookDetail) return
    setError(null)
    try {
      const buf = await file.arrayBuffer()
      const bytes = new Uint8Array(buf)
      const drmCheck = detectPdfEncryptionMarker(bytes)
      if (!drmCheck.validHeader) {
        setError('Selecione um arquivo PDF autêntico (%PDF-).')
        return
      }
      if (drmCheck.hasDrmOrEncryption) {
        setError(
          'PDF protegido por senha ou DRM (/Encrypt detectado). O ChessForge não contorna DRM nem restrições de acesso.',
        )
        return
      }
      const b64 = arrayBufferToBase64(buf)
      if (desktopAvailable) {
        const imported = await desktop.importPrivatePdf({
          title: file.name.replace(/\.pdf$/i, ''),
          fileName: file.name,
          contentBase64: b64,
        })
        setPrivatePdfs((prev) => [imported, ...prev.filter((p) => p.id !== imported.id)])
        setCompanionPdfId(imported.id)
        if (companionPdfUrl) URL.revokeObjectURL(companionPdfUrl)
        setCompanionPdfUrl(base64ToBlobUrl(b64))
      } else {
        const localId = `pdf-book-preview-${Date.now()}`
        const view: PrivatePdfView = {
          id: localId,
          title: file.name.replace(/\.pdf$/i, ''),
          authorLabel: '',
          edition: '',
          fileName: file.name,
          localStoragePath: '(local privado)',
          sha256: 'preview',
          sizeBytes: bytes.length,
          pageCount: 1,
          isPrivate: true,
          distributionPermission: 'private_local_only',
          currentPage: 1,
          bookmarks: [],
          personalNotes: '',
          links: [],
          importedAtMs: Date.now(),
        }
        setPreviewPdfBlobs((prev) => ({ ...prev, [localId]: b64 }))
        setPrivatePdfs((prev) => [view, ...prev])
        setCompanionPdfId(localId)
        if (companionPdfUrl) URL.revokeObjectURL(companionPdfUrl)
        setCompanionPdfUrl(base64ToBlobUrl(b64))
      }
      setNotice('PDF pessoal carregado localmente para Leitura Acompanhada (100% offline e privado).')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleSelectExistingCompanionPdf(pdfId: string) {
    setCompanionPdfId(pdfId)
    if (!pdfId) {
      if (companionPdfUrl) URL.revokeObjectURL(companionPdfUrl)
      setCompanionPdfUrl(null)
      return
    }
    try {
      const b64 = desktopAvailable
        ? await desktop.readPrivatePdfBase64(pdfId)
        : previewPdfBlobs[pdfId]
      if (companionPdfUrl) URL.revokeObjectURL(companionPdfUrl)
      setCompanionPdfUrl(b64 ? base64ToBlobUrl(b64) : null)
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleSaveCompanionPageReference() {
    if (!bookDetail) return
    setError(null)
    try {
      const req = {
        bookId: bookDetail.summary.id,
        privatePdfId: companionPdfId || null,
        physicalPdfPage,
        printedPageLabel: printedPageInput,
        sectionId: currentUnit?.sectionId ?? null,
        diagramIdentifier: diagramIdInput,
        excerptReferenceNote: excerptNoteInput,
        diagramFen: diagramFenInput,
        diagramUnitId: currentUnit?.id ?? '',
        diagramTitle: diagramIdInput || `Diagrama p. ${printedPageInput}`,
        knownMoveHistoryUci: '',
        castlingExplicitInSource: castlingExplicit,
        enPassantExplicitInSource: epExplicit,
        moveCountersExplicitInSource: clocksExplicit,
      }
      if (desktopAvailable) {
        await desktop.linkBookPdfAndPage(req)
        const refreshed = await desktop.getBookDetail(bookDetail.summary.id)
        setBookDetail(refreshed)
      } else {
        previewLinkBookPdfAndPage(req)
        setBookDetail(previewGetBookDetail(bookDetail.summary.id))
      }
      setDiagramIdInput('')
      setExcerptNoteInput('')
      setDiagramFenInput('')
      setNotice(
        'Referência de página e diagrama associados ao livro sem inventar metadados FEN ausentes.',
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  // Gerenciamento de pacotes cf-book-pack-v1
  async function handleToggleFavorite(bookId: string) {
    try {
      if (desktopAvailable) await desktop.toggleBookFavorite(bookId)
      else previewToggleBookFavorite(bookId)
      await refreshShelf()
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleToggleInstalled(bookId: string, nextInstalled: boolean) {
    try {
      if (desktopAvailable) await desktop.setBookInstalled(bookId, nextInstalled)
      else previewSetBookInstalled(bookId, nextInstalled)
      setNotice(
        nextInstalled
          ? 'Livro instalado para estudo offline completo (Windows & Android).'
          : 'Pacote desinstalado preservando integralmente seu progresso, notas e revisões FSRS-5.',
      )
      await refreshShelf()
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleLoadDemoPackIntoEditor() {
    try {
      const json = desktopAvailable
        ? await desktop.exportDemoBookPackJson('book-preparacao-competitiva-pack')
        : previewExportDemoBookPackJson()
      setPackJsonDraft(json)
      setNotice('Pacote demonstrativo original cf-book-pack-v1 carregado no editor.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleImportBookPack() {
    if (!packJsonDraft.trim()) return
    setError(null)
    try {
      const job = desktopAvailable
        ? await desktop.importBookPackJson(packJsonDraft)
        : previewImportBookPackJson(packJsonDraft)
      setNotice(
        `Pacote '${job.sourceLabel}' validado via motor de regras e instalado (status: ${job.status}).`,
      )
      await refreshShelf()
    } catch (err) {
      setError(describeError(err))
      await refreshShelf()
    }
  }

  const activeMoveComment = useMemo(() => {
    if (!currentPosition || ply <= 0) return null
    return currentPosition.moveComments.find((mc) => mc.ply === ply) ?? null
  }, [currentPosition, ply])

  const boardPedagogicalArrows = useMemo(() => {
    if (!currentPosition || isEvaluativeAttemptRunning) return []
    return currentPosition.arrows
      .filter((a) => /^[a-h][1-8]$/i.test(a.from) && /^[a-h][1-8]$/i.test(a.to))
      .map((a) => ({ from: a.from as Square, to: a.to as Square }))
  }, [currentPosition, isEvaluativeAttemptRunning])

  const boardHighlights = useMemo(() => {
    if (!currentPosition || isEvaluativeAttemptRunning) return []
    return currentPosition.highlights.filter((sq) => /^[a-h][1-8]$/i.test(sq)) as Square[]
  }, [currentPosition, isEvaluativeAttemptRunning])

  // ==========================================================================
  // RENDERIZAÇÃO: VISÃO ESTANTE DE LIVROS
  // ==========================================================================
  if (!selectedBookId || !bookDetail) {
    return (
      <section className="edu-hub books-view" aria-label="ChessForge Interactive Books">
        {error && (
          <div className="status error" role="alert">
            <span>{error}</span>
          </div>
        )}
        {notice && (
          <div className="status ok" role="status">
            <span>{notice}</span>
          </div>
        )}

        {/* Cabeçalho e barra de ações */}
        <div className="edu-card">
          <div className="books-header-bar">
            <div>
              <h2>Estante de Livros Interativos</h2>
              <p className="muted">
                Leitura acompanhada lado a lado, cursos interativos, treinamento deliberado e
                revisão espaçada FSRS-5 com paridade integral entre Windows e Android.
              </p>
            </div>
            <div className="oa-ex-controls">
              <button
                type="button"
                className="control subtle"
                onClick={() => setShowPackManager((s) => !s)}
              >
                {showPackManager
                  ? 'Fechar Gerenciador de Pacotes'
                  : 'Instalar / Exportar Pacote (cf-book-pack-v1)'}
              </button>
              {shelf && shelf.books.some((b) => b.isInstalled) && (
                <button
                  type="button"
                  className="control accent"
                  onClick={() => {
                    const firstInstalled = shelf.books.find((b) => b.isInstalled)
                    if (firstInstalled) void openBook(firstInstalled.id, 'review')
                  }}
                >
                  Fila de Revisão ({shelf.dueReviewsTotal} pendente
                  {shelf.dueReviewsTotal === 1 ? '' : 's'})
                </button>
              )}
            </div>
          </div>

          {/* Filtros completos */}
          <div className="oa-form-row" style={{ marginTop: '0.75rem' }}>
            <label>
              Pesquisar livro, autor ou código bibliográfico
              <input
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Ex.: Capablanca, Finais de Torre, Carlsbad, CF-BOOK…"
              />
            </label>
            <label>
              Categoria
              <select
                value={categoryFilter}
                onChange={(e) => setCategoryFilter(e.target.value)}
                aria-label="Filtrar por categoria"
              >
                <option value="all">Todas as 11 categorias</option>
                {ALL_BOOK_CATEGORIES.map((cat) => (
                  <option key={cat} value={cat}>
                    {cat}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Nível recomendado
              <select
                value={levelFilter}
                onChange={(e) => setLevelFilter(e.target.value)}
                aria-label="Filtrar por nível recomendado"
              >
                <option value="all">Todos os níveis</option>
                <option value="basic">Básico</option>
                <option value="intermediate">Intermediário</option>
                <option value="advanced">Avançado</option>
                <option value="competitive">Competitivo</option>
                <option value="specialist">Especialista</option>
              </select>
            </label>
            <label>
              Organizar por
              <select
                value={sortBy}
                onChange={(e) => setSortBy(e.target.value)}
                aria-label="Organizar livros por"
              >
                <option value="default">Ordem curricular</option>
                <option value="recent">Última atividade</option>
                <option value="title">Título (A–Z)</option>
                <option value="mastery">Domínio demonstrado</option>
                <option value="due_reviews">Revisões pendentes</option>
                <option value="category">Categoria</option>
              </select>
            </label>
          </div>

          <div className="oa-ex-controls" style={{ marginTop: '0.5rem' }}>
            <label className="oa-checkbox-inline">
              <input
                type="checkbox"
                checked={onlyInstalled}
                onChange={(e) => setOnlyInstalled(e.target.checked)}
              />
              Somente instalados offline
            </label>
            <label className="oa-checkbox-inline">
              <input
                type="checkbox"
                checked={onlyFavorites}
                onChange={(e) => setOnlyFavorites(e.target.checked)}
              />
              Somente favoritos
            </label>
          </div>
        </div>

        {/* Gerenciador de Pacotes Portáveis cf-book-pack-v1 */}
        {showPackManager && (
          <div className="edu-card">
            <h3>Pacotes Literários Portáveis (`cf-book-pack-v1`) — Windows ↔ Android</h3>
            <p className="muted">
              O processamento pesado de documentos ocorre no ambiente de desenvolvimento/Windows e
              gera pacotes leves validados com SHA-256 utilizáveis offline no Android sem
              reprocessar documentos. PDFs pessoais privados são bloqueados contra empacotamento
              público.
            </p>
            <div className="oa-ex-controls" style={{ marginTop: '0.5rem' }}>
              <button
                type="button"
                className="control subtle"
                onClick={() => void handleLoadDemoPackIntoEditor()}
              >
                Carregar Pacote Demonstrativo Original
              </button>
              <button
                type="button"
                className="control subtle"
                disabled={!packJsonDraft.trim()}
                onClick={() =>
                  void exportTextDocument(
                    'cf-book-pack-demo.json',
                    packJsonDraft,
                    'application/json',
                  )
                }
              >
                Exportar JSON
              </button>
              <button
                type="button"
                className="control accent"
                disabled={!packJsonDraft.trim()}
                onClick={() => void handleImportBookPack()}
              >
                Validar e Instalar Pacote JSON
              </button>
            </div>
            <label className="oa-notes-label">
              Conteúdo JSON do pacote (`cf-book-pack-v1`)
              <textarea
                rows={4}
                value={packJsonDraft}
                onChange={(e) => setPackJsonDraft(e.target.value)}
                placeholder='{"formatVersion": "cf-book-pack-v1", ...}'
              />
            </label>

            {shelf && shelf.importJobs.length > 0 && (
              <div style={{ marginTop: '0.6rem' }}>
                <strong>Histórico recente de importação e auditoria:</strong>
                <ul>
                  {shelf.importJobs.slice(0, 4).map((j) => (
                    <li key={j.id}>
                      <strong>{j.sourceLabel}</strong> — status: <code>{j.status}</code>
                      {j.blockerReason ? ` (${j.blockerReason})` : ''}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}

        {/* Recomendações Integradas às Partidas do Usuário e Academias */}
        {shelf && shelf.playerRecommendations.length > 0 && (
          <div className="edu-card">
            <h3>Recomendações Integradas ao Seu Jogo e às Academias</h3>
            <div className="oa-grid" style={{ marginTop: '0.5rem' }}>
              {shelf.playerRecommendations.map((rec, idx) => (
                <div key={`${rec.bookId}-${idx}`} className="oa-level-card">
                  <div className="oa-card-meta">
                    <span className="tag-chip">{rec.category}</span> · Prioridade {rec.priorityScore}
                  </div>
                  <strong>{rec.bookTitle}</strong>
                  <p className="muted" style={{ fontSize: '0.84rem', margin: '0.3rem 0' }}>
                    {rec.diagnosticSummary}
                  </p>
                  <div className="oa-ex-controls">
                    <button
                      type="button"
                      className="control accent"
                      onClick={() =>
                        void openBook(rec.bookId, 'interactive_course', false, rec.unitId)
                      }
                    >
                      Estudar unidade recomendada
                    </button>
                    <button
                      type="button"
                      className="control subtle"
                      onClick={() =>
                        onOpenModule(
                          rec.targetAcademy as
                            | 'tactics'
                            | 'openings'
                            | 'middlegame'
                            | 'endgames'
                            | 'library'
                            | 'coach'
                            | 'tournaments',
                        )
                      }
                    >
                      Ir para Academia ({rec.targetAcademy})
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Grade de Livros da Estante */}
        {loading && !shelf ? (
          <p className="muted">Carregando acervo de livros interativos…</p>
        ) : (
          <div className="oa-grid">
            {shelf?.books.map((book) => (
              <article key={book.id} className="edu-card oa-card books-card">
                <div className="oa-card-meta">
                  <span className="tag-chip">{book.category}</span>{' '}
                  <span className="tag-chip">
                    {LEVEL_LABELS[book.recommendedLevel] ?? book.recommendedLevel}
                  </span>{' '}
                  <span className="tag-chip">{book.language}</span>
                </div>

                <h3>{book.title}</h3>
                <p className="muted" style={{ fontSize: '0.84rem', margin: '0.15rem 0' }}>
                  <strong>Autor:</strong> {book.authorName} · <strong>Edição:</strong>{' '}
                  {book.editionLabel}
                </p>
                <p className="oa-card-summary">{book.description}</p>

                <div className="books-meta-list">
                  <div>
                    <strong>Identificação bibliográfica:</strong> {book.bibliographicId}
                  </div>
                  <div>
                    <strong>Procedência:</strong> {book.originLabel}
                  </div>
                  <div>
                    <strong>Permissão de utilização:</strong>{' '}
                    {PERMISSION_DISPLAY[book.permission.permissionLevel] ??
                      book.permission.permissionLevel}
                  </div>
                </div>

                {/* Indicadores separados de progresso (Leitura vs. Atividades vs. Domínio vs. Retenção) */}
                <div className="books-metrics-grid">
                  <div>
                    <small>Leitura</small>
                    <strong>{book.progress.readPct}%</strong>
                  </div>
                  <div>
                    <small>Atividades</small>
                    <strong>{book.progress.activitiesCompletedPct}%</strong>
                  </div>
                  <div>
                    <small>Domínio real</small>
                    <strong>{book.progress.demonstratedMasteryPct}%</strong>
                  </div>
                  <div>
                    <small>Tempo</small>
                    <strong>{formatDuration(book.progress.totalStudyTimeSec)}</strong>
                  </div>
                  <div>
                    <small>Exercícios</small>
                    <strong>
                      {book.progress.exercisesCompleted}/{book.progress.exercisesTotal}
                    </strong>
                  </div>
                  <div>
                    <small>Revisões</small>
                    <strong>{book.progress.dueReviewsCount}</strong>
                  </div>
                </div>

                <div className="oa-card-meta" style={{ marginTop: '0.35rem' }}>
                  Última atividade: {formatRelativeDate(book.progress.lastActivityAtMs)}
                </div>

                <div className="oa-ex-controls" style={{ marginTop: '0.55rem' }}>
                  {book.isInstalled ? (
                    <>
                      <button
                        type="button"
                        className="control accent"
                        onClick={() => void openBook(book.id, 'interactive_course', false)}
                      >
                        Abrir Livro Interativo
                      </button>
                      {book.progress.lastUnitId && (
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => void openBook(book.id, undefined, true)}
                        >
                          Retomar onde parei
                        </button>
                      )}
                      {!book.isBuiltin || book.id !== 'book-fundamentos-vivos' ? (
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => void handleToggleInstalled(book.id, false)}
                        >
                          Desinstalar
                        </button>
                      ) : null}
                    </>
                  ) : (
                    <button
                      type="button"
                      className="control accent"
                      onClick={() => void handleToggleInstalled(book.id, true)}
                    >
                      Instalar livro offline
                    </button>
                  )}
                  <button
                    type="button"
                    className="control subtle"
                    aria-label={
                      book.isFavorite
                        ? `Remover ${book.title} dos favoritos`
                        : `Favoritar ${book.title}`
                    }
                    onClick={() => void handleToggleFavorite(book.id)}
                  >
                    {book.isFavorite ? '★ Favorito' : '☆ Favoritar'}
                  </button>
                </div>
              </article>
            ))}
          </div>
        )}
      </section>
    )
  }

  // ==========================================================================
  // RENDERIZAÇÃO: ESTÚDIO DO LIVRO ABERTO (4 MODOS + LEITOR INTERATIVO)
  // ==========================================================================
  const prog = bookDetail.summary.progress

  return (
    <section className="edu-hub books-view" aria-label={`Livro Interativo: ${bookDetail.summary.title}`}>
      {error && (
        <div className="status error" role="alert">
          <span>{error}</span>
        </div>
      )}
      {notice && (
        <div className="status ok" role="status">
          <span>{notice}</span>
        </div>
      )}

      {/* Cabeçalho do Livro Aberto + Métricas Desacopladas */}
      <div className="edu-card">
        <div className="books-header-bar">
          <div>
            <div className="oa-card-meta">
              {bookDetail.summary.category} · {bookDetail.summary.bibliographicId} ·{' '}
              {PERMISSION_DISPLAY[bookDetail.summary.permission.permissionLevel] ??
                bookDetail.summary.permission.permissionLevel}
            </div>
            <h2>{bookDetail.summary.title}</h2>
            <p className="muted" style={{ fontSize: '0.85rem' }}>
              {bookDetail.summary.authorName} — {bookDetail.summary.editionLabel}
            </p>
          </div>
          <div className="oa-ex-controls">
            <button
              type="button"
              className="control subtle"
              onClick={() => {
                setAutoPlay(false)
                setSelectedBookId(null)
                setBookDetail(null)
                void refreshShelf()
              }}
            >
              ← Voltar à aba Livros
            </button>
            {prog.lastUnitId && (
              <button
                type="button"
                className="control subtle"
                onClick={() => void openBook(bookDetail.summary.id, undefined, true)}
              >
                Retomar última posição ({prog.lastUnitId} · lance {prog.lastPly})
              </button>
            )}
          </div>
        </div>

        {/* Painel de aprendizagem: Leitura != Domínio */}
        <div className="books-metrics-grid" style={{ marginTop: '0.6rem' }}>
          <div>
            <small>Leitura</small>
            <strong>{prog.readPct}%</strong>
          </div>
          <div>
            <small>Atividades</small>
            <strong>{prog.activitiesCompletedPct}%</strong>
          </div>
          <div>
            <small>Domínio demonstrado</small>
            <strong>
              {prog.demonstratedMasteryPct}% ({prog.masteryStatus})
            </strong>
          </div>
          <div>
            <small>Retenção FSRS-5</small>
            <strong>{prog.retentionPct}%</strong>
          </div>
          <div>
            <small>Precisão</small>
            <strong>{prog.accuracyPct}%</strong>
          </div>
          <div>
            <small>Tentativas / Dicas</small>
            <strong>
              {prog.attemptsCount} / {prog.hintsUsedCount}
            </strong>
          </div>
        </div>

        {prog.blockingMasteryReasons.length > 0 && (
          <div className="oa-uncertainty-note" style={{ marginTop: '0.5rem' }}>
            <strong>Política de Domínio Real (ler páginas não concede domínio):</strong>{' '}
            {prog.blockingMasteryReasons[0]}
            {prog.masteredConcepts.length > 0 && (
              <span> · Dominados: {prog.masteredConcepts.join(', ')}</span>
            )}
            {prog.deficientConcepts.length > 0 && (
              <span> · Em reforço: {prog.deficientConcepts.join(', ')}</span>
            )}
          </div>
        )}

        {/* Abas das 4 Modalidades Independentes */}
        <div className="edu-subtabs" role="tablist" aria-label="Modos de estudo do livro" style={{ marginTop: '0.65rem' }}>
          <button
            type="button"
            role="tab"
            aria-selected={studyMode === 'companion_reading'}
            className={studyMode === 'companion_reading' ? 'control accent' : 'control subtle'}
            onClick={() => {
              setAutoPlay(false)
              setStudyMode('companion_reading')
            }}
          >
            Modo 1 — Leitura acompanhada
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={studyMode === 'interactive_course'}
            className={studyMode === 'interactive_course' ? 'control accent' : 'control subtle'}
            onClick={() => {
              setAutoPlay(false)
              setStudyMode('interactive_course')
            }}
          >
            Modo 2 — Curso interativo
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={studyMode === 'training'}
            className={studyMode === 'training' ? 'control accent' : 'control subtle'}
            onClick={() => {
              setAutoPlay(false)
              resetAttemptInputs()
              setStudyMode('training')
            }}
          >
            Modo 3 — Treinamento
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={studyMode === 'review'}
            className={studyMode === 'review' ? 'control accent' : 'control subtle'}
            onClick={() => {
              setAutoPlay(false)
              resetAttemptInputs()
              setStudyMode('review')
            }}
          >
            Modo 4 — Revisão ({bookDetail.reviewQueue.length})
          </button>
        </div>
      </div>

      {/* Seletor de Unidade (Modos 1, 2 e 3) */}
      {studyMode !== 'review' && currentUnit && (
        <div className="edu-card">
          <div className="books-unit-nav">
            <button
              type="button"
              className="control subtle"
              disabled={unitIndex <= 0}
              onClick={() => {
                const next = Math.max(0, unitIndex - 1)
                setUnitIndex(next)
                setPositionIndex(0)
                setPly(0)
                setFreeExplorationAnchorPly(null)
                setFreeExplorationMovesSan([])
                resetAttemptInputs()
              }}
            >
              ← Unidade anterior
            </button>
            <select
              aria-label="Selecionar unidade de aprendizagem"
              value={unitIndex}
              onChange={(e) => {
                const idx = Number(e.target.value)
                setUnitIndex(idx)
                setPositionIndex(0)
                setPly(0)
                setFreeExplorationAnchorPly(null)
                setFreeExplorationMovesSan([])
                resetAttemptInputs()
              }}
            >
              {bookDetail.units.map((u, idx) => (
                <option key={u.id} value={idx}>
                  {u.unitCode} — {u.title} [{UNIT_TYPE_LABELS[u.unitType] ?? u.unitType}]
                  {u.isCompleted ? ' ✓' : u.isRead ? ' (lida)' : ''}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="control subtle"
              disabled={unitIndex >= bookDetail.units.length - 1}
              onClick={() => {
                const next = Math.min(bookDetail.units.length - 1, unitIndex + 1)
                setUnitIndex(next)
                setPositionIndex(0)
                setPly(0)
                setFreeExplorationAnchorPly(null)
                setFreeExplorationMovesSan([])
                resetAttemptInputs()
              }}
            >
              Próxima unidade →
            </button>
            <button
              type="button"
              className="control accent"
              onClick={() => void persistCheckpoint(true)}
            >
              Registrar leitura / Salvar ponto
            </button>
          </div>
        </div>
      )}

      {/* Alternador Mobile para o Modo 1 — Leitura Acompanhada no Android */}
      {studyMode === 'companion_reading' && isMobile && (
        <div className="edu-subtabs" role="tablist" aria-label="Painel mobile da Leitura acompanhada">
          <button
            type="button"
            role="tab"
            aria-selected={mobileCompanionPane === 'pdf'}
            className={mobileCompanionPane === 'pdf' ? 'control accent' : 'control subtle'}
            onClick={() => setMobileCompanionPane('pdf')}
          >
            Página Original & Referências
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mobileCompanionPane === 'board'}
            className={mobileCompanionPane === 'board' ? 'control accent' : 'control subtle'}
            onClick={() => setMobileCompanionPane('board')}
          >
            Tabuleiro Interativo & Notas
          </button>
        </div>
      )}

      {/* CORPO PRINCIPAL ADAPTATIVO (Lado a lado no Windows; alternável/vertical no Android) */}
      <div
        className={
          studyMode === 'companion_reading' && !isMobile
            ? 'books-companion-split'
            : 'books-study-layout'
        }
      >
        {/* PAINEL ESQUERDO NO MODO 1: PÁGINA PDF PESSOAL & ASSOCIAÇÃO DE PÁGINAS */}
        {studyMode === 'companion_reading' && (!isMobile || mobileCompanionPane === 'pdf') && (
          <div className="edu-card books-pdf-pane">
            <h3>Leitura Acompanhada — Exemplar PDF Pessoal</h3>
            <p className="muted" style={{ fontSize: '0.84rem' }}>
              Consulte a página original do seu PDF legitimamente obtido sem sair do aplicativo e
              associe páginas, diagramas e anotações ao tabuleiro (100% local, sem envio externo e
              sem contorno de DRM).
            </p>

            <div className="oa-form-row" style={{ marginTop: '0.5rem' }}>
              <label>
                Selecionar PDF privado já importado
                <select
                  value={companionPdfId}
                  onChange={(e) => void handleSelectExistingCompanionPdf(e.target.value)}
                  aria-label="Selecionar PDF privado"
                >
                  <option value="">Nenhum PDF selecionado</option>
                  {privatePdfs.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.title} ({p.fileName})
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Ou abrir novo PDF pessoal (sem DRM)
                <input
                  type="file"
                  accept="application/pdf,.pdf"
                  onChange={(e) => void handleCompanionPdfUpload(e)}
                />
              </label>
            </div>

            {companionPdfUrl && (
              <iframe
                title="Consulta da página original do PDF pessoal"
                src={`${companionPdfUrl}#page=${physicalPdfPage}`}
                className="books-pdf-iframe"
              />
            )}

            <div className="oa-level-card" style={{ marginTop: '0.65rem' }}>
              <h4>Associar Página Física/Impressa e Posição ao Tabuleiro</h4>
              <div className="oa-form-row">
                <label>
                  Página física do PDF
                  <input
                    type="number"
                    min={1}
                    value={physicalPdfPage}
                    onChange={(e) => setPhysicalPdfPage(Math.max(1, Number(e.target.value) || 1))}
                  />
                </label>
                <label>
                  Página impressa
                  <input
                    type="text"
                    value={printedPageInput}
                    onChange={(e) => setPrintedPageInput(e.target.value)}
                    placeholder="Ex.: 42 ou xiv"
                  />
                </label>
                <label>
                  Identificador do diagrama
                  <input
                    type="text"
                    value={diagramIdInput}
                    onChange={(e) => setDiagramIdInput(e.target.value)}
                    placeholder="Ex.: Diagrama 14"
                  />
                </label>
              </div>
              <label className="oa-notes-label">
                FEN do diagrama (opcional — validada sem inventar roque, en passant ou histórico)
                <input
                  type="text"
                  value={diagramFenInput}
                  onChange={(e) => setDiagramFenInput(e.target.value)}
                  placeholder="Ex.: 4k3/8/4K3/4P3/8/8/8/8 b - - 0 1"
                />
              </label>
              {diagramFenInput.trim() && (
                <div className="oa-ex-controls" style={{ marginTop: '0.35rem' }}>
                  <label className="oa-checkbox-inline">
                    <input
                      type="checkbox"
                      checked={castlingExplicit}
                      onChange={(e) => setCastlingExplicit(e.target.checked)}
                    />
                    Direitos de roque explícitos na obra
                  </label>
                  <label className="oa-checkbox-inline">
                    <input
                      type="checkbox"
                      checked={epExplicit}
                      onChange={(e) => setEpExplicit(e.target.checked)}
                    />
                    En passant explícito na obra
                  </label>
                  <label className="oa-checkbox-inline">
                    <input
                      type="checkbox"
                      checked={clocksExplicit}
                      onChange={(e) => setClocksExplicit(e.target.checked)}
                    />
                    Número do lance explícito
                  </label>
                </div>
              )}
              <label className="oa-notes-label">
                Referência de trecho / nota pessoal da página
                <input
                  type="text"
                  value={excerptNoteInput}
                  onChange={(e) => setExcerptNoteInput(e.target.value)}
                  placeholder="Ex.: Parágrafo 2 — regra da oposição distante"
                />
              </label>
              <button
                type="button"
                className="control accent"
                style={{ marginTop: '0.45rem' }}
                onClick={() => void handleSaveCompanionPageReference()}
              >
                Vincular página e posição ao livro
              </button>
            </div>

            {bookDetail.pageReferences.length > 0 && (
              <div className="oa-level-card" style={{ marginTop: '0.6rem' }}>
                <h4>Referências de Páginas Registradas ({bookDetail.pageReferences.length})</h4>
                <div className="oa-subvariant-tags">
                  {bookDetail.pageReferences.slice(0, 12).map((pr) => (
                    <button
                      key={pr.id}
                      type="button"
                      className="tag-chip"
                      onClick={() => {
                        if (pr.physicalPdfPage) setPhysicalPdfPage(pr.physicalPdfPage)
                        if (pr.printedPageLabel) setPrintedPageInput(pr.printedPageLabel)
                        if (pr.linkedPositionId) {
                          const targetUIdx = bookDetail.units.findIndex((u) =>
                            u.positions.some((p) => p.id === pr.linkedPositionId),
                          )
                          if (targetUIdx >= 0) {
                            const pIdx = bookDetail.units[targetUIdx]!.positions.findIndex(
                              (p) => p.id === pr.linkedPositionId,
                            )
                            setUnitIndex(targetUIdx)
                            setPositionIndex(Math.max(0, pIdx))
                            setPly(0)
                          }
                        }
                      }}
                    >
                      p. {pr.printedPageLabel || pr.physicalPdfPage || '?'} ·{' '}
                      {pr.diagramIdentifier || 'Nota'}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {/* LEITOR ENXADRÍSTICO INTERATIVO & PAINEL PEDAGÓGICO */}
        {(studyMode !== 'companion_reading' || !isMobile || mobileCompanionPane === 'board') &&
          currentPosition && (
            <div className="books-reader-grid">
              {/* Coluna do Tabuleiro e Controles Completos */}
              <div className="edu-card books-board-col">
                <div className="books-turn-banner">
                  <strong>{sideToPlayLabel}</strong>
                  <span className="tag-chip">
                    {currentPosition.diagramIdentifier || currentPosition.positionCode}
                  </span>
                  {currentPosition.printedPage && (
                    <span className="tag-chip">Pág. impressa {currentPosition.printedPage}</span>
                  )}
                  {isBlindCalculationMode && (
                    <span className="tag-chip oa-check-err">
                      Tabuleiro bloqueado (Cálculo sem mover peças)
                    </span>
                  )}
                </div>

                <div className="oa-board-frame">
                  <Board
                    position={displayedChess}
                    flipped={flipped}
                    editable={!isBlindCalculationMode}
                    pedagogicalArrows={boardPedagogicalArrows}
                    highlightedSquares={boardHighlights}
                    onMove={handleBoardMove}
                  />
                </div>

                {/* Controles completos do Leitor Enxadrístico Interativo */}
                <div className="oa-ex-controls" style={{ marginTop: '0.55rem' }}>
                  <button
                    type="button"
                    className="control subtle"
                    aria-label="Primeiro lance"
                    disabled={isEvaluativeAttemptRunning || ply <= 0}
                    onClick={() => {
                      setAutoPlay(false)
                      setFreeExplorationAnchorPly(null)
                      setFreeExplorationMovesSan([])
                      setPly(0)
                    }}
                  >
                    |&lt; Primeiro
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    aria-label="Lance anterior"
                    disabled={isEvaluativeAttemptRunning || ply <= 0}
                    onClick={() => {
                      setAutoPlay(false)
                      setFreeExplorationAnchorPly(null)
                      setFreeExplorationMovesSan([])
                      setPly((p) => Math.max(0, p - 1))
                    }}
                  >
                    ← Anterior
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    aria-label="Próximo lance"
                    disabled={isEvaluativeAttemptRunning || ply >= activeMovesSan.length}
                    onClick={() => {
                      setAutoPlay(false)
                      setFreeExplorationAnchorPly(null)
                      setFreeExplorationMovesSan([])
                      setPly((p) => Math.min(activeMovesSan.length, p + 1))
                    }}
                  >
                    Próximo →
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    aria-label="Último lance"
                    disabled={isEvaluativeAttemptRunning || ply >= activeMovesSan.length}
                    onClick={() => {
                      setAutoPlay(false)
                      setFreeExplorationAnchorPly(null)
                      setFreeExplorationMovesSan([])
                      setPly(activeMovesSan.length)
                    }}
                  >
                    Último &gt;|
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    disabled={isEvaluativeAttemptRunning || activeMovesSan.length === 0}
                    onClick={() => setAutoPlay((a) => !a)}
                  >
                    {autoPlay ? 'Pausar' : 'Reproduzir'}
                  </button>
                  <select
                    aria-label="Controle de velocidade de reprodução"
                    value={speedMultiplier}
                    disabled={isEvaluativeAttemptRunning}
                    onChange={(e) => setSpeedMultiplier(e.target.value as '0.5x' | '1x' | '2x')}
                  >
                    <option value="0.5x">0.5x (Lento)</option>
                    <option value="1x">1x (Normal)</option>
                    <option value="2x">2x (Rápido)</option>
                  </select>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => setFlipped((f) => !f)}
                  >
                    Inverter tabuleiro
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={handleResetPosition}
                  >
                    Reiniciar posição
                  </button>
                </div>

                {/* Troca de Variante + Indicador de Exploração Livre Não Destrutiva */}
                {!isEvaluativeAttemptRunning && (
                  <div className="oa-form-row" style={{ marginTop: '0.45rem' }}>
                    <label>
                      Trocar linha / variante
                      <select
                        aria-label="Selecionar variante"
                        value={activeLineId}
                        onChange={(e) => {
                          setAutoPlay(false)
                          setFreeExplorationAnchorPly(null)
                          setFreeExplorationMovesSan([])
                          setActiveLineId(e.target.value)
                          setPly(0)
                        }}
                      >
                        <option value="mainline">
                          Linha principal ({currentPosition.mainlineSan.length} meios-lances)
                        </option>
                        {currentPosition.variations.map((v) => (
                          <option key={v.id} value={v.id}>
                            Variante editorial: {v.label}
                          </option>
                        ))}
                        {personalVariationsForPosition.map((pv) => (
                          <option key={pv.id} value={pv.id}>
                            Variante pessoal: {pv.personalVariationSan}
                          </option>
                        ))}
                      </select>
                    </label>
                    <button
                      type="button"
                      className="control subtle"
                      onClick={() => onOpenFenInAnalysis(displayedFen)}
                    >
                      Abrir FEN na Análise
                    </button>
                    <button
                      type="button"
                      className="control subtle"
                      onClick={() => onOpenPgnInAnalysis(synthesizedPgn)}
                    >
                      Abrir PGN na Análise
                    </button>
                  </div>
                )}

                {freeExplorationAnchorPly !== null && freeExplorationMovesSan.length > 0 && (
                  <div className="oa-level-card" style={{ marginTop: '0.45rem' }}>
                    <strong>Exploração livre ativa (linha principal intacta):</strong>{' '}
                    <code>{freeExplorationMovesSan.join(' ')}</code>
                    <div className="oa-ex-controls" style={{ marginTop: '0.35rem' }}>
                      <button
                        type="button"
                        className="control accent"
                        onClick={() => void handleSavePersonalAnnotation('personal_variation')}
                      >
                        Salvar como variante pessoal separada
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => {
                          setFreeExplorationAnchorPly(null)
                          setFreeExplorationMovesSan([])
                        }}
                      >
                        Retornar à linha do livro
                      </button>
                    </div>
                  </div>
                )}

                {/* Identificação de Peças & Aviso Transparente de Metadados FEN */}
                {currentPosition.pieceCallouts.length > 0 && !isEvaluativeAttemptRunning && (
                  <div className="oa-level-card" style={{ marginTop: '0.5rem' }}>
                    <strong>Identificação pedagógica de peças:</strong>
                    <ul>
                      {currentPosition.pieceCallouts.map((pc) => (
                        <li key={pc.square}>
                          <strong>
                            {pc.pieceLabel} ({pc.square}):
                          </strong>{' '}
                          {pc.roleNote}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}

                <div className="oa-card-meta" style={{ marginTop: '0.45rem', wordBreak: 'break-all' }}>
                  <strong>FEN:</strong> <code>{displayedFen}</code>
                </div>
                {currentPosition.missingFenFields.length > 0 && (
                  <div className="oa-card-meta" style={{ marginTop: '0.2rem' }}>
                    Nota de integridade ({currentPosition.validationStatus}): diagrama impresso sem{' '}
                    {currentPosition.missingFenFields.length} metadado(s) explícito(s) de histórico
                    na obra original (não inventados).
                  </div>
                )}
              </div>

              {/* Coluna Direita: Conteúdo por Modo, Camadas de Comentários e Atividades */}
              <div className="edu-card books-content-col">
                {/* MODO 1 OU MODO 2: UNIDADE INTERATIVA E 5 CAMADAS DE ATRIBUIÇÃO */}
                {(studyMode === 'interactive_course' || studyMode === 'companion_reading') &&
                  currentUnit && (
                    <div className="edu-body-stack">
                      <div>
                        <div className="oa-card-meta">
                          <span className="tag-chip">
                            {UNIT_TYPE_LABELS[currentUnit.unitType] ?? currentUnit.unitType}
                          </span>{' '}
                          · ~{currentUnit.estimatedMinutes} min
                        </div>
                        <h3>{currentUnit.title}</h3>
                      </div>

                      {/* Camada 1: Comentário Original do Autor (apenas quando autorizado!) */}
                      {bookDetail.summary.permission.allowAuthorQuote &&
                        currentUnit.authorCommentaryAuthorized && (
                          <div className="oa-level-card books-layer-author">
                            <div className="oa-card-meta">
                              <strong>Camada 1 — Comentário original do autor (autorizado)</strong>{' '}
                              · Fonte: {currentUnit.authorQuoteSourcePage}
                            </div>
                            <p style={{ margin: '0.25rem 0', fontStyle: 'italic' }}>
                              {currentUnit.authorCommentaryAuthorized}
                            </p>
                          </div>
                        )}

                      {/* Camada 2: Referência à Página Original */}
                      <div className="oa-level-card">
                        <div className="oa-card-meta">
                          <strong>Camada 2 — Referência à página original</strong>
                        </div>
                        <p style={{ margin: '0.2rem 0' }}>
                          Página impressa: <strong>{currentPosition.printedPage || '—'}</strong> ·
                          Diagrama: <strong>{currentPosition.diagramIdentifier || '—'}</strong> ·
                          Origem: {currentPosition.originLabel}
                        </p>
                      </div>

                      {/* Camada 3: Explicação Conceitual Autoral do ChessForge */}
                      <div className="oa-level-card books-layer-editorial">
                        <div className="oa-card-meta">
                          <strong>
                            Camada 3 — Explicação conceitual autoral do ChessForge (Equipe
                            Editorial)
                          </strong>
                        </div>
                        <p style={{ margin: '0.25rem 0' }}>
                          {currentUnit.conceptualExplanationOriginal}
                        </p>
                        {activeMoveComment?.chessforgeEditorial && (
                          <p className="muted" style={{ fontSize: '0.84rem', marginTop: '0.25rem' }}>
                            Lance {ply}: {activeMoveComment.chessforgeEditorial}
                          </p>
                        )}
                      </div>

                      {/* Sequência clicável de lances */}
                      {activeMovesSan.length > 0 && (
                        <div className="oa-level-card">
                          <strong>Sequência de lances ({activeLineId === 'mainline' ? 'Linha principal' : 'Variante'}):</strong>
                          <div className="oa-subvariant-tags" style={{ marginTop: '0.35rem' }}>
                            {activeMovesSan.map((san, idx) => {
                              const targetPly = idx + 1
                              return (
                                <button
                                  key={`${idx}-${san}`}
                                  type="button"
                                  className={ply === targetPly ? 'control accent' : 'tag-chip'}
                                  onClick={() => {
                                    setAutoPlay(false)
                                    setFreeExplorationAnchorPly(null)
                                    setFreeExplorationMovesSan([])
                                    setPly(targetPly)
                                  }}
                                >
                                  {idx % 2 === 0 ? `${Math.floor(idx / 2) + 1}. ` : ''}
                                  {san}
                                </button>
                              )
                            })}
                          </div>
                        </div>
                      )}

                      {/* Camada 4: Análise Computacional (Stockfish MultiPV) */}
                      <div className="oa-level-card">
                        <div className="books-header-bar">
                          <div className="oa-card-meta">
                            <strong>Camada 4 — Análise computacional (Stockfish / MultiPV)</strong>
                          </div>
                          <button
                            type="button"
                            className="control subtle"
                            disabled={sfBusy}
                            onClick={() => void handleRunStockfishMultiPv()}
                          >
                            {sfBusy ? 'Calculando MultiPV…' : 'Avaliar MultiPV com Stockfish'}
                          </button>
                        </div>
                        <p className="muted" style={{ fontSize: '0.83rem', margin: '0.25rem 0' }}>
                          {currentUnit.engineAnalysisSummary}
                        </p>
                        {sfAnalysis && sfAnalysis.lines.length > 0 && (
                          <ul>
                            {sfAnalysis.lines.map((ln) => (
                              <li key={ln.rank}>
                                <strong>PV #{ln.rank}</strong> (prof. {ln.depth}):{' '}
                                <code>{ln.pv.slice(0, 6).join(' ')}</code>
                              </li>
                            ))}
                          </ul>
                        )}
                      </div>

                      {/* Camada 5: Anotações Pessoais e Variantes Pessoais */}
                      <div className="oa-level-card">
                        <div className="oa-card-meta">
                          <strong>Camada 5 — Suas anotações e variantes pessoais</strong>
                        </div>
                        {bookDetail.annotations
                          .filter((a) => !a.unitId || a.unitId === currentUnit.id)
                          .map((ann) => (
                            <div
                              key={ann.id}
                              style={{
                                borderBottom: '1px solid var(--line)',
                                padding: '0.3rem 0',
                              }}
                            >
                              <small className="muted">
                                {ann.authorLabel} · lance {ann.ply} ({ann.annotationLayer})
                              </small>
                              <div>{ann.body}</div>
                              {ann.personalVariationSan && (
                                <code>{ann.personalVariationSan}</code>
                              )}
                            </div>
                          ))}
                        <div className="oa-form-row" style={{ marginTop: '0.45rem' }}>
                          <label>
                            Nota pessoal na posição atual
                            <input
                              type="text"
                              value={personalNoteBody}
                              onChange={(e) => setPersonalNoteBody(e.target.value)}
                              placeholder="Registre sua conclusão ou dúvida…"
                            />
                          </label>
                          <label>
                            Variante pessoal separada (SAN ou UCI)
                            <input
                              type="text"
                              value={personalVarInput}
                              onChange={(e) => setPersonalVarInput(e.target.value)}
                              placeholder="Ex.: e4 e5 Nf3"
                            />
                          </label>
                        </div>
                        <div className="oa-ex-controls" style={{ marginTop: '0.4rem' }}>
                          <button
                            type="button"
                            className="control subtle"
                            disabled={!personalNoteBody.trim()}
                            onClick={() => void handleSavePersonalAnnotation('personal_note')}
                          >
                            Salvar nota pessoal
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            disabled={
                              !personalVarInput.trim() && freeExplorationMovesSan.length === 0
                            }
                            onClick={() => void handleSavePersonalAnnotation('personal_variation')}
                          >
                            Salvar variante pessoal
                          </button>
                          <button
                            type="button"
                            className="control accent"
                            onClick={() => {
                              resetAttemptInputs()
                              setStudyMode('training')
                            }}
                          >
                            Praticar atividade desta unidade →
                          </button>
                        </div>
                      </div>

                      {/* Ligações com Academias e Biblioteca de Partidas */}
                      {(currentUnit.crossLinks.length > 0 ||
                        currentUnit.gameReferences.length > 0) && (
                        <div className="oa-level-card">
                          <strong>Conexões no Ecossistema ChessForge:</strong>
                          <div className="oa-ex-controls" style={{ marginTop: '0.35rem' }}>
                            {currentUnit.crossLinks.map((cl, idx) => (
                              <button
                                key={idx}
                                type="button"
                                className="control subtle"
                                onClick={() =>
                                  onOpenModule(
                                    cl.targetModule as
                                      | 'tactics'
                                      | 'openings'
                                      | 'middlegame'
                                      | 'endgames'
                                      | 'library'
                                      | 'coach'
                                      | 'tournaments',
                                  )
                                }
                              >
                                {cl.relationLabel}
                              </button>
                            ))}
                            {currentUnit.gameReferences.map((gr) => (
                              <button
                                key={gr.id}
                                type="button"
                                className="control subtle"
                                onClick={() => onOpenModule('library')}
                              >
                                Abrir na Biblioteca: {gr.resolvedTitle}
                              </button>
                            ))}
                          </div>
                        </div>
                      )}
                    </div>
                  )}

                {/* MODO 3 — TREINAMENTO & MODO 4 — REVISÃO */}
                {(studyMode === 'training' || studyMode === 'review') && (
                  <div className="edu-body-stack">
                    {studyMode === 'training' && shelf && (
                      <div className="oa-level-card">
                        <label>
                          Metodologia ativa de aprendizagem
                          <select
                            aria-label="Selecionar metodologia de treinamento"
                            value={selectedMethodSlug}
                            onChange={(e) => setSelectedMethodSlug(e.target.value)}
                          >
                            {shelf.trainingMethods.map((m) => (
                              <option key={m.slug} value={m.slug}>
                                {m.name}
                              </option>
                            ))}
                          </select>
                        </label>
                      </div>
                    )}

                    {studyMode === 'review' && bookDetail.reviewQueue.length === 0 && globalReviews.length === 0 ? (
                      <div className="oa-level-card">
                        <h3>Nenhuma revisão pendente neste momento</h3>
                        <p className="muted">
                          Resolva atividades no Modo 3 — Treinamento ou sincronize partidas para
                          alimentar automaticamente sua fila de repetição espaçada FSRS-5.
                        </p>
                      </div>
                    ) : currentExercise ? (
                      <div className="oa-level-card">
                        <div className="oa-card-meta">
                          <span className="tag-chip">{currentExercise.activityType}</span> ·
                          Dificuldade {currentExercise.difficulty}
                          {currentExercise.isUnseenTransfer && (
                            <span className="tag-chip oa-check-ok">
                              Transferência inédita (sem dicas)
                            </span>
                          )}
                        </div>
                        <h3>{currentExercise.promptText}</h3>

                        {isEvaluativeAttemptRunning && (
                          <p className="muted" style={{ fontSize: '0.82rem' }}>
                            Modo avaliativo ativo: soluções e avaliações da engine estão ocultas até
                            a conclusão da sua tentativa.
                          </p>
                        )}

                        {/* Seletores específicos conforme critério da atividade */}
                        {currentExercise.options.length > 0 && (
                          <div className="edu-body-stack" style={{ marginTop: '0.5rem' }}>
                            {currentExercise.options.map((opt) => (
                              <label key={opt} className="oa-checkbox-inline">
                                <input
                                  type="radio"
                                  name={`opt-${currentExercise.id}`}
                                  checked={choiceDraft === opt}
                                  disabled={!attemptActive}
                                  onChange={() => {
                                    setChoiceDraft(opt)
                                    setVerdictDraft(opt)
                                  }}
                                />
                                <span>{opt}</span>
                              </label>
                            ))}
                          </div>
                        )}

                        {currentExercise.evaluationCriteria.mode === 'blind_line' ? (
                          <label className="oa-notes-label">
                            Variante completa calculada sem mover peças (SAN ou UCI)
                            <input
                              type="text"
                              value={blindLineDraft}
                              disabled={!attemptActive}
                              onChange={(e) => setBlindLineDraft(e.target.value)}
                              placeholder="Ex.: Qe8+ Rxe8 Rxe8#"
                            />
                          </label>
                        ) : currentExercise.evaluationCriteria.mode !== 'choice' ? (
                          <label className="oa-notes-label">
                            Lance no tabuleiro (arraste/clique no diagrama ou digite SAN/UCI)
                            <input
                              type="text"
                              value={moveDraft}
                              disabled={!attemptActive}
                              onChange={(e) => setMoveDraft(e.target.value)}
                              placeholder="Ex.: Rc4, Rb6, Rxf7, Rg4 ou e4g4"
                            />
                          </label>
                        ) : null}

                        <label className="oa-notes-label">
                          Justificativa / plano calculado (opcional)
                          <input
                            type="text"
                            value={reasoningDraft}
                            disabled={!attemptActive}
                            onChange={(e) => setReasoningDraft(e.target.value)}
                            placeholder="Descreva brevemente ameaças e resposta principal…"
                          />
                        </label>

                        {/* Dicas progressivas */}
                        {revealedHintsCount > 0 && (
                          <ul style={{ marginTop: '0.45rem' }}>
                            {currentExercise.progressiveHints
                              .slice(0, revealedHintsCount)
                              .map((h, i) => (
                                <li key={i}>
                                  <strong>Dica {i + 1}:</strong> {h}
                                </li>
                              ))}
                          </ul>
                        )}

                        <div className="oa-ex-controls" style={{ marginTop: '0.6rem' }}>
                          {attemptActive && (
                            <>
                              <button
                                type="button"
                                className="control accent"
                                onClick={() => void handleSubmitAttempt()}
                              >
                                Submeter resposta
                              </button>
                              {!currentExercise.evaluationCriteria.disallowHints &&
                                !currentExercise.isUnseenTransfer &&
                                revealedHintsCount < currentExercise.progressiveHints.length && (
                                  <button
                                    type="button"
                                    className="control subtle"
                                    onClick={() => setRevealedHintsCount((c) => c + 1)}
                                  >
                                    Pedir dica progressiva ({revealedHintsCount}/
                                    {currentExercise.progressiveHints.length})
                                  </button>
                                )}
                            </>
                          )}
                          <button
                            type="button"
                            className="control subtle"
                            onClick={resetAttemptInputs}
                          >
                            Nova tentativa
                          </button>
                          {studyMode === 'training' &&
                            currentUnit &&
                            currentUnit.exercises.length > 1 && (
                              <button
                                type="button"
                                className="control subtle"
                                onClick={() => {
                                  setExerciseIndex(
                                    (idx) => (idx + 1) % currentUnit.exercises.length,
                                  )
                                  resetAttemptInputs()
                                }}
                              >
                                Próximo exercício da unidade →
                              </button>
                            )}
                          {studyMode === 'review' &&
                            (bookDetail.reviewQueue.length > 1 || globalReviews.length > 1) && (
                              <button
                                type="button"
                                className="control subtle"
                                onClick={() => {
                                  const total =
                                    bookDetail.reviewQueue.length || globalReviews.length
                                  setReviewIndex((idx) => (idx + 1) % Math.max(1, total))
                                  resetAttemptInputs()
                                }}
                              >
                                Próximo item de revisão →
                              </button>
                            )}
                        </div>

                        {/* Resultado e Solução Revelada APENAS após tentativa */}
                        {attemptResult && (
                          <div
                            className={attemptResult.passed ? 'oa-check-ok' : 'oa-check-err'}
                            style={{ marginTop: '0.65rem' }}
                          >
                            <strong>
                              {attemptResult.verdictLabel} ({attemptResult.scorePct}%)
                            </strong>
                            <p style={{ margin: '0.3rem 0' }}>
                              {attemptResult.explanationOriginal}
                            </p>
                            {attemptResult.refutationOrMainlineSan && (
                              <div>
                                <strong>Sequência / Refutação:</strong>{' '}
                                <code>{attemptResult.refutationOrMainlineSan}</code>
                              </div>
                            )}
                            <small>
                              Agendamento FSRS-5: estado <code>{attemptResult.srsState}</code> ·
                              estabilidade {attemptResult.srsStability}d · próximo intervalo{' '}
                              {attemptResult.srsScheduledDays}d
                            </small>
                          </div>
                        )}
                      </div>
                    ) : null}
                  </div>
                )}
              </div>
            </div>
          )}
      </div>
    </section>
  )
}
