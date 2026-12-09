# Design System — ChessForge (`DESIGN_SYSTEM.md`)

Sistema visual centralizado do **ChessForge** (`1.0.0-rc.3+`), orientado ao jogador de xadrez em **Windows x64** e **Android (`arm64-v8a`)**, com suporte nativo aos temas **Escuro** e **Claro** e aderência prática a critérios **WCAG 2.2 AA** aplicáveis.

---

## 1. Tokens Visuais Centralizados (`src/styles.css`)

### Superfícies e Cores Semânticas
| Token | Tema Escuro (`[data-theme="dark"]`) | Tema Claro (`[data-theme="light"]`) | Uso |
| --- | --- | --- | --- |
| `--bg` | `#121513` | `#f4f5f2` | Fundo principal da janela |
| `--panel` | `#181c19` | `#ffffff` | Cards, painéis e modais |
| `--surface` | `#1f2420` | `#ecefe9` | Campos, controles secundários e barras internas |
| `--text` | `#f0f3ef` | `#171c18` | Texto primário (alto contraste) |
| `--muted` | `#9ca89e` | `#525e55` | Metadados e subtítulos |
| `--accent` | `#d8f07a` | `#3d6815` | Ação principal única por região e foco |
| `--border` | `rgba(255, 255, 255, 0.08)` | `rgba(18, 28, 20, 0.11)` | Divisórias sutis (sem excesso de bordas) |
| `--tone-best` | `#4ade80` | `#15803d` | Melhor lance / acerto |
| `--tone-good` | `#a3e635` | `#4d7c0f` | Bom lance |
| `--tone-inaccuracy` | `#facc15` | `#a16207` | Imprecisão / atenção |
| `--tone-mistake` | `#fb923c` | `#c2410c` | Erro |
| `--tone-blunder` | `#f87171` | `#b91c1c` | Erro grave / falha crítica |

### Tipografia, Escala e Raios
- **Texto e UI:** `Instrument Sans Variable` (títulos `1.25–1.65rem`, corpo `0.92–0.96rem`, rótulos `0.78–0.84rem`).
- **Notação enxadrística e números tabulares:** `Geist Mono Variable` com `font-variant-numeric: tabular-nums`.
- **Escala de espaçamento:** `--space-1: 4px`, `--space-2: 8px`, `--space-3: 12px`, `--space-4: 16px`, `--space-5: 20px`, `--space-6: 24px`.
- **Raios:** `--radius-sm: 8px`, `--radius-md: 12px`, `--radius-lg: 16px`, `--radius-pill: 999px`.

---

## 2. Componentes Reutilizáveis e Padrões

- **Hierarquia de botões:** no máximo **1 botão `.control.accent`** (ação principal) por painel; ações secundárias usam `.control` ou `.control.subtle`; ações destrutivas exigem confirmação explícita.
- **Divulgação progressiva (`.advanced-details`):** elemento nativo `<details class="advanced-details">` com `<summary>` acessível por teclado para detalhes técnicos (`NNUE`, `CPL`, `hash`, `cache`, `cf-eval-v1`), mantendo a superfície principal limpa.
- **Modo de concentração (`.focus-mode`):** oculta barras superiores secundárias e cards periféricos para centralizar o tabuleiro, a barra de avaliação e a ação em curso, sempre mantendo controle visível de saída e acessibilidade.
- **Acessibilidade e movimento:** anel `:focus-visible` explícito em `2px solid var(--accent)`, alvos táteis `>= 40px` no mobile, nunca depender apenas de cor (sempre combinar símbolo + texto), e suporte a `@media (prefers-reduced-motion: reduce)`.
