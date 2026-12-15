# Metas e Histórico de Ratings (`RATING_GOALS.md`)

> **Versão:** `1.0.0-rc.4` (SQLite `v19`: `player_rating_history` e `training_goals`)

---

## 1. Separação Rigorosa por Plataforma e Modalidade

Sistemas de rating diferentes não são diretamente equivalentes. O ChessForge garante por schema e interface:

- Cada registro em `player_rating_history` armazena: `profile_key`, `platform` (`chesscom`, `lichess`, `fide`, `cbx`, `club`, `other`, `chessforge_tactics`), `modality` (`Bullet`, `Blitz`, `Rapid`, `Classical`, `Correspondence`, `Daily`, `Tactics`, `Other`), `rating_value`, `source` (`manual`, `public_import`, `diagnostic`, `system`), `is_provisional` e `reference_date`.
- Na tela **Minha evolução**, cada par `(plataforma, modalidade)` gera sua própria série histórica e gráfico independente.
- O rating tático interno jamais substitui ou se mistura ao rating de partidas.
- Nunca é calculado um "rating global médio" combinando escalas incompatíveis.

---

## 2. Metas de Curto, Médio e Longo Prazo

- O jogador pode cadastrar metas de rating com prazos personalizáveis (sugestão inicial: 3, 6 e 12 meses) **ou** metas práticas sem rating (resolver exercícios, dominar repertório, concluir um livro, melhorar finais, reduzir erros graves, participar de campeonato, analisar partidas).
- Iniciantes sem rating nunca são obrigados a criar metas numéricas.
- **Honestidade e realismo construtivo:** o ChessForge **não promete** que uma meta será atingida e **não inventa projeções artificiais de rating**. Quando uma meta numérica parece muito ambiciosa frente ao prazo e às horas semanais disponíveis (`evaluate_goal_realism`), o aplicativo apresenta uma nota construtiva sugerindo marcos intermediários.
- **Preservação de histórico:** editar ou arquivar metas nunca apaga registros anteriores de rating ou sessões concluídas.
