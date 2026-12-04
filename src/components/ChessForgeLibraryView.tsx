import { Chess, type Square } from 'chess.js'
import { useCallback, useEffect, useMemo, useState, type ChangeEvent } from 'react'
import type { Promotion } from '../domain/chess'
import {
  convertNotationLocallyWithChessJs,
  detectPdfEncryptionMarker,
  PGN_PREFERENCE_NOTICE_TS,
} from '../domain/libraryNotation'
import {
  previewAuditEditorialManifest,
  previewEvaluateLibraryGuess,
  previewLibraryGameDetail,
  previewSearchLibraryOverview,
} from '../domain/libraryPreview'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  type Analysis,
  type EditorialBatchImportReport,
  type EditorialPackageView,
  type LibraryGameDetail,
  type LibraryGuessMoveResult,
  type LibraryOverview,
  type NotationConversionView,
  type PrivatePdfView,
  type RepertoireSummary,
} from '../infrastructure/desktop'
import { Board } from './Board'

type LibrarySectionTab = 'archive' | 'books' | 'private_pdfs' | 'notation' | 'editorial'
type ArchiveSubFilter = 'games' | 'players' | 'collections' | 'studies_exercises'

type Props = {
  active: boolean
  engineConfigured: boolean
  onOpenFenInAnalysis: (fen: string) => void
  onOpenPgnInAnalysis: (pgn: string) => void
  onOpenOpenings: () => void
  onOpenStrategy: () => void
  onOpenEndgames: () => void
  onOpenTactics: () => void
}

