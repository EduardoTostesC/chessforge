import { useEffect, useMemo, useRef, useState } from 'react'
import { ArrowDownUp, ArrowRight, Check, ChevronRight, CircleHelp, Clipboard, Crosshair, Database, FileUp, RotateCcw, Save } from 'lucide-react'
import type { Square } from 'chess.js'
import { Board } from './components/Board'
import { EnginePanel, profiles, type Profile } from './components/EnginePanel'
import { GameCatalog } from './components/GameCatalog'
import { OnlineSync } from './components/OnlineSync'
import { MoveHistory } from './components/MoveHistory'
import { NotationDialog } from './components/NotationDialog'
import { SettingsView } from './components/SettingsView'
import { Sidebar, type View } from './components/Sidebar'
import { appendMove, importStudy, newStudy, positionAt, positionLabel, type Format, type Promotion } from './domain/chess'
import { defaultSettings, describeError, desktop, desktopAvailable, type Analysis, type Settings, type Workspace } from './infrastructure/desktop'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/geist-mono'
import '@fontsource/noto-sans-symbols-2/symbols-400.css'

const content = {
  overview: { title: 'Visão geral', description: 'Acompanhe sua sessão de análise e retome seu estudo.' },
  analysis: { title: 'Análise de partidas', description: 'Explore posições, revise seus lances e compare linhas com o Stockfish.' },
  catalog: { title: 'Banco de partidas', description: 'Importe, encontre e abra suas partidas para estudo.' },
  integrations: { title: 'Integrações', description: 'Sincronize partidas públicas do Chess.com e do Lichess com seu catálogo local.' },
  settings: { title: 'Configurações', description: 'Personalize seu espaço e configure o motor de análise local.' },
}

