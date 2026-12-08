import { useEffect, useState } from 'react'
import { CloudDownload, Cpu, FileDown, FolderOpen, Info, MonitorCog, Moon, RotateCcw, Sun } from 'lucide-react'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  initialPlatformCapabilities,
  type BackupApplyReport,
  type PlatformCapabilities,
  type PlatformInfo,
  type Settings,
  type TechnicalDiagnosticsView,
} from '../infrastructure/desktop'
import { BackupPanel } from './BackupPanel'

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`
}

export function SettingsView({
  settings,
  busy,
  engineBusy,
  platformCaps = initialPlatformCapabilities,
  platformInfo = null,
  onChoose,
  onChange,
  onBackupApplied,
}: {
  settings: Settings
  busy: boolean
  engineBusy?: boolean
  platformCaps?: PlatformCapabilities
  platformInfo?: PlatformInfo | null
  onChoose: () => void
  onChange: (settings: Settings) => void
  onBackupApplied?: (report: BackupApplyReport) => void
}) {
  const lockEngine = busy || Boolean(engineBusy)
  const isMobile = platformCaps.isMobile
  const threadChoices = isMobile ? [1, 2, 4] : [1, 2, 4, 6, 8, 12, 16]
  const bgThreadChoices = isMobile ? [1, 2] : [1, 2, 4, 6, 8]
  const hashChoices = isMobile ? [16, 24, 32, 48, 64] : [16, 32, 64, 128, 256, 512, 1024]
  const [diag, setDiag] = useState<TechnicalDiagnosticsView | null>(null)
  const [diagFeedback, setDiagFeedback] = useState<string>('')

  useEffect(() => {
    if (!desktopAvailable) return
    let mounted = true
    desktop.getTechnicalDiagnostics().then((info) => {
      if (mounted) setDiag(info)
    }).catch(() => {
      // Diagnóstico opcional em modo prévia web
    })
    return () => { mounted = false }
  }, [settings.enginePath])

  async function handleExportDiagnostics() {
    setDiagFeedback('')
    try {
      const latest = desktopAvailable
        ? await desktop.getTechnicalDiagnostics()
        : {
            appVersion: '1.0.0-rc.2',
            os: platformCaps.os,
            arch: 'web-preview',
            sqliteSchemaVersion: 18,
            databaseBytes: 0,
            totalGames: 0,
            personalProfiles: 0,
            linkedAccounts: 0,
            analyzedGames: 0,
            booksInstalled: 13,
            tournamentsCount: 0,
            dueReviewsCount: 0,
            embeddedEngineAvailable: Boolean(platformInfo?.embeddedEngineAvailable),
            engineConfigured: Boolean(settings.enginePath),
            engineBackend: platformInfo?.backendName ?? 'web-preview',
            engineName: platformInfo?.embeddedEngineAvailable ? 'Stockfish 19 (embutido)' : null,
            privacyNotice: 'Relatório 100% local e sanitizado: nenhum PGN pessoal, credencial, token ou PDF privado foi incluído.',
          }
      setDiag(latest)
      const payload = JSON.stringify(
        {
          generatedAtUtc: new Date().toISOString(),
          diagnostics: latest,
          uiSettings: {
            theme: settings.theme,
            syncOnStartup: Boolean(settings.syncOnStartup),
            analysisThreads: settings.analysisThreads ?? (isMobile ? 1 : 2),
            analysisHashMb: settings.analysisHashMb ?? (isMobile ? 32 : 64),
          },
        },
        null,
        2,
      )
      await exportTextDocument(payload, `chessforge-diagnostico-v${latest.appVersion}.json`, 'application/json')
      setDiagFeedback('Relatório técnico sanitizado exportado localmente (nenhum dado pessoal enviado pela rede).')
    } catch (err) {
      setDiagFeedback(`Falha ao exportar diagnóstico: ${describeError(err)}`)
    }
  }

  const embeddedReady = Boolean(platformInfo?.embeddedEngineAvailable || diag?.embeddedEngineAvailable)
  const usingCustomPath = Boolean(
    settings.enginePath && platformInfo?.embeddedEnginePath && settings.enginePath !== platformInfo.embeddedEnginePath,
  )

  return <div className="settings-grid">
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol"><Cpu size={19} /></span>
          <div>
            <h2>Stockfish 19</h2>
            <p>{isMobile ? 'Engine nativa embarcada (Android W^X)' : 'Engine UCI incluída na instalação'}</p>
          </div>
        </div>
      </header>
      <div className="panel-body settings-body">
        {isMobile ? (
          <>
            <p className="muted">
              No Android, o Stockfish 19 nativo (<code>libstockfish.so</code>, <code>arm64-v8a</code>) já vem incluído
              no APK em conformidade com o sandbox W^X / SELinux — sem nenhum download adicional.
            </p>
            <p className="path-label">
              Backend: <strong>{platformInfo?.backendName ?? 'android-native-lib-uci'}</strong> ·{' '}
              {embeddedReady
                ? `Stockfish 19 embutido pronto (${platformInfo?.embeddedEnginePath ?? 'libstockfish.so'})`
                : 'Biblioteca libstockfish.so não detectada nesta prévia.'}
            </p>
          </>
        ) : (
          <>
            <p className="muted">{desktopAvailable
              ? embeddedReady
                ? 'O Stockfish 19 oficial já está incluído no ChessForge e pronto para uso imediato. Opcionalmente, você pode escolher outro executável UCI.'
                : 'Engine UCI local pronta para seleção. Em instalações oficiais do ChessForge, o Stockfish 19 já vem embutido.'
              : 'A execução local do Stockfish 19 está disponível no aplicativo instalado (Windows e Android).'}</p>
            {settings.enginePath && <p className="path-label" title={settings.enginePath}>{settings.enginePath}</p>}
            <div className="row wrap">
              <button type="button" className="control accent" onClick={onChoose} disabled={!desktopAvailable || lockEngine}>
                <FolderOpen size={17} /> {settings.enginePath ? 'Usar outro executável UCI' : 'Selecionar executável'}
              </button>
              {usingCustomPath && embeddedReady && <button type="button" className="control" disabled={lockEngine}
                onClick={() => onChange({ ...settings, enginePath: platformInfo?.embeddedEnginePath ?? null })}>
                <RotateCcw size={15} /> Restaurar Stockfish 19 embutido
              </button>}
              {settings.enginePath && !embeddedReady && <button type="button" className="control" disabled={lockEngine}
                onClick={() => onChange({ ...settings, enginePath: null })}>Remover engine</button>}
            </div>
          </>
        )}
        <div className="settings-resources-grid">
          <div className="catalog-field">
            <label htmlFor="settings-threads">Teto de threads (análise interativa)</label>
            <select
              id="settings-threads"
              value={settings.analysisThreads ?? (isMobile ? 1 : 2)}
              disabled={!desktopAvailable || lockEngine}
              onChange={(event) => onChange({ ...settings, analysisThreads: Number(event.target.value) })}
            >
              {threadChoices.map((n) => (
                <option key={n} value={n}>{n} {n === 1 ? 'thread' : 'threads'}</option>
              ))}
            </select>
          </div>
          <div className="catalog-field">
            <label htmlFor="settings-bg-threads">Teto de threads (fila em segundo plano)</label>
            <select
              id="settings-bg-threads"
              value={settings.backgroundAnalysisThreads ?? 1}
              disabled={!desktopAvailable || lockEngine}
              onChange={(event) => onChange({ ...settings, backgroundAnalysisThreads: Number(event.target.value) })}
            >
              {bgThreadChoices.map((n) => (
                <option key={n} value={n}>{n} {n === 1 ? 'thread' : 'threads'}</option>
              ))}
            </select>
          </div>
          <div className="catalog-field">
            <label htmlFor="settings-hash">Teto de memória Hash (MB)</label>
            <select
              id="settings-hash"
              value={settings.analysisHashMb ?? (isMobile ? 32 : 64)}
              disabled={!desktopAvailable || lockEngine}
              onChange={(event) => onChange({ ...settings, analysisHashMb: Number(event.target.value) })}
            >
              {hashChoices.map((mb) => (
                <option key={mb} value={mb}>{mb} MB</option>
              ))}
            </select>
          </div>
        </div>
      </div>
    </section>
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title"><span className="panel-symbol"><MonitorCog size={19} /></span><div><h2>Aparência</h2><p>Tema do aplicativo</p></div></div>
      </header>
      <div className="panel-body settings-body">
        <div className="row wrap">
          <button type="button" className="control" aria-pressed={settings.theme === 'dark'} disabled={busy}
            onClick={() => onChange({ ...settings, theme: 'dark' })}><Moon size={16} /> Escuro</button>
          <button type="button" className="control" aria-pressed={settings.theme === 'light'} disabled={busy}
            onClick={() => onChange({ ...settings, theme: 'light' })}><Sun size={16} /> Claro</button>
        </div>
      </div>
    </section>
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title"><span className="panel-symbol"><CloudDownload size={19} /></span><div><h2>Sincronização automática</h2><p>Contas públicas vinculadas</p></div></div>
      </header>
      <div className="panel-body settings-body">
        <p className="muted">
          {desktopAvailable
            ? 'Quando ativada, atualiza incrementalmente as contas marcadas com sincronização automática ao abrir o aplicativo.'
            : 'Disponível no aplicativo local para Windows e Android.'}
        </p>
        <label className="auto-analyze-toggle">
          <input
            type="checkbox"
            checked={Boolean(settings.syncOnStartup)}
            disabled={!desktopAvailable || busy}
            onChange={(event) => onChange({ ...settings, syncOnStartup: event.target.checked })}
          />
          Sincronizar contas vinculadas ao abrir o ChessForge
        </label>
      </div>
    </section>
    <section className="panel" aria-label="Informações técnicas e diagnóstico">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol"><Info size={19} /></span>
          <div>
            <h2>Diagnóstico técnico e licenças</h2>
            <p>Versão, banco SQLite, armazenamento e exportação de relatório de erro</p>
          </div>
        </div>
      </header>
      <div className="panel-body settings-body">
        <dl className="overview-stats">
          <div><dt>Versão</dt><dd>{diag?.appVersion ?? '1.0.0-rc.2'}</dd></div>
          <div><dt>SQLite</dt><dd>v{diag?.sqliteSchemaVersion ?? 18}</dd></div>
          <div><dt>Banco local</dt><dd>{diag ? formatBytes(diag.databaseBytes) : '—'}</dd></div>
          <div><dt>Livros prontos</dt><dd>{diag?.booksInstalled ?? 13}</dd></div>
        </dl>
        <p className="muted">
          Motor Stockfish 19 distribuído como processo UCI isolado sob licença GNU GPLv3 (texto integral em{' '}
          <code>licenses/stockfish/COPYING.txt</code> e inventário em <code>THIRD_PARTY_LICENSES.md</code>).
          Nenhum dado pessoal, PGN ou log é enviado automaticamente para servidores externos.
        </p>
        <div className="row wrap">
          <button type="button" className="control" onClick={handleExportDiagnostics}>
            <FileDown size={16} /> Exportar diagnóstico técnico (JSON)
          </button>
        </div>
        {diagFeedback && <p className="feedback">{diagFeedback}</p>}
      </div>
    </section>
    <BackupPanel busy={busy} platformCaps={platformCaps} onApplied={onBackupApplied} />
  </div>
}
