import {
  Activity,
  BookMarked,
  BookOpen,
  ChartNoAxesCombined,
  CloudDownload,
  Compass,
  Crown,
  Database,
  LayoutDashboard,
  Library,
  MoreHorizontal,
  Settings2,
  Shield,
  Swords,
  Trophy,
  X,
} from 'lucide-react'
import type { View } from './Sidebar'

const PRIMARY_TABS: { key: View; label: string; Icon: typeof LayoutDashboard }[] = [
  { key: 'overview', label: 'Início', Icon: LayoutDashboard },
  { key: 'tactics', label: 'Táticas', Icon: Swords },
  { key: 'openings', label: 'Aberturas', Icon: BookOpen },
  { key: 'endgames', label: 'Finais', Icon: Crown },
]

const MORE_ITEMS: { key: View; label: string; description: string; Icon: typeof Activity }[] = [
  { key: 'books', label: 'Livros', description: 'Livros interativos, leitura acompanhada, curso, treino e revisão', Icon: BookMarked },
  { key: 'tournaments', label: 'Campeonatos', description: 'Cursos competitivos, torneios, adversários e relatórios', Icon: Trophy },
  { key: 'middlegame', label: 'Meio-jogo', description: 'Estratégia, estruturas de peões, ataque e defesa', Icon: Shield },
  { key: 'library', label: 'Biblioteca', description: 'Partidas históricas de GMs, coleções, estudos e pacotes', Icon: Library },
  { key: 'analysis', label: 'Análise', description: 'Tabuleiro de estudo, Stockfish e avaliação', Icon: ChartNoAxesCombined },
  { key: 'catalog', label: 'Banco de partidas', description: 'Catálogo local e busca FTS5/posicional', Icon: Database },
  { key: 'coach', label: 'Treinador pessoal', description: 'Plano adaptativo e Player Intelligence', Icon: Compass },
  { key: 'reviews', label: 'Revisões', description: 'Revisão lance a lance, fila e retenção FSRS-5', Icon: Activity },
  { key: 'integrations', label: 'Integrações', description: 'Sincronização Chess.com e Lichess', Icon: CloudDownload },
  { key: 'settings', label: 'Configurações', description: 'Tema, engine, backups e privacidade', Icon: Settings2 },
]

export function MobileBottomNav({
  view,
  moreOpen,
  onSelect,
  onToggleMore,
}: {
  view: View
  moreOpen: boolean
  onSelect: (view: View) => void
  onToggleMore: (open: boolean) => void
}) {
  const isMoreActive = MORE_ITEMS.some((item) => item.key === view)

  return (
    <>
      {moreOpen && (
        <div
          className="mobile-sheet-backdrop"
          role="presentation"
          onClick={() => onToggleMore(false)}
        >
          <section
            className="mobile-sheet"
            role="dialog"
            aria-modal="true"
            aria-label="Mais módulos do ChessForge"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="mobile-sheet-header">
              <h2>Mais módulos</h2>
              <button
                type="button"
                className="icon-button"
                aria-label="Fechar menu"
                onClick={() => onToggleMore(false)}
              >
                <X size={18} />
              </button>
            </header>
            <div className="mobile-sheet-grid">
              {MORE_ITEMS.map(({ key, label, description, Icon }) => (
                <button
                  key={key}
                  type="button"
                  className={view === key ? 'mobile-sheet-item active' : 'mobile-sheet-item'}
                  onClick={() => {
                    onToggleMore(false)
                    onSelect(key)
                  }}
                >
                  <Icon size={20} />
                  <div>
                    <strong>{label}</strong>
                    <small>{description}</small>
                  </div>
                </button>
              ))}
            </div>
          </section>
        </div>
      )}

      <nav className="mobile-bottom-nav" aria-label="Navegação inferior mobile">
        {PRIMARY_TABS.map(({ key, label, Icon }) => (
          <button
            key={key}
            type="button"
            className={view === key ? 'mobile-nav-item active' : 'mobile-nav-item'}
            aria-current={view === key ? 'page' : undefined}
            onClick={() => {
              onToggleMore(false)
              onSelect(key)
            }}
          >
            <Icon size={20} />
            <span>{label}</span>
          </button>
        ))}
        <button
          type="button"
          className={moreOpen || isMoreActive ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-expanded={moreOpen}
          onClick={() => onToggleMore(!moreOpen)}
        >
          <MoreHorizontal size={20} />
          <span>Mais</span>
        </button>
      </nav>
    </>
  )
}
