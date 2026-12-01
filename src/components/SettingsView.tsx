import { CloudDownload, Cpu, FolderOpen, MonitorCog, Moon, Sun } from 'lucide-react'
import {
  desktopAvailable,
  initialPlatformCapabilities,
  type BackupApplyReport,
  type PlatformCapabilities,
  type PlatformInfo,
  type Settings,
} from '../infrastructure/desktop'
import { BackupPanel } from './BackupPanel'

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

  return <div className="settings-grid">
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol"><Cpu size={19} /></span>
          <div>
            <h2>Stockfish</h2>
            <p>{isMobile ? 'Engine nativa embarcada (Android W^X)' : 'Executável da engine UCI'}</p>
          </div>
        </div>
      </header>
      <div className="panel-body settings-body">
        {isMobile ? (
          <>
            <p className="muted">
              No Android, por segurança do sandbox (W^X / SELinux), o ChessForge não executa arquivos
              <code>.exe</code> nem binários fora do diretório de bibliotecas nativas do APK (<code>libstockfish.so</code>).
            </p>
            <p className="path-label">
              Backend: <strong>{platformInfo?.backendName ?? 'android-native-lib-uci'}</strong> ·{' '}
              {platformInfo?.embeddedEngineAvailable
                ? `Biblioteca nativa pronta (${platformInfo.embeddedEnginePath})`
                : 'Biblioteca libstockfish.so não empacotada nesta compilação (consulte BUILD_ANDROID.md e licença GPLv3).'}
            </p>
          </>
        ) : (
          <>
            <p className="muted">{desktopAvailable
              ? 'Baixe uma versão oficial para Windows, extraia o arquivo e selecione o executável .exe.'
              : 'A seleção do executável está disponível no aplicativo para Windows.'}</p>
            {settings.enginePath && <p className="path-label" title={settings.enginePath}>{settings.enginePath}</p>}
            <div className="row wrap">
              <button type="button" className="control accent" onClick={onChoose} disabled={!desktopAvailable || lockEngine}>
                <FolderOpen size={17} /> Selecionar executável
              </button>
              {settings.enginePath && <button type="button" className="control" disabled={lockEngine}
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
            : 'Disponível no aplicativo local para Windows.'}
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
    <BackupPanel busy={busy} platformCaps={platformCaps} onApplied={onBackupApplied} />
  </div>
}
