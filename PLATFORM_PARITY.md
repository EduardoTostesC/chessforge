# Paridade Multiplataforma Windows ↔ Android (`PLATFORM_PARITY.md`)

Matriz arquitetural e funcional que assegura paridade entre **Windows x64** e **Android (`arm64-v8a`)** em todos os **14 módulos** do **ChessForge `1.0.0-rc.2`**, incluindo **Stockfish 19 embarcado de fábrica** e **13 livros interativos pré-instalados** (uso imediato offline sem instalações externas).

---

## 1. Matriz de Paridade Funcional (`1.0.0-rc.2`)

| Capacidade | Windows x64 | Android (`arm64-v8a`) | Estratégia Técnica Compartilhada |
| --- | --- | --- | --- |
| **Instalação Tudo-em-Um (Zero Config)** | Instalador NSIS (`.exe`) + Portátil (`.zip`) com **Stockfish 19** incluso (`stockfish/stockfish-windows-x86-64.exe`) | APK `arm64-v8a` com **Stockfish 19** incluso (`lib/arm64-v8a/libstockfish.so`, `extractNativeLibs="true"` + `useLegacyPackaging = true`) | `detect_bundled_stockfish()` autodescobre a engine nativa no 1º clique sem exigir download adicional do usuário; avisos GPLv3 em `licenses/stockfish/`. |
| **Banco SQLite `v18` (WAL + FTS5)** | Sim (`%LOCALAPPDATA%\app.chessforge.desktop`) | Sim (`app_local_data_dir` Android) | Mesmo crate `rusqlite` (`bundled` + `backup`) e mesmas 18 migrações transacionais (`001_initial.sql` → `018_interactive_books.sql`). |
| **Validação de Regras Enxadrísticas** | Sim (`chess.js` + `cozy-chess`) | Sim (`chess.js` + `cozy-chess`) | Dupla validação independente antes de persistência ou envio à engine. |
| **Navegação nos 14 Módulos** | Barra lateral expansível (`Sidebar.tsx`) | Barra inferior (`Início`, `Táticas`, `Aberturas`, `Finais`) + gaveta tátil `Mais` (`MobileBottomNav.tsx`) | Todas as 14 rotas acessíveis em 1–2 toques, suporte ao botão físico/gestual **Voltar** (`popstate`) e `0px` de overflow horizontal em `390×844` e `844×390`. |
| **Visão Geral (`OverviewView.tsx`)** | Painel real SQLite (ratings, precisão, V/E/D, aberturas, FSRS-5, livros, torneios, próxima ação) | Idêntico com layout responsivo vertical | Comando nativo `load_dashboard_snapshot` consultando SQLite local em tempo real. |
| **Aba Independente `Livros` (4 Modos)** | **13 livros pré-instalados** (11 categorias + *Caderno Tático I* e *Caderno Tático II*) | **13 livros pré-instalados** 100% offline | Estante com 11 categorias, Curso Interativo, Treinamento (20 tipos pedagógicos) e Revisão FSRS-5 100% compartilhados. |
| **Modo 1 — Leitura Acompanhada** | **Lado a lado** (`books-companion-split`: PDF à esquerda, tabuleiro à direita) | **Painéis alternáveis adaptativos** (`Página Original & Referências` ↔ `Tabuleiro Interativo & Notas`) | Layout responsivo automático sem comprimir o tabuleiro tátil em telas verticais. |
| **Pacotes de Livros (`cf-book-pack-v1`)** | Autoria/importação/exportação + uso offline | Instalação direta e uso 100% offline | Processamento documental pesado ocorre no Windows/dev (`tools/book_pipeline/`); o Android consome o pacote JSON validado sem reextrair PDFs. |
| **Tabuleiro Interativo e Exploração** | Mouse + Teclado + Clique direito (setas/casas) | **Pointer Events** táteis (*tap-to-move*, arraste com dedo, `pointercancel`, promoção tátil) | Componente único `Board.tsx` com suporte a `pedagogicalArrows` e `highlightedSquares`. |
| **Engine Stockfish 19 UCI** | `DesktopProcessBackend` (Stockfish 19 embarcado ou `.exe` personalizado + Windows Job Object) | `AndroidNativeLibraryBackend` (`libstockfish.so` embarcado em `nativeLibraryDir`, compatível com W^X/SELinux + controle térmico/bateria) | Mesma trait `EngineBackend`, mesma fila persistente e mesmo cache SHA-256. |
| **Academias (Táticas, Aberturas, Meio-jogo, Finais) & Biblioteca** | Completo offline | Completo offline (com pacotes compactos opcionais) | Mesmo núcleo Rust e agendamento unificado **FSRS-5** (`fsrs-5-v1`). |
| **Diagnóstico Técnico e Suporte** | `SettingsView.tsx` + exportação JSON sanitizada (sem credenciais/paths privados) | Idêntico (inclui status térmico/bateria e `libstockfish.so`) | Comando nativo `get_technical_diagnostics`. |
| **Sincronização Chess.com / Lichess** | `reqwest` + `native-tls` (opcional) | `reqwest` + `rustls` (opcional) | Mesmos provedores incrementais, retomada HTTP 429 e tombstones. |
| **Transporte de Progresso (`cf-backup-v1`)** | Exportar / Inspecionar / Importar / Mesclar / Restaurar | Exportar (SAF / Share) / Inspecionar / Importar / Mesclar / Restaurar | Snapshot SQLite Online Backup API + Argon2id + XChaCha20-Poly1305 (`v6`–`v18`), preservando `engine_path` local de cada plataforma. |
| **Automação de CI/CD GitHub Actions** | [`.github/workflows/windows.yml`](.github/workflows/windows.yml) + [`.github/workflows/release.yml`](.github/workflows/release.yml) | [`.github/workflows/android.yml`](.github/workflows/android.yml) + [`.github/workflows/release.yml`](.github/workflows/release.yml) | Staging automático com validação SHA-256 do Stockfish 19 oficial em ambas as plataformas. |

