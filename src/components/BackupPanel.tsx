import { useRef, useState } from 'react'
import {
  AlertTriangle,
  ArchiveRestore,
  CheckCircle2,
  Download,
  FileKey2,
  FolderOpen,
  Lock,
  ShieldCheck,
  Upload,
} from 'lucide-react'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  initialPlatformCapabilities,
  type BackupApplyReport,
  type BackupExportReport,
  type BackupMode,
  type BackupPreviewReport,
  type PlatformCapabilities,
} from '../infrastructure/desktop'

type SelectedBackupSource =
  | { kind: 'file'; path: string; label: string }
  | { kind: 'json'; rawJson: string; label: string }

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
}

function formatPlatformLabel(os: string): string {
  if (os === 'windows') return 'Windows'
  if (os === 'android') return 'Android'
  if (os === 'linux') return 'Linux'
  if (os === 'macos') return 'macOS'
  return os || 'Desconhecido'
}

function defaultBackupFilename(): string {
  const date = new Date().toISOString().slice(0, 10)
  return `chessforge-backup-${date}.cfbackup`
}

export function BackupPanel({
  busy: parentBusy = false,
  platformCaps = initialPlatformCapabilities,
  onApplied,
}: {
  busy?: boolean
  platformCaps?: PlatformCapabilities
  onApplied?: (report: BackupApplyReport) => void
}) {
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [statusMessage, setStatusMessage] = useState<string | null>(null)

  // Export state
  const [encryptExport, setEncryptExport] = useState(false)
  const [exportPassphrase, setExportPassphrase] = useState('')
  const [exportPassphraseConfirm, setExportPassphraseConfirm] = useState('')
  const [lastExportReport, setLastExportReport] = useState<BackupExportReport | null>(null)

  // Import/Merge/Restore state
  const [selectedSource, setSelectedSource] = useState<SelectedBackupSource | null>(null)
  const [importPassphrase, setImportPassphrase] = useState('')
  const [preview, setPreview] = useState<BackupPreviewReport | null>(null)
  const [mode, setMode] = useState<BackupMode>('merge')
  const [applyPreferences, setApplyPreferences] = useState(true)
  const [confirmed, setConfirmed] = useState(false)
  const [applyReport, setApplyReport] = useState<BackupApplyReport | null>(null)

  const disabled = parentBusy || busy || !desktopAvailable
  const isMobile = platformCaps.isMobile

  async function handleExport() {
    setError(null)
    setStatusMessage(null)

    if (encryptExport) {
      if (exportPassphrase.trim().length < 6) {
        setError('Informe uma senha com pelo menos 6 caracteres para criptografar o backup.')
        return
      }
      if (exportPassphrase !== exportPassphraseConfirm) {
        setError('A confirmação da senha não confere.')
        return
      }
    }

    const passphrase = encryptExport ? exportPassphrase : null
    const suggestedName = defaultBackupFilename()
    setBusy(true)
    try {
      if (isMobile) {
        const exported = await desktop.exportPortableBackupJson(passphrase)
        const delivery = await exportTextDocument(suggestedName, exported.json, 'application/json')
        setLastExportReport(exported.report)
        setStatusMessage(
          delivery === 'shared'
            ? 'Backup portátil pronto e enviado ao menu de compartilhamento do Android.'
            : delivery === 'downloaded'
              ? `Backup portátil salvo (${suggestedName}).`
              : 'Backup portátil copiado para a área de transferência.',
        )
      } else {
        const targetPath = await desktop.chooseBackupSavePath(suggestedName)
        if (!targetPath) return
        const report = await desktop.exportPortableBackupToFile(targetPath, passphrase)
        setLastExportReport(report)
        setStatusMessage(`Backup portátil exportado com sucesso para ${targetPath}.`)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function inspectSource(source: SelectedBackupSource, passphrase?: string) {
    setError(null)
    setStatusMessage(null)
    setApplyReport(null)
    setConfirmed(false)
    setBusy(true)
    try {
      const report =
        source.kind === 'file'
          ? await desktop.inspectPortableBackupFile(source.path, passphrase ?? null)
          : await desktop.inspectPortableBackupJson(source.rawJson, passphrase ?? null)
      setSelectedSource(source)
      setPreview(report)
      if (!report.requiresPassphrase) {
        setStatusMessage('Integridade SHA-256 e compatibilidade de schema verificadas. Revise a prévia antes de confirmar.')
      }
    } catch (err) {
      if (!passphrase) {
        setPreview(null)
      }
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleChooseDesktopFile() {
    setError(null)
    try {
      const chosen = await desktop.chooseBackupOpenPath()
      if (!chosen || Array.isArray(chosen)) return
      setImportPassphrase('')
      await inspectSource({ kind: 'file', path: chosen, label: chosen })
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleFileInputChange(event: React.ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0]
    event.target.value = ''
    if (!file) return
    setError(null)
    try {
      const rawJson = await file.text()
      setImportPassphrase('')
      await inspectSource({ kind: 'json', rawJson, label: file.name })
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleUnlockEncrypted() {
    if (!selectedSource) return
    if (!importPassphrase.trim()) {
      setError('Informe a senha do backup criptografado.')
      return
    }
    await inspectSource(selectedSource, importPassphrase)
  }

  async function handleApplyBackup() {
    if (!selectedSource || !preview || preview.requiresPassphrase) return
    if (!confirmed) {
      setError('Marque a confirmação explícita antes de aplicar o backup.')
      return
    }
    setError(null)
    setStatusMessage(null)
    setBusy(true)
    try {
      const options = {
        mode,
        passphrase: preview.manifest.encrypted ? importPassphrase : null,
        applyPreferences,
        confirmed: true,
      }
      const report =
        selectedSource.kind === 'file'
          ? await desktop.applyPortableBackupFile(selectedSource.path, options)
          : await desktop.applyPortableBackupJson(selectedSource.rawJson, options)
      setApplyReport(report)
      setConfirmed(false)
      setStatusMessage(
        mode === 'restore'
          ? 'Restauração concluída com sucesso. Snapshot de segurança preservado antes da substituição.'
          : mode === 'merge'
            ? 'Mesclagem concluída com sucesso, preservando os dados mais recentes.'
            : 'Importação de novos registros concluída com sucesso.',
      )
      onApplied?.(report)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="panel backup-panel" aria-label="Intercâmbio e Backup Portátil">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol">
            <ArchiveRestore size={19} />
          </span>
          <div>
            <h2>Backup Portátil e Intercâmbio (Windows ↔ Android)</h2>
            <p>Formato versionado cf-backup-v1 · Snapshot SQLite consistente · 100% local-first</p>
          </div>
        </div>
      </header>

      <div className="panel-body settings-body">
        <p className="muted">
          Transporte com segurança perfis, contas públicas vinculadas, partidas, PGNs, análises Stockfish,
          repertórios, anotações, exercícios da Academia, revisões FSRS-5, planos do Treinador Adaptativo e
          preferências portáveis entre Windows e Android, sem servidor obrigatório. O caminho do executável
          Stockfish, credenciais e tokens locais nunca são exportados nem sobrescritos.
        </p>

        {error && (
          <div className="backup-alert backup-alert-error" role="alert">
            <AlertTriangle size={16} />
            <span>{error}</span>
          </div>
        )}

        {statusMessage && (
          <div className="backup-alert backup-alert-ok" role="status">
            <CheckCircle2 size={16} />
            <span>{statusMessage}</span>
          </div>
        )}

        <div className="backup-columns">
          {/* EXPORTAR */}
          <div className="backup-card">
            <h3>
              <Download size={16} /> Exportar pacote (.cfbackup)
            </h3>
            <p className="muted">
              Usa a API oficial de backup do SQLite para capturar um snapshot consistente mesmo com WAL ativo.
            </p>

            <label className="auto-analyze-toggle">
              <input
                type="checkbox"
                checked={encryptExport}
                disabled={disabled}
                onChange={(e) => setEncryptExport(e.target.checked)}
              />
              <span>
                <Lock size={14} style={{ verticalAlign: 'text-bottom', marginRight: 4 }} />
                Criptografar backup com senha (Argon2id + XChaCha20-Poly1305)
              </span>
            </label>

            {encryptExport && (
              <div className="backup-passphrase-grid">
                <div className="catalog-field">
                  <label htmlFor="backup-export-pass">Senha de criptografia</label>
                  <input
                    id="backup-export-pass"
                    type="password"
                    autoComplete="new-password"
                    placeholder="Mínimo 6 caracteres"
                    value={exportPassphrase}
                    disabled={disabled}
                    onChange={(e) => setExportPassphrase(e.target.value)}
                  />
                </div>
                <div className="catalog-field">
                  <label htmlFor="backup-export-pass-confirm">Confirmar senha</label>
                  <input
                    id="backup-export-pass-confirm"
                    type="password"
                    autoComplete="new-password"
                    placeholder="Repita a senha"
                    value={exportPassphraseConfirm}
                    disabled={disabled}
                    onChange={(e) => setExportPassphraseConfirm(e.target.value)}
                  />
                </div>
              </div>
            )}

            <div className="row wrap">
              <button
                type="button"
                className="control accent"
                disabled={disabled}
                onClick={() => void handleExport()}
              >
                <Download size={16} />{' '}
                {busy
                  ? 'Processando…'
                  : isMobile
                    ? 'Exportar e compartilhar .cfbackup'
                    : 'Exportar arquivo .cfbackup'}
              </button>
            </div>

            {lastExportReport && (
              <div className="backup-summary-box" data-testid="backup-export-report">
                <div className="backup-badges">
                  <span className="pill">{lastExportReport.formatVersion}</span>
                  <span className="pill">Schema v{lastExportReport.schemaVersion}</span>
                  <span className="pill">{formatBytes(lastExportReport.fileBytes)}</span>
                  <span className="pill">
                    {lastExportReport.encrypted ? 'Criptografado (XChaCha20)' : 'Sem criptografia'}
                  </span>
                </div>
                <p className="muted" style={{ fontSize: '0.82rem', wordBreak: 'break-all' }}>
                  SHA-256: <code>{lastExportReport.payloadSha256}</code>
                </p>
                <p className="muted" style={{ fontSize: '0.82rem' }}>
                  Conteúdo: {lastExportReport.recordCounts.profiles} perfil(is) ·{' '}
                  {lastExportReport.recordCounts.games} partida(s) ·{' '}
                  {lastExportReport.recordCounts.analyses} análise(s) ·{' '}
                  {lastExportReport.recordCounts.repertoires} repertório(s) ·{' '}
                  {lastExportReport.recordCounts.academyExercises} exercício(s) ·{' '}
                  {lastExportReport.recordCounts.srsReviewLogs} revisão(ões) FSRS-5.
                </p>
              </div>
            )}
          </div>

          {/* IMPORTAR / MESCLAR / RESTAURAR */}
          <div className="backup-card">
            <h3>
              <Upload size={16} /> Importar, mesclar ou restaurar
            </h3>
            <p className="muted">
              Todo pacote é validado (checksum SHA-256, compatibilidade de schema e posições FEN) antes de qualquer alteração.
            </p>

            <input
              ref={fileInputRef}
              type="file"
              accept=".cfbackup,.json,application/json"
              aria-label="Selecionar arquivo de backup (.cfbackup)"
              style={{ display: 'none' }}
              onChange={(e) => void handleFileInputChange(e)}
            />

            <div className="row wrap">
              {!isMobile && (
                <button
                  type="button"
                  className="control"
                  disabled={disabled}
                  onClick={() => void handleChooseDesktopFile()}
                >
                  <FolderOpen size={16} /> Selecionar .cfbackup
                </button>
              )}
              <button
                type="button"
                className={isMobile ? 'control accent' : 'control'}
                disabled={disabled}
                onClick={() => fileInputRef.current?.click()}
              >
                <Upload size={16} /> {isMobile ? 'Abrir .cfbackup (Android SAF)' : 'Carregar do navegador / SAF'}
              </button>
            </div>

            {selectedSource && (
              <p className="path-label" title={selectedSource.label}>
                Arquivo selecionado: <strong>{selectedSource.label}</strong>
              </p>
            )}

            {preview?.requiresPassphrase && (
              <div className="backup-summary-box" data-testid="backup-passphrase-prompt">
                <p className="muted">
                  <FileKey2 size={15} style={{ verticalAlign: 'text-bottom', marginRight: 4 }} />
                  Este backup está protegido por criptografia autenticada (Argon2id + XChaCha20-Poly1305).
                </p>
                <div className="row wrap">
                  <input
                    type="password"
                    aria-label="Senha do backup criptografado"
                    placeholder="Digite a senha do backup"
                    value={importPassphrase}
                    disabled={disabled}
                    onChange={(e) => setImportPassphrase(e.target.value)}
                  />
                  <button
                    type="button"
                    className="control accent"
                    disabled={disabled}
                    onClick={() => void handleUnlockEncrypted()}
                  >
                    Descriptografar e inspecionar
                  </button>
                </div>
              </div>
            )}

            {preview && !preview.requiresPassphrase && (
              <div className="backup-summary-box" data-testid="backup-preview-report">
                <div className="backup-badges">
                  <span className="pill pill-ok">
                    <ShieldCheck size={13} /> SHA-256 verificado
                  </span>
                  <span className="pill">Origem: {formatPlatformLabel(preview.manifest.sourcePlatform)}</span>
                  <span className="pill">Schema v{preview.manifest.schemaVersion}</span>
                  <span className="pill">App v{preview.manifest.appVersion}</span>
                  {preview.manifest.encrypted && <span className="pill">Criptografado</span>}
                </div>

                <div className="backup-metrics-grid">
                  <div>
                    <strong>{preview.manifest.recordCounts.games}</strong>
                    <span>
                      partidas ({preview.newGames} novas, {preview.duplicateGames} já locais)
                    </span>
                  </div>
                  <div>
                    <strong>{preview.manifest.recordCounts.analyses}</strong>
                    <span>análises Stockfish</span>
                  </div>
                  <div>
                    <strong>{preview.manifest.recordCounts.repertoires}</strong>
                    <span>
                      repertórios ({preview.newRepertoires} novos, {preview.overlappingRepertoires} sobrepostos)
                    </span>
                  </div>
                  <div>
                    <strong>{preview.manifest.recordCounts.academyExercises}</strong>
                    <span>
                      exercícios ({preview.newExercises} novos, {preview.overlappingExercises} sobrepostos)
                    </span>
                  </div>
                  <div>
                    <strong>{preview.manifest.recordCounts.srsReviewLogs}</strong>
                    <span>revisões FSRS-5</span>
                  </div>
                  <div>
                    <strong>{preview.manifest.recordCounts.coachPlans}</strong>
                    <span>planos do Treinador</span>
                  </div>
                </div>

                {preview.warnings.length > 0 && (
                  <ul className="backup-warnings">
                    {preview.warnings.map((w, idx) => (
                      <li key={idx}>{w}</li>
                    ))}
                  </ul>
                )}

                <fieldset className="backup-mode-group">
                  <legend>Modo de aplicação</legend>
                  <label className="backup-mode-option">
                    <input
                      type="radio"
                      name="backup-mode"
                      value="merge"
                      checked={mode === 'merge'}
                      disabled={disabled}
                      onChange={() => {
                        setMode('merge')
                        setConfirmed(false)
                      }}
                    />
                    <span>
                      <strong>Mesclar (recomendado)</strong> — preserva dados locais, adiciona novos registros e mantém
                      análises mais profundas e revisões FSRS-5 mais recentes.
                    </span>
                  </label>
                  <label className="backup-mode-option">
                    <input
                      type="radio"
                      name="backup-mode"
                      value="import"
                      checked={mode === 'import'}
                      disabled={disabled}
                      onChange={() => {
                        setMode('import')
                        setConfirmed(false)
                      }}
                    />
                    <span>
                      <strong>Importar apenas novos</strong> — adiciona somente registros inexistentes sem modificar
                      partidas, análises ou cartões locais.
                    </span>
                  </label>
                  <label className="backup-mode-option">
                    <input
                      type="radio"
                      name="backup-mode"
                      value="restore"
                      checked={mode === 'restore'}
                      disabled={disabled}
                      onChange={() => {
                        setMode('restore')
                        setConfirmed(false)
                      }}
                    />
                    <span>
                      <strong>Restaurar completo</strong> — gera snapshot automático <code>.pre-restore.bak</code> e
                      substitui os dados portáveis locais (nunca altera o caminho do Stockfish).
                    </span>
                  </label>
                </fieldset>

                <label className="auto-analyze-toggle">
                  <input
                    type="checkbox"
                    checked={applyPreferences}
                    disabled={disabled}
                    onChange={(e) => setApplyPreferences(e.target.checked)}
                  />
                  <span>Aplicar preferências portáveis (tema e limites de análise — preserva engine local)</span>
                </label>

                <label className="auto-analyze-toggle backup-confirm-box">
                  <input
                    type="checkbox"
                    checked={confirmed}
                    disabled={disabled}
                    onChange={(e) => setConfirmed(e.target.checked)}
                  />
                  <span>
                    {mode === 'restore'
                      ? 'Confirmo explicitamente que revisei a prévia e desejo substituir os dados locais deste dispositivo.'
                      : 'Confirmo explicitamente que revisei a prévia e desejo aplicar este backup no banco local.'}
                  </span>
                </label>

                <div className="row wrap">
                  <button
                    type="button"
                    className="control accent"
                    disabled={disabled || !confirmed}
                    onClick={() => void handleApplyBackup()}
                  >
                    <ArchiveRestore size={16} />{' '}
                    {busy
                      ? 'Aplicando…'
                      : mode === 'restore'
                        ? 'Confirmar e restaurar backup'
                        : mode === 'merge'
                          ? 'Confirmar e mesclar backup'
                          : 'Confirmar e importar novos'}
                  </button>
                </div>
              </div>
            )}

            {applyReport && (
              <div className="backup-summary-box" data-testid="backup-apply-report">
                <div className="backup-badges">
                  <span className="pill pill-ok">Aplicado ({applyReport.mode})</span>
                  {applyReport.enginePathPreserved && <span className="pill">Engine local preservada</span>}
                  {applyReport.safetySnapshotCreated && (
                    <span className="pill">Snapshot .pre-restore.bak criado</span>
                  )}
                  {applyReport.conflictsResolved > 0 && (
                    <span className="pill">{applyReport.conflictsResolved} conflito(s) resolvido(s)</span>
                  )}
                </div>
                <p className="muted" style={{ fontSize: '0.84rem' }}>
                  Partidas: +{applyReport.gamesAdded} adicionadas, {applyReport.gamesMerged} mescladas,{' '}
                  {applyReport.gamesSkippedDuplicate} duplicadas ignoradas · Análises aplicadas:{' '}
                  {applyReport.analysesApplied} · Repertórios aplicados: {applyReport.repertoiresApplied} ·
                  Cartões FSRS-5: {applyReport.srsCardsApplied} (+{applyReport.srsLogsAdded} revisões) ·
                  Exercícios: {applyReport.exercisesApplied} (+{applyReport.attemptsAdded} tentativas) ·
                  Treinador: {applyReport.coachItemsApplied} item(ns).
                </p>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  )
}
