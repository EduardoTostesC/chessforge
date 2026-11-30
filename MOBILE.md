# Estratégia Mobile — ChessForge (Android e iOS)

Este documento descreve a arquitetura planejada, as decisões técnicas, os desafios específicos de plataforma e os entregáveis da **Fase 7 — Versão Mobile** do [ROADMAP.md](ROADMAP.md).

## Objetivo

Levar a estação local-first do ChessForge para **Android** e **iOS**, permitindo ao enxadrista analisar partidas, consultar seu banco local offline, sincronizar contas públicas do Chess.com/Lichess, resolver tática e praticar revisões espaçadas (FSRS) no celular ou tablet — sem exigir conta própria nem dependência de nuvem.

---

## Arquitetura proposta (Tauri 2 Mobile)

O ChessForge já adota **Tauri 2**, **React + TypeScript** e **Rust + SQLite** com separação estrita de camadas (conforme [ARCHITECTURE.md](ARCHITECTURE.md)). Essa decisão permite compartilhar a maior parte do código com o aplicativo mobile:

| Camada | Reaproveitamento | Adaptação necessária para Mobile |
| --- | --- | --- |
| **Domínio (`src/domain/*`)** | **100% compartilhado** | Nenhuma (regras `chess.js`, material, avaliação, PGN streaming e metadados são puros) |
| **Persistência e Sync (`persistence.rs`, `catalog.rs`, `online/*`)** | **~95% compartilhado** | Ajustar caminhos de armazenamento via `app_local_data_dir()` do Tauri Mobile e revisar backend TLS (`rustls` como alternativa portátil ao `native-tls` no Android/iOS) |
| **Apresentação (`src/components/*`)** | **~70% compartilhado** | Navegação adaptativa (barra inferior no celular), layout vertical dedicado para tabuleiro + barra de avaliação horizontal e gestos táteis |
| **Tabuleiro (`Board.tsx`)** | **Refatoração dirigida** | Migrar interação de HTML5 Drag-and-Drop para **Pointer Events** (arraste fluido com dedo + toque-para-mover + área de toque confortável ≥ 44 px) |
| **Engine UCI (`engine.rs`)** | **Requer adaptador mobile** | Substituir spawn de executável `.exe` por backend compatível com sandbox mobile (detalhado abaixo) |

---

## Desafios técnicos específicos de Mobile e plano de mitigação

### 1. Execução local da engine Stockfish no Android e iOS
No Windows, o ChessForge executa um `.exe` oficial escolhido pelo usuário como processo filho. No mobile isso não funciona da mesma forma:
- **Android:** políticas W^X e SELinux restringem a execução de binários fora do diretório de bibliotecas nativas empacotadas no APK (`jniLibs`).
- **iOS:** o sistema operacional proíbe `fork()`/`exec()` de processos externos em aplicativos de terceiros.

**Abordagens avaliadas (em ordem de viabilidade):**
1. **Curto prazo / protótipo unificado:** Stockfish compilado em **WebAssembly (`stockfish.wasm`)** em Web Worker com perfis leves (profundidade 12–16, hash reduzida 16–32 MiB, sem exigir `SharedArrayBuffer` em WebViews restritas, ou com `threads` quando suportado).
2. **Longo prazo / desempenho nativo:** empacotamento do Stockfish como biblioteca nativa em processo (**Android NDK `.so` via JNI/FFI** e **iOS XCFramework**) por trás de uma trait Rust `EngineBackend`, respeitando integralmente os termos da licença **GPLv3** (avisos, licença e oferta do código-fonte exato do binário conforme [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)).

### 2. Bateria, aquecimento e memória
- Perfis mobile dedicados (`Econômico`, `Equilibrado`, `Profundo`) com limites estritos de threads (1–2 núcleos), hash (16–32 MiB) e tempo por posição.
- Pausa automática de análise em segundo plano (`visibilitychange` / eventos de ciclo de vida do app) para evitar consumo invisível de bateria e encerramento pelo sistema operacional.