export function App() {
  const [view, setView] = useState<View>('analysis')
  const [onlineRevision, setOnlineRevision] = useState(0)
  const [collapsed, setCollapsed] = useState(false)
  const [settings, setSettings] = useState(defaultSettings)
  const [loading, setLoading] = useState(desktopAvailable)
  const [loadError, setLoadError] = useState('')
  const [settingsBusy, setSettingsBusy] = useState(false)
  const [saving, setSaving] = useState(false)
  const [saved, setSaved] = useState<Workspace | null>(null)
  const [study, setStudy] = useState(newStudy)
  const [cursor, setCursor] = useState(0)
  const [flipped, setFlipped] = useState(false)
  const [showNotation, setShowNotation] = useState(false)
  const [showReset, setShowReset] = useState(false)
  const [profile, setProfile] = useState<Profile>('Padrão')
  const [status, setStatus] = useState<'idle' | 'running' | 'cancelling'>('idle')
  const [result, setResult] = useState<{ fen: string; data: Analysis } | null>(null)
  const [engineError, setEngineError] = useState('')
  const [message, setMessage] = useState<{ text: string; error?: boolean } | null>(null)
  const runToken = useRef(0)
  const displayToken = useRef(0)
  const statusRef = useRef<'idle' | 'running' | 'cancelling'>('idle')
  statusRef.current = status
  const position = useMemo(() => positionAt(study, cursor), [study, cursor])
  const fen = position.fen({ forceEnpassantSquare: true })
  const isSaved = saved?.pgn === study.pgn && saved.cursor === cursor && saved.flipped === flipped
  const editable = !loading && cursor === study.moves.length && !study.hasVariations

  function stopAnalysis() {
    if (statusRef.current === 'idle') return
    displayToken.current += 1
    statusRef.current = 'cancelling'
    setStatus('cancelling')
    setEngineError('')
    void desktop.cancel().catch((error) => {
      setEngineError(describeError(error))
      statusRef.current = 'idle'
      setStatus('idle')
    })
  }

  useEffect(() => {
    // Cancela automaticamente análises da posição anterior ao navegar ou alterar o tabuleiro.
    if (statusRef.current !== 'idle') {
      stopAnalysis()
    }
    setEngineError('')
  }, [fen])

  useEffect(() => {
    if (!desktopAvailable) return
    let active = true
    desktop.load().then(({ settings, workspace }) => {
      if (!active) return
      setSettings(settings)
      if (workspace) {
        const parsed = importStudy(workspace.pgn, 'pgn')
        setStudy(parsed)
        setCursor(Math.min(workspace.cursor, parsed.moves.length))
        setFlipped(workspace.flipped)
        setSaved(workspace)
      }
    }).catch((error) => {
      if (active) setLoadError(describeError(error))
    }).finally(() => {
      if (active) setLoading(false)
    })
    return () => { active = false }
  }, [])

  useEffect(() => {
    if (view !== 'analysis' || showNotation || showReset) return
    function keyboard(event: KeyboardEvent) {
      if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return
      if (event.target instanceof HTMLElement && event.target.closest('input,textarea,select,dialog,[contenteditable]')) return
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        event.preventDefault()
        const direction = event.key === 'ArrowLeft' ? -1 : 1
        setCursor((value) => Math.min(study.moves.length, Math.max(0, value + direction)))
      }
    }
    window.addEventListener('keydown', keyboard)
    return () => window.removeEventListener('keydown', keyboard)
  }, [view, study.moves.length, showNotation, showReset])

  function navigate(next: View) {
    setView(next)
    setMessage(null)
  }

  function updateStudy(next: typeof study, nextCursor: number) {
    setStudy(next)
    setCursor(nextCursor)
    setResult(null)
    setEngineError('')
    setMessage(null)
  }

  function play(from: Square, to: Square, promotion?: Promotion) {
    if (!editable) return
    try {
      const next = appendMove(study, from, to, promotion)
      updateStudy(next, next.moves.length)
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    }
  }

  function importNotation(value: string, format: Format) {
    const next = importStudy(value, format)
    updateStudy(next, next.moves.length)
    setMessage({ text: format === 'pgn' ? 'Partida importada.' : 'Posição importada.' })
  }

  async function saveStudy() {
    const workspace = { pgn: study.pgn, cursor, flipped }
    setSaving(true)
    setMessage(null)
    try {
      await desktop.saveWorkspace(workspace)
      setSaved(workspace)
      setLoadError('')
      setMessage({ text: 'Estudo salvo neste computador.' })
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    } finally {
      setSaving(false)
    }
  }

  async function updateSettings(next: Settings, choose = false) {
    setMessage(null)
    setSettingsBusy(true)
    try {
      if (choose) {
        const path = await desktop.chooseStockfish()
        if (typeof path !== 'string') return
        next = { ...next, enginePath: path }
      }
      if (desktopAvailable) await desktop.saveSettings(next)
      if (settings.enginePath !== next.enginePath) {
        setResult(null)
        setEngineError('')
      }
      setSettings(next)
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    } finally {
      setSettingsBusy(false)
    }
  }

  async function analyze() {
    const run = ++runToken.current
    const display = ++displayToken.current
    const targetFen = fen
    const history = cursor > 0
      ? { rootFen: study.root, moves: study.moves.slice(0, cursor).map((move) => move.lan) }
      : undefined
    setResult(null)
    setEngineError('')
    statusRef.current = 'running'
    setStatus('running')
    try {
      const data = await desktop.analyze(targetFen, profiles[profile], history)
      if (displayToken.current === display) setResult({ fen: targetFen, data })
    } catch (error) {
      const text = describeError(error)
      if (displayToken.current === display && text !== 'Análise cancelada.') {
        setEngineError(text)
      }
    } finally {
      if (runToken.current === run) {
        statusRef.current = 'idle'
        setStatus('idle')
      }
    }
  }

  async function cancel() {
    stopAnalysis()
  }

  async function copyFen() {
    try {
      await navigator.clipboard.writeText(fen)
      setMessage({ text: 'FEN copiada.' })
    } catch {
      setMessage({ text: 'A cópia falhou. Use PGN / FEN para exportar a posição.', error: true })
    }
  }

  return <div className={`app ${collapsed ? 'sidebar-collapsed' : ''}`} data-theme={settings.theme}>
    <Sidebar view={view} setView={navigate} collapsed={collapsed} toggle={() => setCollapsed(!collapsed)} />
    <div className="main-column">
      <header className="topbar">
        <p className="breadcrumb"><span>Estúdio</span><ChevronRight size={13} /><strong>{content[view].title}</strong></p>
        <span className="local-status"><span />{desktopAvailable ? 'Modo local' : 'Prévia no navegador'}</span>
      </header>
      <main>
        <header className="page-heading">
          <div><h1>{content[view].title}</h1><p>{content[view].description}</p></div>
          {view === 'analysis' && <div className="row wrap page-actions">
            <button className="control" disabled={loading} onClick={() => setShowNotation(true)}><FileUp size={17} /> PGN / FEN</button>
            {desktopAvailable && <button className="control" disabled={loading || saving || isSaved}
              onClick={saveStudy}>{isSaved ? <Check size={17} /> : <Save size={17} />}{saving ? 'Salvando…' : isSaved ? 'Estudo salvo' : 'Salvar estudo'}</button>}
          </div>}
        </header>
        {loadError && <p className="feedback error" role="alert">Falha ao carregar os dados locais. {loadError}</p>}
        {message && <p className={`feedback ${message.error ? 'error' : ''}`} role={message.error ? 'alert' : 'status'}>{message.text}</p>}
        {view === 'analysis' && <div className="studio-grid">
          <section className="panel board-panel">
            <header className="panel-heading">
              <div className="panel-title"><span className="panel-symbol"><Crosshair size={19} /></span><div><h2>Tabuleiro de análise</h2><p>{study.white || study.black ? `${study.white || 'Brancas'} × ${study.black || 'Pretas'}` : 'Xadrez clássico'}</p></div></div>
              <span role="status" className="turn-badge"><span className={`turn-dot ${position.turn() === 'b' ? 'black' : ''}`} />{loading ? 'Carregando…' : positionLabel(position)}</span>
            </header>
            <div className="board-content">
              <Board position={position} flipped={flipped} editable={editable}
                lastMove={study.moves[cursor - 1]} onMove={play} />
            </div>
            <footer className="board-actions">
              <div className="row">
                <button className="control subtle" onClick={() => setFlipped(!flipped)} disabled={loading}><ArrowDownUp size={16} /> Inverter</button>
                <button className="control subtle" onClick={copyFen} disabled={loading}><Clipboard size={15} /> Copiar FEN</button>
              </div>
              <button className="icon-button" title="Novo tabuleiro" aria-label="Novo tabuleiro" disabled={loading}
                onClick={() => setShowReset(true)}><RotateCcw size={17} /></button>
            </footer>
          </section>
          <div className="inspector">
            <EnginePanel fen={fen} turn={position.turn()} status={status} configured={Boolean(settings.enginePath)}
              result={result?.fen === fen ? result.data : null} error={engineError} profile={profile}
              setProfile={(next) => { setProfile(next); setResult(null); setEngineError('') }}
              onSettings={() => navigate('settings')} onAnalyze={analyze} onCancel={cancel} />
            <MoveHistory study={study} cursor={cursor} setCursor={setCursor} />
            <p className="board-tip"><CircleHelp size={16} />{study.hasVariations
              ? 'Este PGN contém variantes. A mesa exibe a linha principal e preserva o arquivo original na exportação.'
              : editable ? 'Mova as peças para explorar a posição. Use ← e → para percorrer os lances quando o foco estiver fora do tabuleiro.'
              : 'Volte ao último lance para continuar a linha principal.'}</p>
          </div>
        </div>}
        {view === 'overview' && <div className="settings-grid">
          <section className="panel">
            <header className="panel-heading"><div className="panel-title"><span className="panel-symbol"><Database size={19} /></span>
              <div><h2>Estudo salvo</h2><p>Armazenamento local</p></div></div></header>
            <div className="panel-body settings-body"><p className="muted">{saved
              ? `Sessão salva após o meio-lance ${saved.cursor}.`
              : desktopAvailable ? 'Nenhum estudo salvo neste computador.' : 'A prévia do navegador mantém a sessão até que você feche ou recarregue a página.'}</p>
              <button className="control accent" onClick={() => navigate('analysis')}>Abrir análise <ArrowRight size={16} /></button>
            </div>
          </section>
        </div>}
        <div hidden={view !== 'catalog'}>
          <GameCatalog active={view === 'catalog'} onlineRevision={onlineRevision} onOpen={(pgn) => {
            const game = importStudy(pgn, 'pgn')
            updateStudy(game, 0)
            navigate('analysis')
          }} />
        </div>
        <div hidden={view !== 'integrations'}>
          <OnlineSync onCatalog={() => navigate('catalog')} onRefresh={() => setOnlineRevision((revision) => revision + 1)} />
        </div>
        {view === 'settings' && <SettingsView settings={settings} busy={loading || settingsBusy}
          engineBusy={status !== 'idle'}
          onChoose={() => updateSettings(settings, true)} onChange={updateSettings} />}
      </main>
    </div>
    {showNotation && <NotationDialog onClose={() => setShowNotation(false)} onImport={importNotation} study={study} fen={fen} />}
    {showReset && <ResetDialog onClose={() => setShowReset(false)} onReset={() => {
      updateStudy(newStudy(), 0)
      setShowReset(false)
    }} />}
  </div>
}

function ResetDialog({ onClose, onReset }: { onClose: () => void; onReset: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => element?.close()
  }, [])
  return <dialog ref={dialog} className="notation-dialog reset-dialog" onCancel={onClose}>
    <header className="panel-heading"><div><h2>Novo tabuleiro</h2><p>A partida aberta será substituída pela posição inicial.</p></div></header>
    <footer className="dialog-actions">
      <button className="control" onClick={onClose}>Cancelar</button>
      <button className="control accent" onClick={onReset}>Reiniciar tabuleiro</button>
    </footer>
  </dialog>
}
