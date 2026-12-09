# Diretrizes de Experiência do Usuário — ChessForge (`UX_GUIDELINES.md`)

---

## 1. Divulgação Progressiva em 4 Camadas

1. **Camada 1 — Essenciais (sempre visíveis):** tabuleiro, quem joga, barra de avaliação real, ação principal da tela e progresso imediato.
2. **Camada 2 — Complementares (ao lado ou em abas claras):** lances da partida, alternativas clicáveis, filtros básicos, diagnóstico resumido e recomendações práticas.
3. **Camada 3 — Avançadas (em painéis secundários / subabas dedicadas):** gerenciamento da fila de análise, reprocessamento em lote, consultas posicionais/FTS5, sondagem Syzygy, gerenciamento de pacotes e preparação contra adversários.
4. **Camada 4 — Técnicas e Administrativas (`<details>` e `Configurações → Sobre e diagnóstico`):** versão de schema SQLite, `algoVersion` (`cf-eval-v1`), rede `NNUE`, contagem de nós/s, tamanho do banco e exportação sanitizada de diagnóstico JSON.

> **Regra de ouro:** nunca ocultar avisos críticos de erro, indisponibilidade de engine, baixa confiança de avaliação ou perda potencial de dados.

---

## 2. Padronização de Linguagem (`pt-BR` Natural)

| Termo Técnico Interno (Camada 3/4) | Rótulo Natural na Interface (Camada 1/2) |
| --- | --- |
| `Tactical Academy` | **Táticas** / **Academia de Táticas** |
| `Opening Academy` / `Opening Intelligence` | **Aberturas** / **Meu repertório** / **Explorador de aberturas** |
| `Strategy Academy` | **Meio-jogo** |
| `Endgame Academy` | **Finais** |
| `Player Intelligence` | **Diagnóstico do jogador** |
| `FSRS-5` | **Revisão espaçada** |
| `Fila persistente de análise` | **Fila de análise** |
| `MultiPV` | **Linhas alternativas** |
| `ΔW` (`winPctLoss`) | **Perda estimada de chance de vitória** *(em `p.p.`, nunca confundida com diferença de precisão)* |
| `CPL` / `ACPL` | **Perda em centipeões** / **Perda média (cp)** |
| `WDL` | **Chance estimada (Vitória / Empate / Derrota)** |
| `Blunder` | **Erro grave** *(opção `"Capivarada"` disponível em Configurações → Treinamento)* |
| `Banco de partidas` | **Minhas partidas** |
| `Pipeline editorial` / `cf-book-pack-v1` | **Gerenciar conteúdo** |

---

## 3. Ergonomia Mobile (Android)

- Barra inferior de 5 destinos orientados à intenção do jogador (**`Início`**, **`Treinar`**, **`Analisar`**, **`Estudar`**, **`Mais`**) com gaveta categorizada para alcançar todos os 14 módulos em 1–2 toques.
- Conteúdo principal sempre respeita `padding-bottom` dinâmico + `env(safe-area-inset-bottom)` para que nenhum botão ou lance fique oculto atrás da barra inferior.
- Zero overflow horizontal em `360×800`, `390×844`, `412×915` e orientação horizontal (`844×390`).