function safeChess(fen: string): Chess {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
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

const PERMISSION_LABELS: Record<string, string> = {
  public_open: 'Público aberto',
  public_with_attribution: 'Público com atribuição',
  reference_metadata_only: 'Somente metadados bibliográficos',
  private_local_only: 'Privado local (bloqueado p/ distribuição)',
  restricted_no_redistribution: 'Restrito (sem redistribuição)',
}

export function ChessForgeLibraryView({
  active,
  engineConfigured,
  onOpenFenInAnalysis,
  onOpenPgnInAnalysis,
  onOpenOpenings,
  onOpenStrategy,
  onOpenEndgames,
  onOpenTactics,
}: Props) {
  const [section, setSection] = useState<LibrarySectionTab>('archive')
  const [archiveSub, setArchiveSub] = useState<ArchiveSubFilter>('games')
  const [overview, setOverview] = useState<LibraryOverview | null>(null)
  const [query, setQuery] = useState('')
  const [playerSlug, setPlayerSlug] = useState('')
  const [onlyFavorites, setOnlyFavorites] = useState(false)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

  // Estudo interativo de partida
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null)
  const [gameDetail, setGameDetail] = useState<LibraryGameDetail | null>(null)
  const [ply, setPly] = useState(0)
  const [flipped, setFlipped] = useState(false)
  const [guessMode, setGuessMode] = useState(false)
  const [guessInput, setGuessInput] = useState('')
  const [guessResult, setGuessResult] = useState<LibraryGuessMoveResult | null>(null)
  const [newCommentBody, setNewCommentBody] = useState('')
  const [newCommentVar, setNewCommentVar] = useState('')
  const [sfEval, setSfEval] = useState<Analysis | null>(null)
  const [sfBusy, setSfBusy] = useState(false)
  const [repertoires, setRepertoires] = useState<RepertoireSummary[]>([])
  const [targetRepertoireId, setTargetRepertoireId] = useState<number | ''>('')

  // Livros de referência (busca dedicada + notas rápidas)
  const [bookQuery, setBookQuery] = useState('')
  const [bookNotesDraft, setBookNotesDraft] = useState<Record<string, string>>({})

  // Biblioteca Privada de PDFs
  const [privatePdfs, setPrivatePdfs] = useState<PrivatePdfView[]>([])
  const [activePdfId, setActivePdfId] = useState<string | null>(null)
  const [pdfViewerUrl, setPdfViewerUrl] = useState<string | null>(null)
  const [pdfTitleInput, setPdfTitleInput] = useState('')
  const [pdfAuthorInput, setPdfAuthorInput] = useState('')
  const [pdfEditionInput, setPdfEditionInput] = useState('')
  const [pdfPageInput, setPdfPageInput] = useState(1)
  const [pdfBookmarkLabel, setPdfBookmarkLabel] = useState('')
  const [pdfNotesDraft, setPdfNotesDraft] = useState('')
  const [pdfLinkKind, setPdfLinkKind] = useState<'pgn' | 'fen' | 'exercise' | 'note'>('pgn')
  const [pdfLinkTitle, setPdfLinkTitle] = useState('')
  const [pdfLinkContent, setPdfLinkContent] = useState('')
  const [previewPdfBlobs, setPreviewPdfBlobs] = useState<Record<string, string>>({})

  // Conversor de Notação (com revisão humana)
  const [notationKind, setNotationKind] = useState<
    'algebraic_pgn' | 'descriptive_english' | 'descriptive_portuguese' | 'mixed_text_extract'
  >('descriptive_english')
  const [notationRaw, setNotationRaw] = useState(
    '1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4 4. O-O',
  )
  const [notationResult, setNotationResult] = useState<NotationConversionView | null>(null)
  const [editedPgnDraft, setEditedPgnDraft] = useState('')
  const [reviewerNotesDraft, setReviewerNotesDraft] = useState('')

  // Pipeline Editorial & Importação em Lote
  const [editorialPackages, setEditorialPackages] = useState<EditorialPackageView[]>([])
  const [edPkgId, setEdPkgId] = useState('pack-gm-lote-01')
  const [edTitle, setEdTitle] = useState('Expansão Histórica Verificada — Lote 01')
  const [edVersion, setEdVersion] = useState('1.0.0')
  const [edOrigin, setEdOrigin] = useState('database.lichess.org / Acervo Histórico Autorizado')
  const [edAuthor, setEdAuthor] = useState('Equipe Editorial ChessForge (comentários originais)')
  const [edEdition, setEdEdition] = useState('Coleção 2026')
  const [edLicense, setEdLicense] = useState('CC0-1.0 (movimentos) + Original ChessForge')
  const [edJurisdiction, setEdJurisdiction] = useState(
    'Movimentos factuais em domínio público global; comentários originais ChessForge.',
  )
  const [edPermission, setEdPermission] = useState('public_with_attribution')
  const [edTargetCollection, setEdTargetCollection] = useState('col-bobby-fischer')
  const [edCommentaryAuthor, setEdCommentaryAuthor] = useState(
    'Equipe Editorial ChessForge (comentários originais)',
  )
  const [edPgnBatch, setEdPgnBatch] = useState('')
  const [edContainsPrivatePdf, setEdContainsPrivatePdf] = useState(false)
  const [edContainsProtectedBook, setEdContainsProtectedBook] = useState(false)
  const [edReport, setEdReport] = useState<EditorialBatchImportReport | null>(null)

  const refreshOverview = useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      const req = { query, playerSlug, onlyFavorites }
      if (desktopAvailable) {
        const [ov, pdfs, pkgs, reps] = await Promise.all([
          desktop.searchLibraryOverview(req),
          desktop.listPrivatePdfs(),
          desktop.listEditorialPackages(),
          desktop.listRepertoires().catch(() => [] as RepertoireSummary[]),
        ])
        setOverview(ov)
        setPrivatePdfs(pdfs)
        setEditorialPackages(pkgs)
        setRepertoires(reps)
        if (reps.length > 0 && targetRepertoireId === '') {
          setTargetRepertoireId(reps[0].id)
        }
      } else {
        setOverview(previewSearchLibraryOverview(req))
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [query, playerSlug, onlyFavorites, targetRepertoireId])

  useEffect(() => {
    if (!active && overview) return
    void refreshOverview()
  }, [active, refreshOverview])

  useEffect(() => {
    return () => {
      if (pdfViewerUrl) URL.revokeObjectURL(pdfViewerUrl)
    }
  }, [pdfViewerUrl])

  const openGame = useCallback(async (gameId: string) => {
    setSelectedGameId(gameId)
    setError(null)
    setNotice(null)
    setSfEval(null)
    setGuessMode(false)
    setGuessResult(null)
    setGuessInput('')
    try {
      const det = desktopAvailable
        ? await desktop.getLibraryGameDetail(gameId)
        : previewLibraryGameDetail(gameId)
      setGameDetail(det)
      setPly(det.progress.lastPly > 0 ? Math.min(det.progress.lastPly, det.movesUci.length) : 0)
      setFlipped(false)
    } catch (err) {
      setError(describeError(err))
    }
  }, [])

  const currentFen = useMemo(() => {
    if (!gameDetail) return 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
    return gameDetail.fensByPly[ply] ?? gameDetail.initialFen
  }, [gameDetail, ply])

  async function handleToggleFavorite(itemKind: string, itemId: string) {
    setError(null)
    try {
      if (desktopAvailable) {
        await desktop.toggleLibraryFavorite(itemKind, itemId)
        await refreshOverview()
        if (itemKind === 'game' && selectedGameId === itemId) {
          const det = await desktop.getLibraryGameDetail(itemId)
          setGameDetail(det)
        }
      } else {
        setNotice(`Favorito atualizado localmente (${itemKind}: ${itemId}).`)
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleRunStockfishOnCurrentPly() {
    if (!gameDetail) return
    setSfBusy(true)
    setError(null)
    try {
      if (!desktopAvailable || !engineConfigured) {
        setNotice(
          'Configure o Stockfish local em Configurações para avaliar posições da Library ao vivo (sem enviar dados à nuvem).',
        )
        return
      }
      const res = await desktop.analyze(currentFen, {
        depth: 16,
        timeMs: 1200,
        multiPv: 2,
        threads: 2,
        hashMb: 64,
      })
      setSfEval(res)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setSfBusy(false)
    }
  }

  async function handleGuessMove(moveStr: string) {
    if (!gameDetail || !moveStr.trim()) return
    const crit = gameDetail.criticalMoments[0]
    if (!crit) return
    setError(null)
    try {
      const res = desktopAvailable
        ? await desktop.submitLibraryGuessMove({
            gameId: gameDetail.summary.id,
            criticalPly: crit.ply,
            playedMove: moveStr.trim(),
          })
        : previewEvaluateLibraryGuess(gameDetail.summary.id, moveStr.trim())
      setGuessResult(res)
      setGameDetail({ ...gameDetail, progress: res.progress })
    } catch (err) {
      setError(describeError(err))
    }
  }

  function handleBoardMoveInGame(from: Square, to: Square, promotion?: Promotion) {
    if (!guessMode || !gameDetail) return
    const uci = `${from}${to}${promotion ?? ''}`
    void handleGuessMove(uci)
  }

  async function handleAddPersonalComment() {
    if (!gameDetail || !newCommentBody.trim()) return
    setError(null)
    try {
      if (desktopAvailable) {
        const created = await desktop.addLibraryComment({
          itemKind: 'game',
          itemId: gameDetail.summary.id,
          ply,
          body: newCommentBody.trim(),
          variationSan: newCommentVar.trim(),
        })
        setGameDetail({ ...gameDetail, comments: [...gameDetail.comments, created] })
      } else {
        setGameDetail({
          ...gameDetail,
          comments: [
            ...gameDetail.comments,
            {
              id: Date.now(),
              itemKind: 'game',
              itemId: gameDetail.summary.id,
              ply,
              authorLabel: 'Nota pessoal do usuário',
              isUserComment: true,
              body: newCommentBody.trim(),
              variationSan: newCommentVar.trim(),
              createdAtMs: Date.now(),
            },
          ],
        })
      }
      setNewCommentBody('')
      setNewCommentVar('')
      setNotice(`Comentário pessoal registrado no lance ${ply}.`)
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleSaveGameProgress(status: 'studying' | 'completed') {
    if (!gameDetail) return
    const pct =
      status === 'completed'
        ? 100
        : Math.max(
            gameDetail.progress.progressPct,
            Math.round((ply / Math.max(1, gameDetail.movesSan.length)) * 100),
          )
    try {
      if (desktopAvailable) {
        const prog = await desktop.updateLibraryProgress({
          itemKind: 'game',
          itemId: gameDetail.summary.id,
          status,
          progressPct: pct,
          lastPly: ply,
        })
        setGameDetail({ ...gameDetail, progress: prog })
        await refreshOverview()
      }
      setNotice(
        status === 'completed'
          ? 'Partida marcada como estudo concluído.'
          : `Progresso salvo no meio-lance ${ply} (${pct}%).`,
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleAddOpeningToRepertoire() {
    if (!gameDetail) return
    setError(null)
    try {
      const openingMoves = gameDetail.movesSan
        .slice(0, Math.min(20, Math.max(ply, 12)))
        .map((san, idx) => (idx % 2 === 0 ? `${Math.floor(idx / 2) + 1}. ${san}` : san))
        .join(' ')
      const linePgn = `[Event "${gameDetail.summary.event}"]\n[White "${gameDetail.summary.white}"]\n[Black "${gameDetail.summary.black}"]\n\n${openingMoves} *`
      if (!desktopAvailable) {
        setNotice(`Linha de abertura preparada para repertório: ${openingMoves}`)
        return
      }
      let repId = typeof targetRepertoireId === 'number' ? targetRepertoireId : null
      if (repId == null) {
        const created = await desktop.saveRepertoire({
          name: `Repertório Library (${gameDetail.summary.openingName || gameDetail.summary.eco})`,
          color: flipped ? 'black' : 'white',
          modalityScope: 'all',
          description: `Criado a partir de ${gameDetail.summary.title}`,
        })
        repId = created.id
        setRepertoires((prev) => [created, ...prev])
        setTargetRepertoireId(created.id)
      }
      const report = await desktop.importRepertoirePgn(repId, linePgn)
      setNotice(
        `Linha adicionada ao seu repertório (${report.movesAdded} lance(s) novos, ${report.transpositionsMerged} transposição(ões) mescladas).`,
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleExportGamePgn() {
    if (!gameDetail) return
    setError(null)
    try {
      if (!gameDetail.summary.canExportPgn) {
        setError('Exportação PGN não permitida pela licença/permissão deste item.')
        return
      }
      const pgnText = desktopAvailable
        ? await desktop.exportLibraryGamePgn(gameDetail.summary.id)
        : `[Event "${gameDetail.summary.event}"]\n[White "${gameDetail.summary.white}"]\n[Black "${gameDetail.summary.black}"]\n[Annotator "${gameDetail.summary.commentaryAuthor}"]\n[License "${gameDetail.summary.provenance.license}"]\n\n${gameDetail.pgn}\n`
      await exportTextDocument(pgnText, `${gameDetail.summary.id}.pgn`, 'application/x-chess-pgn')
      setNotice('PGN exportado com cabeçalhos de procedência e licença.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleSaveBookProgress(slug: string, status: string) {
    const notes = bookNotesDraft[slug] ?? ''
    setError(null)
    try {
      if (desktopAvailable) {
        await desktop.updateLibraryProgress({
          itemKind: 'book',
          itemId: slug,
          status,
          progressPct: status === 'completed' ? 100 : status === 'reading' ? 40 : 0,
          personalNotes: notes,
        })
        await refreshOverview()
      }
      setNotice(`Progresso e notas pessoais salvos para a obra de referência.`)
    } catch (err) {
      setError(describeError(err))
    }
  }

  // --- Biblioteca Privada de PDFs ---
  async function handlePrivatePdfFileSelected(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file) return
    setError(null)
    setNotice(null)
    try {
      const buf = await file.arrayBuffer()
      const bytes = new Uint8Array(buf)
      const check = detectPdfEncryptionMarker(bytes)
      if (!check.validHeader) {
        setError('Arquivo inválido: selecione um arquivo PDF autêntico (%PDF-).')
        return
      }
      if (check.hasDrmOrEncryption) {
        setError(
          'PDF protegido por senha ou DRM (/Encrypt detectado). O ChessForge não contorna DRM nem restrições de acesso.',
        )
        return
      }
      const b64 = arrayBufferToBase64(buf)
      const title = pdfTitleInput.trim() || file.name.replace(/\.pdf$/i, '')

      if (desktopAvailable) {
        const imported = await desktop.importPrivatePdf({
          title,
          authorLabel: pdfAuthorInput.trim(),
          edition: pdfEditionInput.trim(),
          fileName: file.name,
          contentBase64: b64,
        })
        await refreshOverview()
        await openPrivatePdf(imported)
        setNotice(`PDF privado '${imported.title}' importado localmente (100% offline, nunca publicado).`)
      } else {
        const localView: PrivatePdfView = {
          id: `pdf-preview-${Date.now()}`,
          title,
          authorLabel: pdfAuthorInput.trim(),
          edition: pdfEditionInput.trim(),
          fileName: file.name,
          localStoragePath: '(armazenamento privado local)',
          sha256: 'preview-local',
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
        setPreviewPdfBlobs((prev) => ({ ...prev, [localView.id]: b64 }))
        setPrivatePdfs((prev) => [localView, ...prev])
        setActivePdfId(localView.id)
        setPdfPageInput(1)
        setPdfNotesDraft('')
        if (pdfViewerUrl) URL.revokeObjectURL(pdfViewerUrl)
        setPdfViewerUrl(base64ToBlobUrl(b64))
        setNotice(`PDF privado '${localView.title}' carregado localmente na sessão.`)
      }
      setPdfTitleInput('')
      setPdfAuthorInput('')
      setPdfEditionInput('')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function openPrivatePdf(pdf: PrivatePdfView) {
    setActivePdfId(pdf.id)
    setPdfPageInput(pdf.currentPage)
    setPdfNotesDraft(pdf.personalNotes)
    setError(null)
    try {
      const b64 = desktopAvailable
        ? await desktop.readPrivatePdfBase64(pdf.id)
        : previewPdfBlobs[pdf.id]
      if (pdfViewerUrl) URL.revokeObjectURL(pdfViewerUrl)
      if (b64) {
        setPdfViewerUrl(base64ToBlobUrl(b64))
      } else {
        setPdfViewerUrl(null)
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const activePdf = useMemo(
    () => privatePdfs.find((p) => p.id === activePdfId) ?? null,
    [privatePdfs, activePdfId],
  )

  async function handleSavePrivatePdfState(addBookmark = false) {
    if (!activePdf) return
    const nextBookmarks = addBookmark
      ? [
          ...activePdf.bookmarks,
          {
            page: Math.max(1, pdfPageInput),
            label: pdfBookmarkLabel.trim() || `Página ${pdfPageInput}`,
          },
        ]
      : activePdf.bookmarks
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.updatePrivatePdfState({
          pdfId: activePdf.id,
          currentPage: Math.max(1, pdfPageInput),
          bookmarks: nextBookmarks,
          personalNotes: pdfNotesDraft,
        })
        setPrivatePdfs((prev) => prev.map((p) => (p.id === updated.id ? updated : p)))
      } else {
        setPrivatePdfs((prev) =>
          prev.map((p) =>
            p.id === activePdf.id
              ? {
                  ...p,
                  currentPage: Math.max(1, pdfPageInput),
                  bookmarks: nextBookmarks,
                  personalNotes: pdfNotesDraft,
                }
              : p,
          ),
        )
      }
      if (addBookmark) setPdfBookmarkLabel('')
      setNotice('Estado privado do PDF (página, favoritos e notas) salvo localmente.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleAddPrivatePdfLink() {
    if (!activePdf || !pdfLinkTitle.trim() || !pdfLinkContent.trim()) return
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.addPrivatePdfLink({
          pdfId: activePdf.id,
          pageNumber: Math.max(1, pdfPageInput),
          linkKind: pdfLinkKind,
          title: pdfLinkTitle.trim(),
          content: pdfLinkContent.trim(),
        })
        setPrivatePdfs((prev) => prev.map((p) => (p.id === updated.id ? updated : p)))
      } else {
        setPrivatePdfs((prev) =>
          prev.map((p) =>
            p.id === activePdf.id
              ? {
                  ...p,
                  links: [
                    ...p.links,
                    {
                      id: Date.now(),
                      pdfId: activePdf.id,
                      pageNumber: Math.max(1, pdfPageInput),
                      linkKind: pdfLinkKind,
                      title: pdfLinkTitle.trim(),
                      content: pdfLinkContent.trim(),
                      validated: true,
                      createdAtMs: Date.now(),
                    },
                  ],
                }
              : p,
          ),
        )
      }
      setPdfLinkTitle('')
      setPdfLinkContent('')
      setNotice(`Associação (${pdfLinkKind.toUpperCase()}) vinculada à página ${pdfPageInput}.`)
    } catch (err) {
      setError(describeError(err))
    }
  }

  // --- Conversor de Notação ---
  async function handleConvertNotation() {
    if (!notationRaw.trim()) return
    setError(null)
    setNotice(null)
    try {
      const res = desktopAvailable
        ? await desktop.convertChessNotation({
            rawInput: notationRaw,
            sourceNotationKind: notationKind,
            pdfId: activePdf?.id ?? null,
            pageNumber: activePdf ? pdfPageInput : null,
            persist: true,
          })
        : convertNotationLocallyWithChessJs(notationRaw, notationKind)
      setNotationResult(res)
      setEditedPgnDraft(res.convertedPgn)
      setReviewerNotesDraft('')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleApproveNotation() {
    if (!notationResult) return
    setError(null)
    try {
      if (desktopAvailable && notationResult.id != null) {
        const approved = await desktop.approveNotationConversion(
          notationResult.id,
          editedPgnDraft,
          reviewerNotesDraft,
        )
        setNotationResult(approved)
      } else {
        setNotationResult({
          ...notationResult,
          convertedPgn: editedPgnDraft,
          requiresHumanReview: false,
          humanReviewed: true,
          reviewerNotes: reviewerNotesDraft,
        })
      }
      setNotice('Conversão revisada, revalidada e aprovada manualmente pelo revisor humano!')
    } catch (err) {
      setError(describeError(err))
    }
  }

  // --- Pipeline Editorial ---
  async function handleEditorialPgnFileUpload(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file) return
    const text = await file.text()
    setEdPgnBatch(text)
    setNotice(`Arquivo PGN '${file.name}' carregado no editor do pipeline editorial (pronto para validação).`)
  }

  async function handleRunEditorialImport() {
    setError(null)
    setNotice(null)
    setEdReport(null)
    const payload = {
      packageId: edPkgId,
      title: edTitle,
      version: edVersion,
      origin: edOrigin,
      author: edAuthor,
      edition: edEdition,
      license: edLicense,
      jurisdictionNote: edJurisdiction,
      distributionPermission: edPermission,
      targetCollectionId: edTargetCollection,
      commentaryAuthor: edCommentaryAuthor,
      pgnBatch: edPgnBatch,
      containsPrivatePdf: edContainsPrivatePdf,
      containsProtectedBookText: edContainsProtectedBook,
    }
    try {
      const rep = desktopAvailable
        ? await desktop.importEditorialPgnBatch(payload)
        : previewAuditEditorialManifest(payload)
      setEdReport(rep)
      if (desktopAvailable) await refreshOverview()
      setNotice(
        `Pacote '${rep.package.packageId}' processado: ${rep.gamesValidated} validada(s), ${rep.gamesImported} importada(s), ${rep.gamesRejected} rejeitada(s).`,
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handlePublishEditorial(pkgId: string) {
    setError(null)
    try {
      if (desktopAvailable) {
        const pub = await desktop.publishEditorialPackage(pkgId)
        await refreshOverview()
        setNotice(`Pacote '${pub.packageId}' publicado na ChessForge Library!`)
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  return (
    <section className="cf-library" aria-label="ChessForge Library">
      <div className="edu-card oa-hero">
        <div className="oa-hero-head">
          <div>
            <h2>ChessForge Library</h2>
            <p className="muted">
              Biblioteca enxadrística profissional: acervo histórico curado dos 12 grandes mestres,
              14 livros de referência (respeitando direitos autorais), estudos clássicos, Biblioteca
              Privada de PDFs locais e pipeline editorial com manifesto de procedência.
            </p>
          </div>
          {overview && (
            <div className="oa-hero-metrics">
              <div className="oa-kpi">
                <strong>
                  {overview.publishedHistoricalGames} / {overview.editorialGoalGames}
                </strong>
                <span>Meta histórica</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.playersCount}</strong>
                <span>Grandes Mestres</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.referenceBooksCount}</strong>
                <span>Livros referência</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.studiesCount}</strong>
                <span>Estudos clássicos</span>
              </div>
              <div className="oa-kpi">
                <strong>{privatePdfs.length}</strong>
                <span>PDFs privados</span>
              </div>
            </div>
          )}
        </div>
        {overview && (
          <div className="oa-uncertainty-note">
            <strong>Proveniência & Fontes Abertas:</strong> {overview.openSourcesPolicyNote}
          </div>
        )}
      </div>

      <div className="edu-subtabs" role="tablist" aria-label="Seções do ChessForge Library">
        <button
          type="button"
          role="tab"
          aria-selected={section === 'archive'}
          className={section === 'archive' ? 'control accent' : 'control subtle'}
          onClick={() => setSection('archive')}
        >
          Acervo Histórico & Estudos
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === 'books'}
          className={section === 'books' ? 'control accent' : 'control subtle'}
          onClick={() => {
            setQuery('')
            setSection('books')
          }}
        >
          Livros de Referência (14)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === 'private_pdfs'}
          className={section === 'private_pdfs' ? 'control accent' : 'control subtle'}
          onClick={() => setSection('private_pdfs')}
        >
          Biblioteca Privada (PDFs)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === 'notation'}
          className={section === 'notation' ? 'control accent' : 'control subtle'}
          onClick={() => setSection('notation')}
        >
          Conversor de Notação
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={section === 'editorial'}
          className={section === 'editorial' ? 'control accent' : 'control subtle'}
          onClick={() => setSection('editorial')}
        >
          Pipeline Editorial
        </button>
      </div>

      {error && (
        <div className="edu-card oa-check-err" role="alert">
          {error}
        </div>
      )}
      {notice && <div className="edu-card oa-check-ok">{notice}</div>}
      {loading && !overview && <div className="edu-card muted">Carregando ChessForge Library…</div>}

      {/* SEÇÃO 1: ACERVO HISTÓRICO & ESTUDOS */}
      {section === 'archive' && overview && (
        <div className="oa-catalog-shell">
          {!selectedGameId ? (
            <>
              <div className="edu-card">
                <div className="oa-form-row" style={{ marginTop: 0 }}>
                  <label>
                    Pesquisar partidas, jogadores, torneios, temas ou ECO
                    <input
                      type="search"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder="Ex.: Fischer, Capablanca, Carlsen, Ópera, AVRO, C98, sacrifício…"
                    />
                  </label>
                  <label>
                    Filtrar por Grande Mestre prioritário
                    <select value={playerSlug} onChange={(e) => setPlayerSlug(e.target.value)}>
                      <option value="">Todos os 12 Grandes Mestres</option>
                      {overview.players.map((p) => (
                        <option key={p.slug} value={p.slug}>
                          {p.fullName} ({p.availableGamesCount}/{p.targetGamesGoal})
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="oa-checkbox-inline">
                    <input
                      type="checkbox"
                      checked={onlyFavorites}
                      onChange={(e) => setOnlyFavorites(e.target.checked)}
                    />
                    Apenas favoritos ({overview.favoritesCount})
                  </label>
                </div>

                <div className="oa-level-tabs" style={{ marginTop: '0.65rem' }}>
                  <button
                    type="button"
                    className={archiveSub === 'games' ? 'control accent' : 'control subtle'}
                    onClick={() => setArchiveSub('games')}
                  >
                    Partidas Históricas ({overview.games.length})
                  </button>
                  <button
                    type="button"
                    className={archiveSub === 'players' ? 'control accent' : 'control subtle'}
                    onClick={() => setArchiveSub('players')}
                  >
                    12 Grandes Mestres & Meta 825
                  </button>
                  <button
                    type="button"
                    className={archiveSub === 'collections' ? 'control accent' : 'control subtle'}
                    onClick={() => setArchiveSub('collections')}
                  >
                    Coleções, Torneios & Autores
                  </button>
                  <button
                    type="button"
                    className={archiveSub === 'studies_exercises' ? 'control accent' : 'control subtle'}
                    onClick={() => setArchiveSub('studies_exercises')}
                  >
                    Estudos ({overview.studiesCount}), Exercícios & Diagramas
                  </button>
                </div>
              </div>

              {archiveSub === 'games' && (
                <div className="oa-grid">
                  {overview.games.map((g) => (
                    <article key={g.id} className="edu-card oa-card">
                      <div className="oa-card-meta">
                        <span>{g.event}</span> · <span>{g.dateStr}</span> · <span>ECO {g.eco}</span> ·{' '}
                        <strong>{g.result}</strong>
                      </div>
                      <h3>{g.title}</h3>
                      <p className="oa-card-summary">
                        {g.openingName} · {Math.ceil(g.plyCount / 2)} lances · Comentários:{' '}
                        <strong>{g.commentaryAuthor}</strong>
                      </p>
                      <div className="oa-subvariant-tags">
                        <span className="tag-chip">
                          {PERMISSION_LABELS[g.provenance.distributionPermission] ??
                            g.provenance.distributionPermission}
                        </span>
                        <span className="tag-chip">Progresso: {g.progressPct.toFixed(0)}%</span>
                        {g.themes.slice(0, 3).map((t) => (
                          <span key={t} className="tag-chip">
                            #{t}
                          </span>
                        ))}
                      </div>
                      <div className="oa-ex-controls">
                        <button
                          type="button"
                          className="control accent"
                          onClick={() => void openGame(g.id)}
                        >
                          Estudar partida interativamente
                        </button>
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => void handleToggleFavorite('game', g.id)}
                        >
                          {g.isFavorite ? '★ Favorita' : '☆ Favoritar'}
                        </button>
                      </div>
                    </article>
                  ))}
                </div>
              )}

              {archiveSub === 'players' && (
                <div className="oa-grid">
                  {overview.players.map((p) => (
                    <article key={p.slug} className="edu-card oa-card">
                      <div className="oa-card-meta">
                        #{p.priorityRank} · {p.nationality} · {p.era}
                      </div>
                      <h3>{p.fullName}</h3>
                      <p className="oa-card-summary">{p.styleSummary}</p>
                      <div className="oa-subvariant-tags">
                        <span className="tag-chip">{p.worldChampionYears}</span>
                        <span className="tag-chip">
                          Acervo atual: {p.availableGamesCount} / Meta: {p.targetGamesGoal}
                        </span>
                      </div>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => {
                          setPlayerSlug(p.slug)
                          setArchiveSub('games')
                        }}
                      >
                        Ver partidas de {p.fullName}
                      </button>
                    </article>
                  ))}
                </div>
              )}

              {archiveSub === 'collections' && (
                <div className="oa-two-col">
                  <div className="edu-card">
                    <h3>Coleções ({overview.collections.length})</h3>
                    <div className="oa-variant-list">
                      {overview.collections.map((c) => (
                        <div key={c.id} className="oa-variant-row">
                          <div>
                            <strong>{c.title}</strong> ({c.actualGamesCount}
                            {c.targetGamesGoal > 0 ? ` / meta ${c.targetGamesGoal}` : ''})
                            <p className="muted" style={{ fontSize: '0.82rem', margin: '0.2rem 0' }}>
                              {c.description}
                            </p>
                            <div className="oa-card-meta">
                              Origem: {c.provenance.origin} · Licença: {c.provenance.license}
                            </div>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                  <div className="edu-card">
                    <h3>Torneios Históricos ({overview.tournaments.length}) & Autores ({overview.authors.length})</h3>
                    <div className="oa-variant-list">
                      {overview.tournaments.map((t) => (
                        <div key={t.slug} className="oa-variant-row">
                          <div>
                            <strong>{t.name}</strong> ({t.location}, {t.year})
                            <p className="muted" style={{ fontSize: '0.82rem', margin: '0.2rem 0' }}>
                              {t.historicalContext}
                            </p>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              {archiveSub === 'studies_exercises' && (
                <div className="oa-catalog-shell">
                  <div className="oa-grid">
                    {overview.studies.map((st) => (
                      <article key={st.id} className="edu-card oa-card">
                        <div className="oa-card-meta">
                          Estudo Clássico · {st.composer} ({st.year}) · {st.publication}
                        </div>
                        <h3>{st.title}</h3>
                        <p className="oa-card-summary">{st.commentaryOriginal}</p>
                        <div className="oa-pgn-chip">Solução: {st.solutionSan.join(' ')}</div>
                        <div className="oa-ex-controls">
                          <button
                            type="button"
                            className="control accent"
                            onClick={() => onOpenFenInAnalysis(st.fen)}
                          >
                            Explorar na Análise
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => void handleToggleFavorite('study', st.id)}
                          >
                            {st.isFavorite ? '★ Favorito' : '☆ Favoritar'}
                          </button>
                        </div>
                      </article>
                    ))}
                  </div>
                  <div className="edu-card">
                    <h3>Exercícios Derivados ({overview.exercises.length}) & Diagramas ({overview.diagrams.length})</h3>
                    <div className="oa-variant-list">
                      {overview.exercises.map((ex) => (
                        <div key={ex.id} className="oa-variant-row">
                          <div>
                            <strong>{ex.title}</strong>
                            <p className="muted" style={{ fontSize: '0.84rem', margin: '0.2rem 0' }}>
                              {ex.prompt} (Resposta verificada: {ex.bestMoveSan})
                            </p>
                          </div>
                          <div className="oa-ex-controls">
                            <button
                              type="button"
                              className="control subtle"
                              onClick={() => onOpenFenInAnalysis(ex.fen)}
                            >
                              Abrir diagrama na Análise
                            </button>
                            <button
                              type="button"
                              className="control accent"
                              onClick={() => void openGame(ex.sourceId)}
                            >
                              Ir para partida
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              )}
            </>
          ) : (
            /* ESTUDO INTERATIVO DE PARTIDA COMENTADA */
            <div className="oa-course-view">
              <div className="edu-card">
                <div className="oa-course-actions">
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => {
                      setSelectedGameId(null)
                      setGameDetail(null)
                    }}
                  >
                    ← Voltar ao Acervo
                  </button>
                  {gameDetail && (
                    <>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => void handleToggleFavorite('game', gameDetail.summary.id)}
                      >
                        {gameDetail.summary.isFavorite ? '★ Favorita' : '☆ Favoritar'}
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => onOpenPgnInAnalysis(gameDetail.pgn)}
                      >
                        Abrir na Análise
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => void handleExportGamePgn()}
                        disabled={!gameDetail.summary.canExportPgn}
                      >
                        Exportar PGN (com licença)
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => void handleSaveGameProgress('completed')}
                      >
                        Marcar estudo concluído
                      </button>
                    </>
                  )}
                </div>

                {gameDetail && (
                  <>
                    <h2 style={{ marginTop: '0.65rem' }}>{gameDetail.summary.title}</h2>
                    <div className="oa-theory-meta">
                      <span className="tag-chip">
                        {gameDetail.summary.white} vs. {gameDetail.summary.black} ({gameDetail.summary.result})
                      </span>
                      <span className="tag-chip">
                        {gameDetail.summary.event} · {gameDetail.summary.site} · {gameDetail.summary.dateStr}
                      </span>
                      <span className="tag-chip">
                        ECO {gameDetail.summary.eco} — {gameDetail.summary.openingName}
                      </span>
                      <span className="tag-chip">
                        Comentários: {gameDetail.summary.commentaryAuthor}
                      </span>
                      <span className="tag-chip">
                        Permissão:{' '}
                        {PERMISSION_LABELS[gameDetail.summary.provenance.distributionPermission] ??
                          gameDetail.summary.provenance.distributionPermission}
                      </span>
                    </div>

                    <p style={{ marginTop: '0.5rem' }}>{gameDetail.historicalContext}</p>
                    <p className="muted" style={{ fontSize: '0.82rem' }}>
                      <strong>Origem:</strong> {gameDetail.summary.provenance.origin} ·{' '}
                      <strong>Licença:</strong> {gameDetail.summary.provenance.license}
                    </p>

                    <div className="oa-course-main-grid" style={{ marginTop: '0.75rem' }}>
                      <div className="oa-board-frame">
                        <div className="oa-board-caption">
                          Meio-lance {ply} / {gameDetail.movesSan.length}{' '}
                          {guessMode ? '· MODO ADIVINHE O LANCE ATIVO' : ''}
                        </div>
                        <Board
                          position={safeChess(currentFen)}
                          flipped={flipped}
                          editable={guessMode}
                          onMove={handleBoardMoveInGame}
                        />
                        <div className="oa-ex-controls" style={{ marginTop: '0.5rem' }}>
                          <button type="button" className="control subtle" onClick={() => setPly(0)}>
                            |&lt;
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => setPly((p) => Math.max(0, p - 1))}
                          >
                            ←
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() =>
                              setPly((p) => Math.min(gameDetail.movesSan.length, p + 1))
                            }
                          >
                            →
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => setPly(gameDetail.movesSan.length)}
                          >
                            &gt;|
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => setFlipped((f) => !f)}
                          >
                            Inverter
                          </button>
                          <button
                            type="button"
                            className="control accent"
                            disabled={sfBusy}
                            onClick={() => void handleRunStockfishOnCurrentPly()}
                          >
                            {sfBusy ? 'Avaliando…' : 'Avaliar Stockfish'}
                          </button>
                        </div>

                        {sfEval && (
                          <div className="oa-level-card" style={{ marginTop: '0.5rem' }}>
                            <strong>Stockfish ({sfEval.engine}):</strong>{' '}
                            {sfEval.lines[0]
                              ? `Prof. ${sfEval.lines[0].depth} · Melhor: ${sfEval.lines[0].pv.slice(0, 6).join(' ')}`
                              : 'Sem linhas retornadas'}
                          </div>
                        )}

                        {/* Adicionar ao Repertório */}
                        <div className="oa-level-card" style={{ marginTop: '0.55rem' }}>
                          <strong>Adicionar abertura ao Repertório</strong>
                          <div className="oa-form-row" style={{ marginTop: '0.35rem' }}>
                            {repertoires.length > 0 && (
                              <select
                                value={targetRepertoireId}
                                onChange={(e) => setTargetRepertoireId(Number(e.target.value))}
                                aria-label="Repertório de destino"
                              >
                                {repertoires.map((r) => (
                                  <option key={r.id} value={r.id}>
                                    {r.name} ({r.color === 'white' ? 'Brancas' : 'Pretas'})
                                  </option>
                                ))}
                              </select>
                            )}
                            <button
                              type="button"
                              className="control subtle"
                              onClick={() => void handleAddOpeningToRepertoire()}
                            >
                              Adicionar ao repertório
                            </button>
                          </div>
                        </div>
                      </div>

                      <div className="oa-content-col">
                        {/* Navegação lance a lance */}
                        <div className="oa-level-card">
                          <h4>Lances verificados (clique para navegar)</h4>
                          <div className="oa-subvariant-tags">
                            {gameDetail.movesSan.map((san, idx) => {
                              const p1 = idx + 1
                              const isCrit = gameDetail.criticalMoments.some((m) => m.ply === p1)
                              return (
                                <button
                                  key={p1}
                                  type="button"
                                  className={
                                    ply === p1
                                      ? 'control accent'
                                      : isCrit
                                        ? 'tag-chip oa-check-ok'
                                        : 'tag-chip'
                                  }
                                  onClick={() => {
                                    setGuessMode(false)
                                    setPly(p1)
                                  }}
                                >
                                  {idx % 2 === 0 ? `${Math.floor(idx / 2) + 1}. ` : ''}
                                  {san}
                                  {isCrit ? ' ★' : ''}
                                </button>
                              )
                            })}
                          </div>
                        </div>

                        {/* Momentos Críticos + Adivinhe o Lance */}
                        {gameDetail.criticalMoments.map((cm) => (
                          <div key={cm.ply} className="oa-level-card">
                            <h4>Momento Crítico: {cm.title}</h4>
                            <div className="oa-ex-controls">
                              <button
                                type="button"
                                className="control accent"
                                onClick={() => {
                                  setPly(Math.max(0, cm.ply - 1))
                                  setGuessMode(true)
                                  setGuessResult(null)
                                }}
                              >
                                Jogar Modo Adivinhe o Lance (ply {cm.ply})
                              </button>
                              <button
                                type="button"
                                className="control subtle"
                                onClick={() => {
                                  setGuessMode(false)
                                  setPly(cm.ply)
                                }}
                              >
                                Ver lance histórico ({cm.moveSan})
                              </button>
                            </div>
                            {guessMode && (
                              <div className="oa-form-row">
                                <label>
                                  Seu palpite (SAN/UCI ou mova no tabuleiro)
                                  <input
                                    type="text"
                                    value={guessInput}
                                    onChange={(e) => setGuessInput(e.target.value)}
                                    placeholder="Ex.: Qb8+, Ba3, Rxc3 ou b3b8"
                                  />
                                </label>
                                <button
                                  type="button"
                                  className="control accent"
                                  onClick={() => void handleGuessMove(guessInput)}
                                >
                                  Verificar palpite
                                </button>
                              </div>
                            )}
                            {guessResult && (
                              <div
                                className={guessResult.matchedMaster ? 'oa-check-ok' : 'oa-check-err'}
                                style={{ marginTop: '0.4rem' }}
                              >
                                <strong>{guessResult.verdictLabel}</strong> ({guessResult.playedMoveSan}{' '}
                                · Mestre: {guessResult.masterMoveSan}) —{' '}
                                {guessResult.explanationOriginal}
                              </div>
                            )}
                          </div>
                        ))}

                        {/* Planos & Variantes Alternativas */}
                        <div className="oa-two-col">
                          <div className="oa-level-card">
                            <h4>Planos Estratégicos</h4>
                            <ul>
                              {gameDetail.plans.map((p, idx) => (
                                <li key={idx}>{p}</li>
                              ))}
                            </ul>
                          </div>
                          <div className="oa-level-card">
                            <h4>Variantes Alternativas</h4>
                            {gameDetail.variations.map((v, idx) => (
                              <div key={idx}>
                                <strong>{v.label}</strong>
                                <div className="oa-pgn-chip">{v.movesSan}</div>
                                <p className="muted" style={{ fontSize: '0.82rem' }}>
                                  {v.noteOriginal}
                                </p>
                              </div>
                            ))}
                          </div>
                        </div>

                        {/* Referências Cruzadas */}
                        {gameDetail.crossRefs.length > 0 && (
                          <div className="oa-level-card">
                            <h4>Referências Cruzadas</h4>
                            <div className="oa-subvariant-tags">
                              {gameDetail.crossRefs.map((cr, idx) => (
                                <button
                                  key={idx}
                                  type="button"
                                  className="control subtle"
                                  onClick={() => {
                                    if (cr.toKind === 'book') setSection('books')
                                    else if (cr.toKind === 'openings') onOpenOpenings()
                                    else if (cr.toKind === 'strategy_academy') onOpenStrategy()
                                    else if (cr.toKind === 'endgames') onOpenEndgames()
                                    else if (cr.toKind === 'tactics') onOpenTactics()
                                  }}
                                >
                                  {cr.relationLabel}: {cr.toId}
                                </button>
                              ))}
                            </div>
                          </div>
                        )}

                        {/* Comentários Originais + Próprios do Usuário */}
                        <div className="oa-level-card">
                          <h4>Comentários (Autoria Explícita)</h4>
                          {gameDetail.comments.map((c) => (
                            <div key={c.id} style={{ borderBottom: '1px solid var(--line)', paddingBottom: '0.4rem' }}>
                              <div className="oa-card-meta">
                                <strong>{c.authorLabel}</strong> · Meio-lance {c.ply}
                              </div>
                              <p style={{ margin: '0.2rem 0' }}>{c.body}</p>
                              {c.variationSan && <div className="oa-pgn-chip">{c.variationSan}</div>}
                            </div>
                          ))}
                          <div className="oa-editorial-inputs">
                            <label>
                              Adicionar comentário pessoal no meio-lance {ply}
                              <textarea
                                rows={2}
                                value={newCommentBody}
                                onChange={(e) => setNewCommentBody(e.target.value)}
                                placeholder="Anote seu plano, dúvida ou avaliação pessoal para este lance…"
                              />
                            </label>
                            <label>
                              Variante pessoal opcional (SAN)
                              <input
                                type="text"
                                value={newCommentVar}
                                onChange={(e) => setNewCommentVar(e.target.value)}
                                placeholder="Ex.: 16. Rd3 Qe7"
                              />
                            </label>
                            <button
                              type="button"
                              className="control subtle"
                              disabled={!newCommentBody.trim()}
                              onClick={() => void handleAddPersonalComment()}
                            >
                              Salvar comentário próprio
                            </button>
                          </div>
                        </div>
                      </div>
                    </div>
                  </>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* SEÇÃO 2: LIVROS DE REFERÊNCIA (14 OBRAS) */}
      {section === 'books' && overview && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Livros de Referência Bibliográfica (14 Obras Clássicas e Modernas)</h3>
            <p className="muted">
              O ChessForge respeita integralmente direitos autorais: obras comerciais contêm apenas
              ficha bibliográfica, resumo pedagógico original e espaço para anotações pessoais. Obras
              abertas do Project Gutenberg (#33870 e #5614) exibem alertas explícitos sobre
              jurisdições e direitos de traduções/edições.
            </p>
            <div className="oa-form-row">
              <label>
                Buscar livro de referência ou autor
                <input
                  type="search"
                  value={bookQuery}
                  onChange={(e) => setBookQuery(e.target.value)}
                  placeholder="Ex.: Fischer, Capablanca, Dvoretsky, Woodpecker, Gutenberg…"
                />
              </label>
            </div>
          </div>
          <div className="oa-grid">
            {overview.referenceBooks
              .filter(
                (b) =>
                  !bookQuery.trim() ||
                  `${b.title} ${b.authorName} ${b.pedagogicalSummary} ${b.isbnOrRef}`
                    .toLowerCase()
                    .includes(bookQuery.trim().toLowerCase()),
              )
              .map((b) => (
              <article key={b.slug} className="edu-card oa-card">
                <div className="oa-card-meta">
                  {b.authorName} ({b.firstPublishedYear}) · {b.edition}
                </div>
                <h3>{b.title}</h3>
                <p className="oa-card-summary">{b.pedagogicalSummary}</p>
                <div className="oa-subvariant-tags">
                  <span className="tag-chip">
                    {PERMISSION_LABELS[b.provenance.distributionPermission] ??
                      b.provenance.distributionPermission}
                  </span>
                  <span className="tag-chip">{b.isbnOrRef}</span>
                </div>
                <p className="muted" style={{ fontSize: '0.8rem' }}>
                  <strong>Licença & Jurisdição:</strong> {b.provenance.jurisdictionNote}
                </p>
                {b.openSourceUrl && (
                  <a
                    href={b.openSourceUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="oa-pgn-chip"
                  >
                    Fonte aberta oficial: {b.openSourceUrl}
                  </a>
                )}
                <div className="oa-form-row">
                  <label>
                    Notas pessoais sobre a obra
                    <input
                      type="text"
                      value={bookNotesDraft[b.slug] ?? b.personalNotes}
                      onChange={(e) =>
                        setBookNotesDraft((prev) => ({ ...prev, [b.slug]: e.target.value }))
                      }
                      placeholder="Capítulos estudados, ideias ou páginas marcadas…"
                    />
                  </label>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => void handleSaveBookProgress(b.slug, 'reading')}
                  >
                    Salvar nota
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => void handleToggleFavorite('book', b.slug)}
                  >
                    {b.isFavorite ? '★' : '☆'}
                  </button>
                </div>
              </article>
            ))}
          </div>
        </div>
      )}

      {/* SEÇÃO 3: BIBLIOTECA PRIVADA DE PDFs */}
      {section === 'private_pdfs' && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Biblioteca Privada de PDFs (100% Local)</h3>
            <div className="oa-uncertainty-note">
              <strong>Privacidade & Direitos Autorais:</strong> seus PDFs ficam armazenados{' '}
              <strong>exclusivamente no dispositivo local</strong>, nunca são enviados a servidores
              externos e são bloqueados automaticamente contra publicação acidental. O ChessForge{' '}
              <strong>não contorna DRM nem PDFs criptografados (/Encrypt)</strong>.
            </div>

            <div className="oa-form-row">
              <label>
                Título do livro/apostila privada
                <input
                  type="text"
                  value={pdfTitleInput}
                  onChange={(e) => setPdfTitleInput(e.target.value)}
                  placeholder="Ex.: Apostila Pessoal de Finais"
                />
              </label>
              <label>
                Autor
                <input
                  type="text"
                  value={pdfAuthorInput}
                  onChange={(e) => setPdfAuthorInput(e.target.value)}
                  placeholder="Opcional"
                />
              </label>
              <label>
                Edição
                <input
                  type="text"
                  value={pdfEditionInput}
                  onChange={(e) => setPdfEditionInput(e.target.value)}
                  placeholder="Opcional"
                />
              </label>
              <label>
                Importar PDF local (sem DRM)
                <input
                  type="file"
                  accept="application/pdf,.pdf"
                  onChange={(e) => void handlePrivatePdfFileSelected(e)}
                />
              </label>
            </div>
          </div>

          <div className="oa-two-col">
            <div className="edu-card">
              <h4>Seus PDFs Privados Locais ({privatePdfs.length})</h4>
              {privatePdfs.length === 0 ? (
                <p className="muted">
                  Nenhum PDF privado importado ainda. Selecione um arquivo PDF local acima para
                  visualizar, marcar páginas e associar PGNs, FENs e exercícios pessoais.
                </p>
              ) : (
                <div className="oa-variant-list">
                  {privatePdfs.map((pdf) => (
                    <div key={pdf.id} className="oa-variant-row">
                      <div>
                        <strong>{pdf.title}</strong> ({pdf.fileName})
                        <div className="oa-card-meta">
                          Privado local · Página {pdf.currentPage}
                          {pdf.pageCount ? ` / ~${pdf.pageCount}` : ''} · {pdf.links.length} vínculo(s)
                        </div>
                      </div>
                      <div className="oa-ex-controls">
                        <button
                          type="button"
                          className="control accent"
                          onClick={() => void openPrivatePdf(pdf)}
                        >
                          Abrir
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {activePdf && (
              <div className="edu-card">
                <h4>
                  {activePdf.title} <span className="tag-chip">Privado local</span>
                </h4>
                {pdfViewerUrl && (
                  <iframe
                    title={`Visualizador PDF local: ${activePdf.title}`}
                    src={pdfViewerUrl}
                    style={{ width: '100%', height: '320px', border: '1px solid var(--line)', borderRadius: '8px' }}
                  />
                )}
                <div className="oa-form-row">
                  <label>
                    Página atual
                    <input
                      type="number"
                      min={1}
                      value={pdfPageInput}
                      onChange={(e) => setPdfPageInput(Number(e.target.value) || 1)}
                    />
                  </label>
                  <label>
                    Marcador de página
                    <input
                      type="text"
                      value={pdfBookmarkLabel}
                      onChange={(e) => setPdfBookmarkLabel(e.target.value)}
                      placeholder="Ex.: Capítulo 3 — Lucena"
                    />
                  </label>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => void handleSavePrivatePdfState(true)}
                  >
                    + Marcar página
                  </button>
                </div>

                {activePdf.bookmarks.length > 0 && (
                  <div className="oa-subvariant-tags" style={{ marginTop: '0.5rem' }}>
                    {activePdf.bookmarks.map((bm, i) => (
                      <button
                        key={i}
                        type="button"
                        className="tag-chip"
                        onClick={() => setPdfPageInput(bm.page)}
                      >
                        p.{bm.page} — {bm.label}
                      </button>
                    ))}
                  </div>
                )}

                <label className="oa-notes-label">
                  Notas pessoais deste PDF (armazenadas localmente)
                  <textarea
                    rows={2}
                    value={pdfNotesDraft}
                    onChange={(e) => setPdfNotesDraft(e.target.value)}
                  />
                </label>
                <button
                  type="button"
                  className="control subtle"
                  onClick={() => void handleSavePrivatePdfState(false)}
                >
                  Salvar notas do PDF
                </button>

                <div className="oa-level-card" style={{ marginTop: '0.75rem' }}>
                  <strong>Associar PGN, FEN ou Exercício à página {pdfPageInput}</strong>
                  <div className="oa-form-row">
                    <select
                      value={pdfLinkKind}
                      onChange={(e) =>
                        setPdfLinkKind(e.target.value as 'pgn' | 'fen' | 'exercise' | 'note')
                      }
                      aria-label="Tipo de vínculo ao PDF"
                    >
                      <option value="pgn">PGN (preferencial)</option>
                      <option value="fen">Diagrama FEN</option>
                      <option value="exercise">Exercício pessoal</option>
                      <option value="note">Nota de página</option>
                    </select>
                    <input
                      type="text"
                      value={pdfLinkTitle}
                      onChange={(e) => setPdfLinkTitle(e.target.value)}
                      placeholder="Título da posição / partida"
                    />
                  </div>
                  <textarea
                    rows={2}
                    style={{ width: '100%', marginTop: '0.4rem' }}
                    value={pdfLinkContent}
                    onChange={(e) => setPdfLinkContent(e.target.value)}
                    placeholder="Cole o PGN ou FEN (validado via cozy-chess)…"
                  />
                  <button
                    type="button"
                    className="control accent"
                    style={{ marginTop: '0.4rem' }}
                    onClick={() => void handleAddPrivatePdfLink()}
                  >
                    Vincular à página {pdfPageInput}
                  </button>

                  {activePdf.links.map((lk) => (
                    <div key={lk.id} className="oa-variant-row" style={{ marginTop: '0.4rem' }}>
                      <div>
                        <strong>
                          p.{lk.pageNumber} [{lk.linkKind.toUpperCase()}] {lk.title}
                        </strong>
                        <div className="oa-pgn-chip">{lk.content}</div>
                      </div>
                      {lk.linkKind === 'fen' && (
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => onOpenFenInAnalysis(lk.content)}
                        >
                          Abrir FEN
                        </button>
                      )}
                      {lk.linkKind === 'pgn' && (
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => onOpenPgnInAnalysis(lk.content)}
                        >
                          Abrir PGN
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* SEÇÃO 4: CONVERSOR DE NOTAÇÃO COM REVISÃO HUMANA */}
      {section === 'notation' && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Conversor de Notação Enxadrística (Algébrica, Descritiva Histórica & Diagramas)</h3>
            <div className="oa-uncertainty-note">{PGN_PREFERENCE_NOTICE_TS}</div>
            <div className="oa-form-row">
              <label>
                Formato de origem
                <select
                  value={notationKind}
                  onChange={(e) =>
                    setNotationKind(
                      e.target.value as
                        | 'algebraic_pgn'
                        | 'descriptive_english'
                        | 'descriptive_portuguese'
                        | 'mixed_text_extract',
                    )
                  }
                >
                  <option value="descriptive_english">
                    Notação Descritiva Histórica (Inglês — ex.: P-K4, Kt-KB3, B-B4, O-O)
                  </option>
                  <option value="descriptive_portuguese">
                    Notação Descritiva Histórica (Português — ex.: P-4R, C-3BR, B-4BD)
                  </option>
                  <option value="algebraic_pgn">
                    Notação Algébrica / Figurinhas Unicode / Português (♘f3, Cxd4, {'{comentários}'})
                  </option>
                  <option value="mixed_text_extract">
                    Extração Mista com Diagramas FEN & Variantes
                  </option>
                </select>
              </label>
            </div>
            <label className="oa-notes-label">
              Texto ou notação de origem
              <textarea
                rows={4}
                value={notationRaw}
                onChange={(e) => setNotationRaw(e.target.value)}
                placeholder="Cole notação descritiva (1. P-K4 P-K4 2. Kt-KB3...), algébrica, figurinhas ou diagramas FEN…"
              />
            </label>
            <button
              type="button"
              className="control accent"
              onClick={() => void handleConvertNotation()}
            >
              Converter e validar via motor de regras
            </button>

            {notationResult && (
              <div className="oa-level-card" style={{ marginTop: '0.85rem' }}>
                <div className="oa-theory-meta">
                  <span className={notationResult.humanReviewed ? 'oa-check-ok' : 'tag-chip'}>
                    {notationResult.humanReviewed
                      ? '✓ Revisado e aprovado por humano'
                      : '⚠ Aguardando revisão humana obrigatória'}
                  </span>
                  <span className="tag-chip">{notationResult.movesSan.length} meios-lances válidos</span>
                </div>
                {notationResult.warnings.length > 0 && (
                  <ul className="oa-check-err">
                    {notationResult.warnings.map((w, i) => (
                      <li key={i}>{w}</li>
                    ))}
                  </ul>
                )}
                <label className="oa-notes-label">
                  PGN convertido (edite/confira antes de aprovar)
                  <textarea
                    rows={3}
                    value={editedPgnDraft}
                    onChange={(e) => setEditedPgnDraft(e.target.value)}
                  />
                </label>
                <div className="oa-form-row">
                  <label>
                    Notas do revisor humano
                    <input
                      type="text"
                      value={reviewerNotesDraft}
                      onChange={(e) => setReviewerNotesDraft(e.target.value)}
                      placeholder="Ex.: Conferido com a edição original de 1921."
                    />
                  </label>
                  <button
                    type="button"
                    className="control accent"
                    onClick={() => void handleApproveNotation()}
                  >
                    Aprovar após revisão humana
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => onOpenPgnInAnalysis(editedPgnDraft)}
                  >
                    Abrir na Análise
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* SEÇÃO 5: PIPELINE EDITORIAL & MANIFESTOS (PREPARADO PARA ARQUIVOS FUTUROS) */}
      {section === 'editorial' && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Pipeline Editorial — Importação, Validação, Manifesto & Bloqueio de Vazamento</h3>
            <p className="muted">
              Pronto para receber lotes de arquivos PGN autorizados rumo à meta editorial de ~825
              partidas históricas. Bloqueia automaticamente qualquer PDF privado, conteúdo protegido
              de livro comercial ou atribuição falsa de comentários a jogadores históricos.
            </p>

            <div className="oa-form-row">
              <label>
                ID do Pacote
                <input type="text" value={edPkgId} onChange={(e) => setEdPkgId(e.target.value)} />
              </label>
              <label>
                Título do Pacote
                <input type="text" value={edTitle} onChange={(e) => setEdTitle(e.target.value)} />
              </label>
              <label>
                Versão
                <input type="text" value={edVersion} onChange={(e) => setEdVersion(e.target.value)} />
              </label>
              <label>
                Coleção de Destino
                <select
                  value={edTargetCollection}
                  onChange={(e) => setEdTargetCollection(e.target.value)}
                >
                  {overview?.collections.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.title}
                    </option>
                  ))}
                </select>
              </label>
            </div>

            <div className="oa-form-row">
              <label>
                Origem (obrigatório)
                <input type="text" value={edOrigin} onChange={(e) => setEdOrigin(e.target.value)} />
              </label>
              <label>
                Autoria do Pacote
                <input type="text" value={edAuthor} onChange={(e) => setEdAuthor(e.target.value)} />
              </label>
              <label>
                Edição
                <input type="text" value={edEdition} onChange={(e) => setEdEdition(e.target.value)} />
              </label>
              <label>
                Licença (obrigatório)
                <input type="text" value={edLicense} onChange={(e) => setEdLicense(e.target.value)} />
              </label>
            </div>

            <div className="oa-form-row">
              <label>
                Permissão de Distribuição
                <select value={edPermission} onChange={(e) => setEdPermission(e.target.value)}>
                  <option value="public_open">Público aberto (CC0 / Domínio público)</option>
                  <option value="public_with_attribution">Público com atribuição</option>
                  <option value="reference_metadata_only">Somente metadados bibliográficos</option>
                  <option value="private_local_only">
                    Privado local (BLOQUEADO para distribuição pública)
                  </option>
                  <option value="restricted_no_redistribution">
                    Restrito sem redistribuição (BLOQUEADO)
                  </option>
                </select>
              </label>
              <label>
                Autoria dos Comentários
                <input
                  type="text"
                  value={edCommentaryAuthor}
                  onChange={(e) => setEdCommentaryAuthor(e.target.value)}
                />
              </label>
              <label>
                Nota de Jurisdição / Direitos
                <input
                  type="text"
                  value={edJurisdiction}
                  onChange={(e) => setEdJurisdiction(e.target.value)}
                />
              </label>
            </div>

            <div className="oa-form-row">
              <label className="oa-checkbox-inline">
                <input
                  type="checkbox"
                  checked={edContainsPrivatePdf}
                  onChange={(e) => setEdContainsPrivatePdf(e.target.checked)}
                />
                Contém PDF privado do usuário (ativa bloqueio)
              </label>
              <label className="oa-checkbox-inline">
                <input
                  type="checkbox"
                  checked={edContainsProtectedBook}
                  onChange={(e) => setEdContainsProtectedBook(e.target.checked)}
                />
                Contém texto protegido de livro comercial (ativa bloqueio)
              </label>
              <label>
                Carregar arquivo .pgn autorizado
                <input
                  type="file"
                  accept=".pgn,text/plain"
                  onChange={(e) => void handleEditorialPgnFileUpload(e)}
                />
              </label>
            </div>

            <label className="oa-notes-label">
              Lote PGN para validação via cozy-chess e ingestão editorial
              <textarea
                rows={4}
                value={edPgnBatch}
                onChange={(e) => setEdPgnBatch(e.target.value)}
                placeholder='Cole um ou vários PGNs autorizados (ex.: [Event "..."] [White "..."] [Black "..."] 1. e4 e5 ...)'
              />
            </label>

            <button
              type="button"
              className="control accent"
              onClick={() => void handleRunEditorialImport()}
            >
              Validar manifesto, auditar direitos e importar lote
            </button>

            {edReport && (
              <div className="oa-level-card" style={{ marginTop: '0.75rem' }}>
                <strong>
                  Manifesto SHA-256: {edReport.package.contentSha256.slice(0, 16)}… · Status:{' '}
                  {edReport.package.status}
                </strong>
                <p>
                  Analisadas: {edReport.gamesParsed} · Validadas: {edReport.gamesValidated} ·
                  Importadas: {edReport.gamesImported} · Rejeitadas: {edReport.gamesRejected}
                </p>
                {edReport.validationMessages.length > 0 && (
                  <ul>
                    {edReport.validationMessages.map((m, i) => (
                      <li key={i}>{m}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>

          {editorialPackages.length > 0 && (
            <div className="edu-card">
              <h4>Pacotes Editoriais Registrados ({editorialPackages.length})</h4>
              <div className="oa-variant-list">
                {editorialPackages.map((pkg) => (
                  <div key={pkg.packageId} className="oa-variant-row">
                    <div>
                      <strong>
                        {pkg.title} (v{pkg.version})
                      </strong>{' '}
                      <span className="tag-chip">{pkg.status}</span>{' '}
                      <span className="tag-chip">{pkg.itemsCount} partida(s)</span>
                      <div className="oa-card-meta">
                        Origem: {pkg.origin} · Licença: {pkg.license} · SHA-256:{' '}
                        {pkg.contentSha256.slice(0, 12)}…
                      </div>
                      {pkg.blockerReason && <p className="oa-check-err">{pkg.blockerReason}</p>}
                    </div>
                    {pkg.status === 'validated' && (
                      <button
                        type="button"
                        className="control accent"
                        onClick={() => void handlePublishEditorial(pkg.packageId)}
                      >
                        Publicar na Library
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  )
}
