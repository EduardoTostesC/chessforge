import { Activity, BookOpen, Brain, ChartNoAxesCombined, ChevronDown, CloudDownload, Compass, Crosshair, Database, Flame, GraduationCap, LayoutDashboard, PanelLeftClose, PanelLeftOpen, Settings2, Trophy } from 'lucide-react'
import pkg from '../../package.json'

export type View = 'overview' | 'analysis' | 'review' | 'intelligence' | 'openings' | 'academy' | 'coach' | 'proprep' | 'catalog' | 'integrations' | 'settings'

const modules = ['Biblioteca de livros', 'Sincronização LAN P2P', 'Versão iOS']

export function Sidebar({ view, setView, collapsed, toggle }: {
  view: View; setView: (view: View) => void; collapsed: boolean; toggle: () => void
}) {
  const buttons = [
    { key: 'overview', label: 'Visão geral', Icon: LayoutDashboard },
    { key: 'analysis', label: 'Análise de partidas', Icon: ChartNoAxesCombined },
    { key: 'review', label: 'Revisão e fila', Icon: Activity },
    { key: 'intelligence', label: 'Player Intelligence', Icon: Brain },
    { key: 'openings', label: 'Aberturas e repertório', Icon: BookOpen },
    { key: 'academy', label: 'Academia', Icon: GraduationCap },
    { key: 'coach', label: 'Treinador adaptativo', Icon: Compass },
    { key: 'proprep', label: 'Preparação Pro', Icon: Trophy },
    { key: 'catalog', label: 'Banco de partidas', Icon: Database },
    { key: 'integrations', label: 'Integrações', Icon: CloudDownload },
    { key: 'settings', label: 'Configurações', Icon: Settings2 },
  ] as const

  return <aside className="sidebar">
    <div className="brand">
      <span className="brand-icon" aria-hidden><Flame size={22} strokeWidth={2.5} /></span>
      <span className="brand-type">Chess<span>Forge</span><small>Estúdio de xadrez</small></span>
    </div>
    <nav aria-label="Navegação principal">
      <p className="sidebar-label">Espaço de trabalho</p>
      {buttons.map(({ key, label, Icon }) => <button key={key} type="button" className="nav-item" title={label} aria-label={label}
        aria-current={view === key ? 'page' : undefined} onClick={() => setView(key)}><Icon size={18} /><span>{label}</span></button>)}
      <details className="roadmap-menu">
        <summary><Crosshair size={17} /><span>Módulos planejados</span><ChevronDown size={14} className="menu-chevron" /></summary>
        <ul>{modules.map((module) => <li key={module}>{module}</li>)}</ul>
      </details>
    </nav>
    <div className="sidebar-bottom">
      <span className="version">ChessForge <span>v{pkg.version}</span></span>
      <button type="button" className="icon-button sidebar-toggle" onClick={toggle} aria-label={collapsed ? 'Expandir menu' : 'Recolher menu'}>
        {collapsed ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}
      </button>
    </div>
  </aside>
}
