import {
  Activity,
  BookMarked,
  BookOpen,
  ChartNoAxesCombined,
  ChevronDown,
  CloudDownload,
  Compass,
  Crosshair,
  Crown,
  Database,
  Flame,
  LayoutDashboard,
  Library,
  PanelLeftClose,
  PanelLeftOpen,
  Settings2,
  Shield,
  Swords,
  Trophy,
} from 'lucide-react'
import pkg from '../../package.json'

export type View =
  | 'overview'
  | 'tactics'
  | 'openings'
  | 'middlegame'
  | 'endgames'
  | 'books'
  | 'library'
  | 'tournaments'
  | 'analysis'
  | 'catalog'
  | 'coach'
  | 'reviews'
  | 'integrations'
  | 'settings'

const plannedModules = ['Sincronização LAN P2P', 'Versão iOS', 'Pacotes comunitários assinados']

export function Sidebar({
  view,
  setView,
  collapsed,
  toggle,
}: {
  view: View
  setView: (view: View) => void
  collapsed: boolean
  toggle: () => void
}) {
  const academyButtons = [
    { key: 'overview', label: 'Visão geral', Icon: LayoutDashboard, priority: false },
    { key: 'tactics', label: 'Táticas', Icon: Swords, priority: true },
    { key: 'openings', label: 'Aberturas', Icon: BookOpen, priority: true },
    { key: 'middlegame', label: 'Meio-jogo', Icon: Shield, priority: false },
    { key: 'endgames', label: 'Finais', Icon: Crown, priority: true },
    { key: 'books', label: 'Livros', Icon: BookMarked, priority: true },
    { key: 'library', label: 'Biblioteca', Icon: Library, priority: false },
    { key: 'tournaments', label: 'Campeonatos', Icon: Trophy, priority: true },
  ] as const

  const studioButtons = [
    { key: 'analysis', label: 'Análise', Icon: ChartNoAxesCombined },
    { key: 'catalog', label: 'Banco de partidas', Icon: Database },
    { key: 'coach', label: 'Treinador pessoal', Icon: Compass },
    { key: 'reviews', label: 'Revisões', Icon: Activity },
    { key: 'integrations', label: 'Integrações', Icon: CloudDownload },
    { key: 'settings', label: 'Configurações', Icon: Settings2 },
  ] as const

  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-icon" aria-hidden>
          <Flame size={22} strokeWidth={2.5} />
        </span>
        <span className="brand-type">
          Chess<span>Forge</span>
          <small>Academia de xadrez</small>
        </span>
      </div>
      <nav aria-label="Navegação principal">
        <p className="sidebar-label">Academia</p>
        {academyButtons.map(({ key, label, Icon }) => (
          <button
            key={key}
            type="button"
            className="nav-item"
            title={label}
            aria-label={label}
            aria-current={view === key ? 'page' : undefined}
            onClick={() => setView(key)}
          >
            <Icon size={18} />
            <span>{label}</span>
          </button>
        ))}

        <p className="sidebar-label">Estúdio e Dados</p>
        {studioButtons.map(({ key, label, Icon }) => (
          <button
            key={key}
            type="button"
            className="nav-item"
            title={label}
            aria-label={label}
            aria-current={view === key ? 'page' : undefined}
            onClick={() => setView(key)}
          >
            <Icon size={18} />
            <span>{label}</span>
          </button>
        ))}

        <details className="roadmap-menu">
          <summary>
            <Crosshair size={17} />
            <span>Módulos planejados</span>
            <ChevronDown size={14} className="menu-chevron" />
          </summary>
          <ul>
            {plannedModules.map((module) => (
              <li key={module}>{module}</li>
            ))}
          </ul>
        </details>
      </nav>
      <div className="sidebar-bottom">
        <span className="version">
          ChessForge <span>v{pkg.version}</span>
        </span>
        <button
          type="button"
          className="icon-button sidebar-toggle"
          onClick={toggle}
          aria-label={collapsed ? 'Expandir menu' : 'Recolher menu'}
        >
          {collapsed ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}
        </button>
      </div>
    </aside>
  )
}
