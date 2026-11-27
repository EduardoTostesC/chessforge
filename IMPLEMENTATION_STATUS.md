# Estado da implementação

## ChessForge 0.3.0

A fase 2 acrescentou catálogo local e sincronização de partidas públicas à mesa de análise offline para Windows x64. A interface está em português brasileiro.

| Área | Implementado e verificado |
| --- | --- |
| Tabuleiro | Clique, arraste, promoção, roque, en passant, xeque-mate, empate, histórico, inversão e destaque de último lance |
| Notação | Importação de um PGN ou uma posição FEN, exportação e tratamento de dados inválidos |
| SQLite | Migração inicial, gravação e recuperação da sessão, orientação, caminho da engine e tema |
| Catálogo | Migração v2, importação de PGN em lotes, deduplicação, filtros, páginas de 30 partidas e abertura na mesa |
| Integrações | Migração v3, sincronização incremental com Chess.com e Lichess, origem das partidas, metadados por plataforma e cancelamento |
| Stockfish | Análise de uma posição via UCI. Perfis rápido, padrão e profundo, MultiPV, WDL quando disponível, cancelamento e apresentação em SAN |
| Windows | Executável x64 e instalador NSIS gerados nesta máquina. Executável validado com WebView2 no Windows build 26300 |

Pontos de entrada do projeto em [src/App.tsx](src/App.tsx), [src-tauri/src/main.rs](src-tauri/src/main.rs), [migração SQLite](src-tauri/migrations/001_initial.sql) e [workflow Windows](.github/workflows/windows.yml). Os testes estão em [src/domain](src/domain/), [tests](tests/) e nos módulos Rust. O [README](README.md) reúne as instruções para rodar e usar o aplicativo.

## Verificações realizadas

- 11 testes Vitest e 5 fluxos Playwright no Edge.
- 18 testes Rust, incluindo migrações, transações, cache, cancelamento, interpretação de HTTP 429 e integração com o Stockfish 19 oficial. Formatação e Clippy passaram.
- Verificação do executável compilado em WebView2, com análise real, cancelamento, exportação FEN e recuperação do estudo em uma segunda execução.
- O executável 0.2.0 migrou um banco v1 e importou 33 partidas de teste, reconheceu uma duplicata e rejeitou um registro com lance ilegal. Também foram verificados filtro, paginação, abertura, persistência após recarregar a janela e cancelamento de importação.
- Em um perfil Windows isolado, o executável 0.3.0 importou 21 partidas do Chess.com e 15 do Lichess usando as APIs reais. A repetição reaproveitou cinco arquivos mensais e encontrou 15 duplicatas no intervalo do Lichess, sem novos registros. Também foram confirmados cancelamento, origem no catálogo, ratings, modalidades, controles de tempo, integridade SQLite e chaves estrangeiras.
- A auditoria encontrou RUSTSEC-2026-0459 no SQLite da versão anterior. O projeto atualizou `libsqlite3-sys` para 0.40.0 e a nova varredura passou sem vulnerabilidades conhecidas nos arquivos de trava. Três avisos RustSec permanecem no lockfile, fora do grafo Windows x64. [Detalhes da auditoria](TESTING.md)

## Limites e próxima etapa

A mesa mantém uma sessão salva. O catálogo importa arquivos UTF-8 com várias partidas e valida a linha principal. Cada partida precisa ter de 1 a 2.048 meios-lances e até 256 KiB de PGN. PGNs com variantes permanecem no formato original para exportação, com visualização da linha principal e sem edição da árvore. A compilação local gerou instalador sem assinatura. O workflow remoto e a instalação ou desinstalação em uma máquina limpa ainda precisam de verificação.

A sincronização recebe partidas públicas concluídas de xadrez clássico. O modo incremental do Lichess pode exigir revisão manual do histórico para partidas antigas que terminem após a janela de sete dias. O próximo incremento é a análise lance a lance, com fila, cache e métricas de avaliação. [Roadmap](ROADMAP.md)
