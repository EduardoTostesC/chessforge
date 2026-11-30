# Estado da implementação

## ChessForge 0.4.0

A entrega `0.4.0` consolidou a fundação da fase 2 com endurecimento interno (UCI, SQLite, parser PGN, concorrência e shutdown), evolução visual e ergonômica completa da mesa de análise enxadrística, exposição integral dos metadados do banco de partidas e um painel real de **Visão geral**. A interface permanece integralmente em português brasileiro.

| Área | Implementado e verificado |
| --- | --- |
| Tabuleiro | Peças Staunton vetoriais SVG, clique, arraste na casa inteira, promoção acessível, anel de captura em *en passant*, roque, xeque-mate, empate, inversão (`F`), destaque de último lance, setas da engine e marcações/setas táticas com botão direito |
| Estudo e histórico | Faixas de jogadores com ratings, capturadas e saldo material; histórico com ECO/metadados e auto-scroll interno; atalhos `←`/`→`/`Home`/`End`/`↑`/`↓`/`F`; **Linha de exploração** não destrutiva no meio da partida ou em PGNs com variantes |
| Notação | Importação de PGN (exigindo `SetUp "1"` com `FEN`) ou posição FEN, cópia direta de PGN/FEN, exportação com nome sugerido e proteção global com `ErrorBoundary` |
| SQLite e Visão geral | Migrações v1→v4 com backfill de metadados PGN/remotos, `PRAGMA synchronous = NORMAL`, cache seguro de inicialização com revalidação de `user_version`, snapshots `Deferred` e painel **Visão geral** com estatísticas reais e partidas recentes |
| Catálogo | Importação PGN em lotes com contagem UTF-8 exata e recuperação de erros no stream, deduplicação, busca multi-termo sem acentos (jogador/evento/ECO), filtros por origem e resultado, contagem total, ratings/ECO/ritmo na tabela e exclusão em dois passos |
| Integrações | Sincronização incremental Chess.com e Lichess com pré-filtro de IDs conhecidos antes do Web Worker, isolamento de erros por partida, `SyncState::shutdown()` no encerramento do app e pausa persistente para HTTP 429 |
| Stockfish | Análise UCI com histórico completo de lances (`position fen ... moves ...`), `MultiPvTracker` (preservação de snapshot completo e scores exatos), posições terminais (`mate 0`/`cp 0`), limitação automática de threads pela CPU, encerramento gracioso, barra de avaliação vertical, barra WDL, PVs clicáveis e análise automática opcional |
| Windows | Executável x64 e instalador NSIS configurados para WebView2; testes de compilação, domínio, Rust, Stockfish 19 real e Playwright (bundle de produção via `vite preview`) verificados nesta máquina |

Pontos de entrada do projeto em [src/App.tsx](src/App.tsx), [src-tauri/src/main.rs](src-tauri/src/main.rs), [migrações SQLite](src-tauri/migrations/) e [workflow Windows](.github/workflows/windows.yml). Os testes estão em [src/domain](src/domain/), [tests](tests/) e nos módulos Rust. O [README](README.md) reúne as instruções para rodar e usar o aplicativo.

## Verificações realizadas na 0.4.0

- **Build e TypeScript (`npm run build`):** `tsc --noEmit` + `vite build` aprovados sem avisos (remoção de `@fontsource/noto-sans-symbols-2` reduziu ~673 KiB de fontes estáticas no bundle).
- **Vitest (`npm test`):** 17 testes aprovados em 4 arquivos (`chess`, `evaluation`, `material`, `pgn-stream`), cobrindo regras de xadrez, `SetUp "1"`, `mate 0`, curva logística da barra de avaliação, cálculo de material/capturas, extração/formatação de metadados, limite UTF-8, stubs sem lances e recuperação de aspas abertas no stream PGN.
- **Playwright (`npm run test:e2e`):** 7 fluxos aprovados no Microsoft Edge sobre o bundle de produção (`vite preview`, com Web Workers compilados reais), cobrindo tabuleiro, promoção, exportação, tema, cancelamento automático de engine ao navegar, linha de exploração, anel de captura *en passant*, PVs clicáveis, catálogo com metadados/exclusão, visão geral e sincronização online. Zero erros de console.
- **Rust (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`):** 21 testes unitários aprovados (incluindo migrações v1→v4 com backfill de PGN local e remoto, revalidação de banco substituído, `MultiPvTracker`, `PositionHistory` multi-lance, busca multi-termo sem acentos, exclusão e `overview`) + **1 teste `stockfish_smoke` aprovado com Stockfish 19 oficial** em posição inicial e partida multi-lance (`1. e4 e5 2. Nf3 Nc6`).
- **Auditoria de dependências:** `npm audit --audit-level=low` com 0 vulnerabilidades após remoção da dependência morta; `cargo audit --file src-tauri/Cargo.lock` com 0 vulnerabilidades (mantidos os 3 avisos multiplataforma fora do grafo Windows x64 documentados em [TESTING.md](TESTING.md)).
- **Auditoria visual comparativa:** 7 estados comparados antes (`0.3.0`) vs depois (`0.4.0`) em Edge 1440×940 e 1024×720, confirmando 0 px de scroll em 1440×940, correção do corte da sidebar em 1024px e legibilidade de peças, barra de avaliação e capturadas.

## Limites conhecidos e próxima etapa

- **Limites de verificação em ambiente real:** os testes E2E Playwright exercitam o bundle real e os Web Workers reais no Edge, mas simulam `__TAURI_INTERNALS__`; o empacotamento completo NSIS e a execução manual da janela nativa WebView2 da `0.4.0` em uma máquina Windows limpa (além do workflow remoto no GitHub Actions) permanecem pendentes de validação de distribuição.
- **Arquitetura de engine para o próximo salto:** o Stockfish ainda é iniciado por posição analisada (adequado para análise interativa sob demanda, porém custoso com análise automática intensiva e insuficiente para análise em lote de partidas inteiras). O próximo passo da Fase 2 — **análise lance a lance de partida completa com fila, cache SQLite, gráfico de avaliação, classificação de erros e métrica de precisão** — deverá evoluir `engine.rs` para processo Stockfish persistente (`ucinewgame`) com streaming de progresso via Tauri `Channel`.
- **Limites funcionais atuais:** cada partida no catálogo aceita 1 a 2.048 meios-lances e até 256 KiB de PGN em UTF-8; PGNs com variantes preservam o arquivo original e permitem exploração temporária sem edição persistente da árvore; a exclusão de partidas sincronizadas recentes não grava tombstone; a ordenação do catálogo ainda segue a ordem de importação (`id DESC`).
- **Expansão Mobile:** a versão para Android e iOS foi formalizada como **Fase 7** do [Roadmap](ROADMAP.md) com arquitetura e pré-requisitos detalhados em [MOBILE.md](MOBILE.md).