---

## 2. Evidências Automatizadas de Paridade (`2026-12-08`, `1.0.0-rc.2`)

- **Suíte E2E Multi-Viewport (`29/29` Playwright):** valida todos os 14 módulos em desktop (`1440×900`) e mobile retrato/paisagem (`390×844` e `844×390`) com `0px` de overflow horizontal, gaveta `Mais`, botão `Voltar` (`popstate`), gestos *Pointer Events* (`tap-to-move`, arraste e `pointercancel`), painéis alternáveis em `Livros`, acessibilidade e continuidade em modo `offline`.
- **Testes Nativos Multiplataforma (`134/134` Rust + `2/2` Stockfish 19 real):** validam `detect_bundled_stockfish()`, `AndroidNativeLibraryBackend` (rejeitando `.exe` e exigindo `libstockfish*.so` em `nativeLibraryDir`), throttle térmico/bateria (`mobile-engine.test.ts`), pré-instalação dos `13` livros, migrações `v1 → v18` e round-trip criptografado `.cfbackup` Windows ↔ Android.

---

## 3. Limites Reais Documentados entre Plataformas

1. **Cadastro de múltiplas engines UCI externas arbitrárias (`engines_hub.rs`):** disponível livremente para executáveis `.exe` no Windows; no Android, as políticas W^X/SELinux restringem binários executáveis ao diretório assinado `nativeLibraryDir` (`libstockfish.so` embarcado de fábrica).
2. **Visualização inline de PDF bruto no Modo 1 (`Leitura acompanhada`):** o WebView2 do Windows renderiza `application/pdf` inline no `<iframe>`, enquanto o WebView padrão do Android pode não exibir PDFs inline nativamente — porém todas as referências de página, diagramas FEN, notas e o tabuleiro alternável funcionam integralmente no Android, e pacotes `cf-book-pack-v1` dispensam o PDF no celular.
3. **Cobertura incremental do payload `.cfbackup`:** o formato `cf-backup-v1` (`v18`) transporta integralmente os 12 domínios base (`v6`–`v10`) e todo o estado do usuário em `Interactive Books` (`v18`: `book_progress`, `book_annotations`, `book_attempts`, `book_review_schedule`); tabelas auxiliares específicas das migrações `v11`–`v17` permanecem planejadas para expansão futura (`P2`).
4. **Tablebases Syzygy:** no Android recomendam-se conjuntos opcionais de **3–4 peças (~70 MB)** ou **3–5 peças (~1 GiB)** conforme espaço disponível; conjuntos de 6–7 peças destinam-se ao armazenamento desktop.
5. **Verificação presencial em aparelho Android físico:** a compilação NDK `arm64-v8a`, o empacotamento de `libchessforge.so` + `libstockfish.so` no APK, os contratos Rust/SQLite e os testes E2E em viewport mobile estão verificados automaticamente; testes em smartphone físico permanecem como etapa presencial do proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)) antes da promoção para `1.0.0` estável.