### 3. Ergonomia enxadrística em telas pequenas
- **Tabuleiro de borda a borda** ocupando 100% da largura no modo retrato, com peças Staunton SVG (`ChessPiece.tsx`) já nítidas em qualquer densidade de tela (`xxhdpi` / Retina `@3x`).
- **Barra de avaliação horizontal** fina acima do tabuleiro (economizando largura útil em telas de 360–430 px).
- **Histórico de lances compacto** em fita horizontal deslizável logo abaixo do tabuleiro, com gaveta expansível para ver a tabela completa e a **Linha de exploração**.
- **Navegação principal** em barra inferior com 4–5 abas essenciais (*Visão geral*, *Análise*, *Banco*, *Treino* e *Mais/Configurações*).
- **Importação simplificada:** abrir arquivos `.pgn` diretamente pelo seletor de documentos do Android/iOS ou receber texto PGN/FEN colado da área de transferência e do *Share Sheet*.

### 4. Intercâmbio de dados entre Desktop e Mobile (local-first)
Sem impor servidor central ou criação de conta:
- Exportação e importação de **pacote de backup local** (partidas, estudos, repertórios e histórico de revisão) via arquivo portátil.
- Sincronização incremental independente nas duas pontas com **Chess.com** e **Lichess** (usando a mesma deduplicação por plataforma/ID e SHA-256).
- Futuro opcional: pareamento direto na mesma rede Wi-Fi (LAN) ou sincronização opt-in criptografada de ponta a ponta.

---

## Pré-requisitos técnicos antes de iniciar a Fase 7 *(auditados na `0.4.1`)*

1. **Estrutura Tauri 2 Mobile em `src-tauri/`:** a separação inicial `src-tauri/src/lib.rs` + `main.rs` já foi introduzida na `0.4.1`; ainda faltam `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, `[lib] crate-type = ["staticlib", "cdylib", "rlib"]`, ícones PNG/mipmaps Android e revisão da CSP (`connect-src` para o esquema Android WebView).
2. **Desacoplar `src/infrastructure/desktop.ts` em `platform.ts`** e condicionar a exigência `.exe` de `engine::check_executable` via `#[cfg(windows)]` (detectando capacidades por plataforma: diálogo nativo, salvamento nativo em substituição a `<a download>` de `blob:` no Android WebView, engine externa vs. embarcada).
3. **Migrar `Board.tsx` de HTML5 Drag-and-Drop para Pointer Events** (melhora também notebooks com tela sensível ao toque no Windows!).
4. **Migrar `reqwest` no alvo mobile de `native-tls` para `rustls` (ou seleção condicional por `cfg(target_os)`)** para evitar cross-compilation de OpenSSL no Android NDK, e reduzir o pico de memória do download mensal do Chess.com (atualmente até 64 MiB JSON em RAM) via streaming/deserialização incremental.
5. **Configurar toolchain mobile** (`rustup target add aarch64-linux-android armv7-linux-androideabi aarch64-apple-ios`, Android SDK/NDK, e macOS/Xcode para build iOS).

---

## Marcos incrementais da Versão Mobile

1. **M1 — Fundação Android (MVP tátil):** `tauri android init`, layout mobile responsivo, tabuleiro com Pointer Events, PGN/FEN, SQLite local, Banco de partidas e sincronização Chess.com/Lichess.
2. **M2 — Análise local Mobile:** abstração `EngineBackend` + integração Stockfish mobile (WASM ou nativa), barra de avaliação horizontal e perfis econômicos de bateria.
3. **M3 — Treino offline em trânsito:** integração dos módulos de Tática (Fase 3) e Revisão Espaçada FSRS (Fase 4) otimizados para sessões curtas de 5–10 minutos no celular.
4. **M4 — iOS, Backup portátil e Publicação:** suporte iOS (`tauri ios`), importação/exportação de backup Desktop ↔ Mobile, testes em dispositivos reais e empacotamento assinado (`AAB` / `IPA`).
