# Estado da implementação

## ChessForge 0.2.0

A primeira entrega da fase 2 acrescenta um catálogo local à mesa de análise offline para Windows x64. A interface está em português brasileiro.

| Área | Implementado e verificado |
| --- | --- |
| Tabuleiro | Clique, arraste, promoção, roque, en passant, xeque-mate, empate, histórico, inversão e destaque de último lance |
| Notação | Importação de um PGN ou uma posição FEN, exportação e tratamento de dados inválidos |
| SQLite | Migração inicial, gravação e recuperação da sessão, orientação, caminho da engine e tema |
| Catálogo | Migração v2, importação de PGN em lotes, deduplicação, filtros, páginas de 30 partidas e abertura na mesa |
| Stockfish | Análise de uma posição via UCI. Perfis rápido, padrão e profundo, MultiPV, WDL quando disponível, cancelamento e apresentação em SAN |
| Windows | Executável x64 e instalador NSIS gerados nesta máquina. Executável validado com WebView2 no Windows build 26300 |

Pontos de entrada do projeto em [src/App.tsx](src/App.tsx), [src-tauri/src/main.rs](src-tauri/src/main.rs), [migração SQLite](src-tauri/migrations/001_initial.sql) e [workflow Windows](.github/workflows/windows.yml). Os testes estão em [src/domain](src/domain/), [tests](tests/) e nos módulos Rust. O [README](README.md) reúne as instruções para rodar e usar o aplicativo.

## Verificações realizadas

- 11 testes Vitest e 4 fluxos Playwright no Edge.
- 9 testes Rust, incluindo migração da versão anterior, deduplicação, paginação e integração com o Stockfish 19 oficial. Formatação e Clippy passaram.
- Verificação do executável compilado em WebView2, com análise real, cancelamento, exportação FEN e recuperação do estudo em uma segunda execução.
- O executável 0.2.0 migrou um banco v1 e importou 33 partidas de teste, reconheceu uma duplicata e rejeitou um registro com lance ilegal. Também foram verificados filtro, paginação, abertura, persistência após recarregar a janela e cancelamento de importação.

## Limites e próxima etapa

A mesa mantém uma sessão salva. O catálogo importa arquivos UTF-8 com várias partidas e valida a linha principal. Cada partida precisa ter de 1 a 2.048 meios-lances e até 256 KiB de PGN. PGNs com variantes permanecem no formato original para exportação, com visualização da linha principal e sem edição da árvore. A compilação local gerou instalador sem assinatura. O workflow remoto e a instalação ou desinstalação em uma máquina limpa ainda precisam de verificação.

O próximo incremento da fase 2 é importar partidas públicas por nome de usuário e sincronizá-las de forma incremental. Análise lance a lance, gráficos, fila e cache também constam no [roadmap](ROADMAP.md).
