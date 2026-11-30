import { CloudDownload, Cpu, FolderOpen, MonitorCog, Moon, Sun } from 'lucide-react'
import { desktopAvailable, type Settings } from '../infrastructure/desktop'

export function SettingsView({ settings, busy, engineBusy, onChoose, onChange }: {
  settings: Settings
  busy: boolean
  engineBusy?: boolean
  onChoose: () => void
  onChange: (settings: Settings) => void
}) {
  const lockEngine = busy || Boolean(engineBusy)
  return <div className="settings-grid">
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title"><span className="panel-symbol"><Cpu size={19} /></span><div><h2>Stockfish</h2><p>Executável da engine UCI</p></div></div>
      </header>
      <div className="panel-body settings-body">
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
  </div>
}
