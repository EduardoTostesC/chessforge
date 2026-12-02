import { useCallback, useEffect, useState } from 'react'
import { Chess } from 'chess.js'
import {
  CheckCircle2,
  ClipboardCheck,
  Download,
  FileJson,
  HardDrive,
  Library,
  LockOpen,
  PackageCheck,
  PackagePlus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Upload,
} from 'lucide-react'
import {
  buildPreviewDiagnosticQuestions,
  buildPreviewPackages,
  EDU_DOMAIN_LABELS,
  EDU_LEVEL_LABELS,
  evaluatePreviewDiagnostic,
  formatBytes,
} from '../domain/educationPreview'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  type EduDiagnosticAnswer,
  type EduDiagnosticQuestion,
  type EduDiagnosticResult,
  type EduDomain,
  type EduLevel,
  type EduPackageSummary,
  type EduValidationReport,
} from '../infrastructure/desktop'
import { Board } from './Board'

function safeChess(fen: string): Chess {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
  }
}

export function LibraryView({
  onPackagesChanged,
  onDiagnosticCompleted,
  onOpenDomain,
}: {
  onPackagesChanged?: () => void
  onDiagnosticCompleted?: (result: EduDiagnosticResult) => void
  onOpenDomain?: (domain: EduDomain) => void
}) {
  const [tab, setTab] = useState<'packages' | 'diagnostic' | 'import'>('packages')
  const [packages, setPackages] = useState<EduPackageSummary[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')

  // Avaliação Diagnóstica Inicial
  const [questions, setQuestions] = useState<EduDiagnosticQuestion[]>([])
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const [latestDiagnostic, setLatestDiagnostic] = useState<EduDiagnosticResult | null>(null)

  // Importação/Validação de pacote JSON (cf-edu-pack-v1)
  const [jsonInput, setJsonInput] = useState('')
  const [validationReport, setValidationReport] = useState<EduValidationReport | null>(null)

  const loadAll = useCallback(async () => {
    setBusy(true)
    setError('')
    try {
      if (desktopAvailable) {
        const [pkgs, qs, latest] = await Promise.all([
          desktop.listEduPackages(),
          desktop.getDiagnosticQuestions(),
          desktop.getLatestDiagnosticAssessment(),
        ])
        setPackages(Array.isArray(pkgs) ? pkgs : [])
        setQuestions(Array.isArray(qs) ? qs : [])
        setLatestDiagnostic(latest ?? null)
      } else {
        setPackages((prev) => (prev.length > 0 ? prev : buildPreviewPackages()))
        setQuestions(buildPreviewDiagnosticQuestions())
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }, [])

  useEffect(() => {
    void loadAll()
  }, [loadAll])

  const totalInstalledBytes = packages
    .filter((p) => p.isInstalled)
    .reduce((sum, p) => sum + p.sizeBytes, 0)

  const handleInstallOptional = async (packageId: string) => {
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (desktopAvailable) {
        const rep = await desktop.installBuiltinOptionalEduPackage(packageId)
        setNotice(
          `Pacote '${rep.packageId}' v${rep.version} instalado (${rep.lessonsCount} lições, ${rep.verifiedPositions} posições verificadas, SHA-256 ${rep.contentSha256.slice(0, 12)}…).`,
        )
        await loadAll()
      } else {
        setPackages((prev) =>
          prev.map((p) => (p.packageId === packageId ? { ...p, isInstalled: true } : p)),
        )
        setNotice(`Pacote '${packageId}' instalado na prévia local.`)
      }
      onPackagesChanged?.()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleUninstall = async (packageId: string) => {
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (desktopAvailable) {
        await desktop.uninstallEduPackage(packageId)
        setNotice(
          `Pacote '${packageId}' desinstalado para liberar espaço. Seu progresso e histórico de tentativas foram preservados 100%.`,
        )
        await loadAll()
      } else {
        setPackages((prev) =>
          prev.map((p) => (p.packageId === packageId ? { ...p, isInstalled: false } : p)),
        )
        setNotice(
          `Pacote '${packageId}' desinstalado na prévia local (progresso preservado).`,
        )
      }
      onPackagesChanged?.()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleExportTemplate = async (packageId: string) => {
    setBusy(true)
    setError('')
    try {
      const json = desktopAvailable
        ? await desktop.exportEduPackageTemplateJson(packageId)
        : JSON.stringify(
            {
              manifest: {
                schemaVersion: 'cf-edu-pack-v1',
                packageId: `${packageId}-modelo`,
                version: '1.0.0',
                language: 'pt-BR',
              },
            },
            null,
            2,
          )
      await exportTextDocument(`${packageId}.cf-edu-pack.json`, json, 'application/json')
      setNotice(`Modelo '${packageId}.cf-edu-pack.json' exportado com sucesso.`)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleValidateJson = async () => {
    if (!jsonInput.trim()) return
    setBusy(true)
    setError('')
    setValidationReport(null)
    try {
      if (desktopAvailable) {
        const rep = await desktop.validateEduPackageJson(jsonInput)
        setValidationReport(rep)
      } else {
        const parsed = JSON.parse(jsonInput) as { manifest?: { packageId?: string; version?: string } }
        setValidationReport({
          valid: Boolean(parsed?.manifest?.packageId),
          packageId: parsed?.manifest?.packageId ?? 'desconhecido',
          version: parsed?.manifest?.version ?? '0.0.0',
          coursesCount: 0,
          lessonsCount: 0,
          activitiesCount: 0,
          verifiedPositions: 0,
          contentSha256: 'preview',
          errors: parsed?.manifest?.packageId ? [] : ['Manifesto ausente no JSON.'],
          warnings: ['Validação completa de regras de xadrez (cozy-chess) executa no runtime nativo Rust.'],
        })
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleImportJson = async () => {
    if (!jsonInput.trim()) return
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (desktopAvailable) {
        const rep = await desktop.importEduPackageJson(jsonInput)
        setValidationReport(rep)
        setNotice(
          `Pacote '${rep.packageId}' v${rep.version} importado/atualizado sem perda de progresso (${rep.verifiedPositions} posições verificadas).`,
        )
        await loadAll()
        onPackagesChanged?.()
      } else {
        setNotice('Importação persistente de pacotes JSON requer o aplicativo nativo Windows/Android.')
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleSubmitDiagnostic = async () => {
    const payload: EduDiagnosticAnswer[] = questions.map((q) => ({
      questionId: q.questionId,
      selectedOptionId: answers[q.questionId] ?? '',
    }))
    if (payload.some((a) => !a.selectedOptionId)) {
      setError('Responda todas as 5 posições do diagnóstico antes de enviar.')
      return
    }
    setBusy(true)
    setError('')
    try {
      const result = desktopAvailable
        ? await desktop.submitDiagnosticAssessment(payload)
        : evaluatePreviewDiagnostic(payload)
      setLatestDiagnostic(result)
      setNotice(result.summary)
      onDiagnosticCompleted?.(result)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="edu-library-layout">
      <div className="edu-tabbar" role="tablist" aria-label="Seções da Biblioteca">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'packages'}
          className={tab === 'packages' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('packages')}
        >
          <Library size={15} /> Pacotes curriculares ({packages.length})
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'diagnostic'}
          className={tab === 'diagnostic' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('diagnostic')}
        >
          <ClipboardCheck size={15} /> Avaliação diagnóstica inicial
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'import'}
          className={tab === 'import' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('import')}
        >
          <FileJson size={15} /> Importar / Validar pacote (cf-edu-pack-v1)
        </button>
      </div>

      {error && (
        <p className="feedback error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p className="feedback" role="status">
          {notice}
        </p>
      )}

      {tab === 'packages' && (
        <section className="edu-body-stack" aria-label="Catálogo de pacotes educacionais">
          <div className="panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol">
                  <HardDrive size={18} />
                </span>
                <div>
                  <h2>Armazenamento modular e procedência verificada</h2>
                  <p>
                    Instale ou desinstale pacotes opcionais para controlar espaço (Android/Windows) sem perder seu histórico ou progresso.
                  </p>
                </div>
              </div>
              <div className="row wrap">
                <span className="edu-pill verified">
                  Instalados: {formatBytes(totalInstalledBytes)}
                </span>
                <button type="button" className="control subtle compact" disabled={busy} onClick={loadAll}>
                  <RefreshCw size={14} /> Atualizar
                </button>
              </div>
            </header>
          </div>

          <div className="edu-course-grid">
            {packages.map((pkg) => (
              <article key={pkg.packageId} className="panel edu-package-card">
                <header className="panel-heading">
                  <div className="panel-title">
                    <span className="panel-symbol">
                      {pkg.isInstalled ? <PackageCheck size={18} /> : <PackagePlus size={18} />}
                    </span>
                    <div>
                      <div className="row wrap">
                        <span className="edu-pill">v{pkg.version}</span>
                        <span className="edu-pill">{pkg.isOptional ? 'Opcional' : 'Núcleo'}</span>
                        <span className="edu-pill verified">
                          <ShieldCheck size={12} /> {pkg.reviewStatus}
                        </span>
                      </div>
                      <h3>{pkg.title}</h3>
                    </div>
                  </div>
                  <span className={pkg.isInstalled ? 'edu-badge mastered' : 'edu-badge'}>
                    {pkg.isInstalled ? 'Instalado' : 'Disponível'}
                  </span>
                </header>

                <div className="panel-body edu-body-stack">
                  <p className="muted">{pkg.description}</p>
                  <dl className="edu-meta-grid">
                    <div>
                      <dt>ID do pacote</dt>
                      <dd>
                        <code>{pkg.packageId}</code>
                      </dd>
                    </div>
                    <div>
                      <dt>Domínio / Idioma</dt>
                      <dd>
                        {EDU_DOMAIN_LABELS[(pkg.domain as EduDomain) || 'tactics'] ?? pkg.domain} · {pkg.language}
                      </dd>
                    </div>
                    <div>
                      <dt>Licença / Autor</dt>
                      <dd>
                        {pkg.license} · {pkg.author}
                      </dd>
                    </div>
                    <div>
                      <dt>Tamanho / Integridade</dt>
                      <dd>
                        {formatBytes(pkg.sizeBytes)} · <code>{pkg.contentSha256.slice(0, 12)}…</code>
                      </dd>
                    </div>
                  </dl>
                  <div className="row wrap">
                    {pkg.isInstalled ? (
                      <>
                        {onOpenDomain && (
                          <button
                            type="button"
                            className="control accent compact"
                            onClick={() => onOpenDomain(pkg.domain as EduDomain)}
                          >
                            Abrir cursos ({pkg.coursesCount})
                          </button>
                        )}
                        <button
                          type="button"
                          className="control subtle compact"
                          disabled={busy}
                          onClick={() => void handleExportTemplate(pkg.packageId)}
                        >
                          <Download size={14} /> Exportar JSON
                        </button>
                        <button
                          type="button"
                          className="control subtle compact"
                          disabled={busy}
                          onClick={() => void handleUninstall(pkg.packageId)}
                        >
                          <Trash2 size={14} /> Desinstalar (preserva progresso)
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        className="control accent compact"
                        disabled={busy}
                        onClick={() => void handleInstallOptional(pkg.packageId)}
                      >
                        <PackagePlus size={14} /> Instalar pacote ({formatBytes(pkg.sizeBytes)})
                      </button>
                    )}
                  </div>
                </div>
              </article>
            ))}
          </div>
        </section>
      )}

      {tab === 'diagnostic' && (
        <section className="edu-body-stack" aria-label="Avaliação diagnóstica inicial">
          <div className="edu-advisory-banner" role="note">
            <LockOpen size={16} />
            <div>
              <strong>Recomendação sem bloqueios:</strong> esta avaliação sugere o nível inicial ideal por domínio (Básico, Intermediário, Avançado ou Competitivo), mas nunca impede o acesso voluntário a qualquer curso.
            </div>
          </div>

          {latestDiagnostic && (
            <section className="panel" aria-label="Resultado do diagnóstico">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol">
                    <CheckCircle2 size={18} />
                  </span>
                  <div>
                    <h2>Último diagnóstico: nível recomendado {latestDiagnostic.overallRecommendedLabel}</h2>
                    <p>{latestDiagnostic.summary}</p>
                  </div>
                </div>
                <span className="edu-badge mastered">{latestDiagnostic.totalScorePct}%</span>
              </header>
              <div className="panel-body edu-body-stack">
                <div className="edu-diag-scores">
                  {latestDiagnostic.domainScores.map((ds) => (
                    <div key={ds.domain} className="edu-pillar">
                      <span>{EDU_DOMAIN_LABELS[(ds.domain as EduDomain) || 'tactics'] ?? ds.domain}</span>
                      <strong>{EDU_LEVEL_LABELS[(ds.recommendedLevel as EduLevel) || 'basic'] ?? ds.recommendedLevel}</strong>
                      <small>
                        {ds.correct}/{ds.total} acerto(s)
                      </small>
                    </div>
                  ))}
                </div>
                <p className="muted">{latestDiagnostic.voluntaryAccessNote}</p>
              </div>
            </section>
          )}

          <div className="edu-diag-grid">
            {questions.map((q, idx) => (
              <article key={q.questionId} className="panel edu-diag-card">
                <header className="panel-heading">
                  <div>
                    <span className="edu-pill">
                      {idx + 1}/5 · {EDU_DOMAIN_LABELS[(q.domain as EduDomain) || 'tactics'] ?? q.domain}
                    </span>
                    <h3>{q.title}</h3>
                  </div>
                </header>
                <div className="panel-body edu-body-stack">
                  <p>{q.prompt}</p>
                  <div className="edu-mini-board compact">
                    <Board position={safeChess(q.fen)} flipped={false} editable={false} onMove={() => {}} />
                  </div>
                  <div className="edu-options-list" role="radiogroup" aria-label={q.title}>
                    {q.options.map((opt) => (
                      <label
                        key={opt.id}
                        className={
                          answers[q.questionId] === opt.id ? 'edu-option-card selected' : 'edu-option-card'
                        }
                      >
                        <input
                          type="radio"
                          name={q.questionId}
                          value={opt.id}
                          checked={answers[q.questionId] === opt.id}
                          onChange={() =>
                            setAnswers((prev) => ({ ...prev, [q.questionId]: opt.id }))
                          }
                        />
                        <span>{opt.label}</span>
                      </label>
                    ))}
                  </div>
                </div>
              </article>
            ))}
          </div>

          <div className="row wrap">
            <button
              type="button"
              className="control accent"
              disabled={busy}
              onClick={handleSubmitDiagnostic}
            >
              <ClipboardCheck size={15} /> Concluir diagnóstico e gerar recomendações
            </button>
          </div>
        </section>
      )}

      {tab === 'import' && (
        <section className="panel" aria-label="Importar e validar pacote educacional">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Upload size={18} />
              </span>
              <div>
                <h2>Pipeline de validação e importação (cf-edu-pack-v1)</h2>
                <p>
                  Valida esquema SemVer, manifesto, integridade SHA-256, critérios editoriais e legalidade de todas as FENs/PGNs/lances via engine de regras Rust (cozy-chess).
                </p>
              </div>
            </div>
          </header>
          <div className="panel-body edu-body-stack">
            <div className="row wrap">
              <label className="control subtle" htmlFor="edu-pack-file-input">
                <FileJson size={15} /> Carregar arquivo .json
              </label>
              <input
                id="edu-pack-file-input"
                type="file"
                accept=".json,application/json"
                hidden
                onChange={async (e) => {
                  const file = e.target.files?.[0]
                  if (!file) return
                  const text = await file.text()
                  setJsonInput(text)
                  setValidationReport(null)
                }}
              />
              <button
                type="button"
                className="control subtle"
                disabled={busy || !jsonInput.trim()}
                onClick={handleValidateJson}
              >
                <ShieldCheck size={15} /> Validar integridade e legalidade
              </button>
              <button
                type="button"
                className="control accent"
                disabled={busy || !jsonInput.trim()}
                onClick={handleImportJson}
              >
                <Upload size={15} /> Importar / Atualizar pacote
              </button>
            </div>

            <textarea
              className="edu-json-input"
              rows={10}
              value={jsonInput}
              onChange={(e) => setJsonInput(e.target.value)}
              placeholder='Cole aqui um pacote JSON no formato "cf-edu-pack-v1" (ou exporte um modelo na aba Pacotes curriculares).'
            />

            {validationReport && (
              <div className={validationReport.valid ? 'feedback' : 'feedback error'}>
                <strong>
                  {validationReport.valid ? 'Pacote válido!' : 'Pacote rejeitado na auditoria:'}{' '}
                  {validationReport.packageId} v{validationReport.version}
                </strong>
                <p>
                  Cursos: {validationReport.coursesCount} · Lições: {validationReport.lessonsCount} ·
                  Atividades: {validationReport.activitiesCount} · Posições verificadas:{' '}
                  {validationReport.verifiedPositions}
                </p>
                <p>
                  SHA-256: <code>{validationReport.contentSha256}</code>
                </p>
                {validationReport.errors.length > 0 && (
                  <ul>
                    {validationReport.errors.map((e, i) => (
                      <li key={i}>{e}</li>
                    ))}
                  </ul>
                )}
                {validationReport.warnings.length > 0 && (
                  <ul>
                    {validationReport.warnings.map((w, i) => (
                      <li key={i}>{w}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>
        </section>
      )}
    </div>
  )
}
