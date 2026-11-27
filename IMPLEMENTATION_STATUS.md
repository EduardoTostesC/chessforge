# Estado da implementação

## ChessForge 0.1.0

A primeira entrega está concentrada na mesa de análise offline para Windows x64. A interface está em português brasileiro.

| Área | Implementado e verificado |
| --- | --- |
| Tabuleiro | Clique, arraste, promoção, roque, en passant, xeque-mate, empate, histórico, inversão e destaque de último lance |
| Notação | Importação de um PGN ou uma posição FEN, exportação e tratamento de dados inválidos |
| SQLite | Migração inicial, gravação e recuperação da sessão, orientação, caminho da engine e tema |
| Stockfish | Análise de uma posição via UCI. Perfis rápido, padrão e profundo, MultiPV, WDL quando disponível, cancelamento e apresentação em SAN |
| Windows | Executável x64 e instalador NSIS gerados nesta máquina. Executável validado com WebView2 no Windows build 26300 |

Pontos de entrada do projeto em [src/App.tsx](src/App.tsx), [src-tauri/src/main.rs](src-tauri/src/main.rs), [migração SQLite](src-tauri/migrations/001_initial.sql) e [workflow Windows](.github/workflows/windows.yml). Os testes estão em [src/domain](src/domain/), [tests](tests/) e nos módulos Rust. O [README](README.md) reúne as instruções para rodar e usar o aplicativo.

## Verificações realizadas

- 7 testes Vitest e 3 fluxos Playwright no Edge.
- 6 testes Rust, incluindo o teste de integração com o Stockfish 19 oficial. Formatação e Clippy passaram.
- Verificação do executável compilado em WebView2, com análise real, cancelamento, exportação FEN e recuperação do estudo em uma segunda execução.

## Limites e próxima etapa

A tela mantém uma sessão salva. A importação é de uma partida por vez. PGNs com variantes permanecem no formato original para exportação, com visualização da linha principal e sem edição da árvore. Os módulos de treino, as integrações externas e a análise lance a lance constam no [roadmap](ROADMAP.md). A compilação local gerou instalador sem assinatura. O workflow remoto e a instalação ou desinstalação em uma máquina limpa ainda precisam de verificação.

A fase 2 começa pelo catálogo SQLite de partidas com importação e deduplicação. Esse catálogo dará suporte à sincronização incremental e à análise lance a lance.
