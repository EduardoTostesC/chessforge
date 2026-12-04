# Paridade Multiplataforma Windows ↔ Android (`PLATFORM_PARITY.md`)

Matriz arquitetural e funcional que assegura paridade entre **Windows x64** e **Android (`arm64-v8a`)** em todos os módulos do **ChessForge**, incluindo o **ChessForge Interactive Books**.

---

## 1. Matriz de Paridade Funcional

| Capacidade | Windows x64 | Android (`arm64-v8a`) | Estratégia Técnica Compartilhada |
| --- | --- | --- | --- |
| **Banco SQLite `v18` (WAL + FTS5)** | Sim (`%LOCALAPPDATA%\app.chessforge.desktop`) | Sim (`app_local_data_dir` Android) | Mesmo crate `rusqlite` (`bundled` + `backup`) e mesmas 18 migrações transacionais. |
| **Validação de Regras Enxadrísticas** | Sim (`chess.js` + `cozy-chess`) | Sim (`chess.js` + `cozy-chess`) | Dupla validação idêntica antes de persistência ou envio à engine. |
| **Navegação nos 14 Módulos** | Barra lateral expansível (`Sidebar.tsx`) | Barra inferior (`Início`, `Táticas`, `Aberturas`, `Finais`) + gaveta tátil `Mais` (`MobileBottomNav.tsx`) | Todas as 14 rotas acessíveis em 1–2 toques, suporte ao botão físico/gestual **Voltar** (`popstate`) e `0px` de overflow horizontal em `390×844`. |
| **Aba Independente `Livros` (4 Modos)** | Sim | Sim | Estante com 11 categorias, Curso Interativo, Treinamento (20 tipos pedagógicos) e Revisão FSRS-5 100% compartilhados. |
| **Modo 1 — Leitura Acompanhada** | **Lado a lado** (`books-companion-split`: PDF à esquerda, tabuleiro à direita) | **Painéis alternáveis adaptativos** (`Página Original & Referências` ↔ `Tabuleiro Interativo & Notas`) | Layout responsivo automático sem comprimir o tabuleiro tátil em telas verticais. |
| **Pacotes de Livros (`cf-book-pack-v1`)** | Autoria/importação/exportação + uso offline | Instalação direta e uso 100% offline | Processamento documental pesado ocorre no Windows/dev; o Android consome o pacote JSON validado sem reextrair documentos. |
| **Tabuleiro Interativo e Exploração** | Mouse + Teclado + Clique direito (setas/casas) | **Pointer Events** táteis (*tap-to-move*, arraste com dedo, `pointercancel`, promoção tátil) | Componente único `Board.tsx` com suporte a `pedagogicalArrows` e `highlightedSquares`. |
| **Engine Stockfish UCI** | `DesktopProcessBackend` (`stockfish.exe` externo com Windows Job Object) | `AndroidNativeLibraryBackend` (`libstockfish.so` em `nativeLibraryDir`, compatível com W^X/SELinux + controle térmico/bateria) | Mesma trait `EngineBackend`, mesma fila persistente e mesmo cache SHA-256. |
| **Academias (Táticas, Aberturas, Meio-jogo, Finais) & Biblioteca** | Completo offline | Completo offline (com pacotes compactos opcionais) | Mesmo núcleo Rust e agendamento unificado **FSRS-5** (`fsrs-5-v1`). |
| **Sincronização Chess.com / Lichess** | `reqwest` + `native-tls` | `reqwest` + `rustls` | Mesmos provedores incrementais, retomada HTTP 429 e tombstones. |
| **Transporte de Progresso (`cf-backup-v1`)** | Exportar / Inspecionar / Importar / Mesclar / Restaurar | Exportar (SAF / Share) / Inspecionar / Importar / Mesclar / Restaurar | Snapshot SQLite Online Backup API + Argon2id + XChaCha20-Poly1305, preservando `engine_path` local de cada plataforma e sincronizando `book_progress`, notas e revisões. |

---

## 2. Limites Reais Documentados entre Plataformas

1. **Cadastro de múltiplas engines externas simultâneas (`engines_hub.rs`):** disponível irrestritamente para executáveis `.exe` arbitrários no Windows; no Android, o políticas W^X/SELinux restringem binários executáveis ao diretório assinado `nativeLibraryDir` (`libstockfish*.so`).
2. **Tablebases Syzygy:** no Android recomendam-se pacotes compactos de **3–4 peças (~70 MB)** ou **3–5 peças (~1 GiB)** conforme armazenamento disponível; conjuntos de 6–7 peças destinam-se a armazenamento desktop.
3. **Verificação em hardware Android físico:** a compilação NDK `arm64-v8a`, os contratos Rust/SQLite e os testes E2E em viewport `390×844` / `844×390` estão verificados automaticamente; testes presenciais em aparelho físico permanecem como etapa obrigatória pré-release `1.0.0`.
