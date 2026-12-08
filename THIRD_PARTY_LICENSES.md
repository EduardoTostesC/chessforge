# Licenças de terceiros

> **Pendência jurídica do código-fonte próprio do ChessForge:** na release candidata `1.0.0-rc.2`, ainda não há arquivo `LICENSE` na raiz do repositório nem campo `license` declarado em `package.json` ou `src-tauri/Cargo.toml`. A definição da licença do projeto próprio permanece bloqueio obrigatório de escolha expressa pelo proprietário do repositório antes da distribuição pública da `1.0.0` definitiva.

> **SBOM automatizado (CycloneDX 1.5):** gerado por [scripts/generate-sbom.mjs](scripts/generate-sbom.mjs) em [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json) cobrindo **524 crates Rust + 135 pacotes npm = 659 componentes**, com **0 dependências GPL/AGPL de runtime**.

## Dependências diretas

| Dependência | Camada | Licença |
| --- | --- | --- |
| Tauri (`tauri`, `@tauri-apps/api`, `@tauri-apps/cli`, `tauri-plugin-dialog`) | Runtime / Build | MIT ou Apache-2.0 |
| React e React DOM | Runtime Web | MIT |
| chess.js | Runtime Web | BSD-2-Clause |
| Lucide (`lucide-react`) | Runtime Web | ISC (com componentes sujeitos à MIT conforme avisos do projeto) |
| Instrument Sans e Geist Mono (`@fontsource-variable/*`) | Runtime Web | SIL Open Font License 1.1 |
| cozy-chess | Runtime Rust | MIT |
| rusqlite | Runtime Rust | MIT |
| ruzstd (e `twox-hash`) | Runtime Rust (streaming `.csv.zst` puro em Rust) | MIT |
| SQLite (embutido via `libsqlite3-sys`) | Runtime Rust | Domínio público |
| reqwest, native-tls e httpdate | Runtime Rust | MIT ou Apache-2.0 |
| serde e serde_json | Runtime Rust | MIT ou Apache-2.0 |
| tokio | Runtime Rust | MIT |
| sha2 | Runtime Rust | MIT ou Apache-2.0 |
| argon2 | Runtime Rust (KDF Argon2id v19 para backup `.cfbackup`) | MIT ou Apache-2.0 |
| chacha20poly1305 | Runtime Rust (cifra autenticada XChaCha20-Poly1305 para backup `.cfbackup`) | MIT ou Apache-2.0 |
| base64 | Runtime Rust (codificação Base64 de fingerprints/salt/nonce/ciphertext) | MIT ou Apache-2.0 |
| time | Runtime Rust | MIT ou Apache-2.0 |
| Vite, Tailwind CSS (`@tailwindcss/vite`) e Vitest | Build / Testes | MIT |
| TypeScript e Playwright | Build / Testes | Apache-2.0 |

## Licenças transitivas de runtime relevantes (alvo `x86_64-pc-windows-msvc`)

Auditoria realizada via `cargo metadata --locked` e `package-lock.json` (468 crates Rust e 135 pacotes npm, **0 dependências GPL/AGPL**):

| Dependência transitiva | Origem no grafo | Licença | Aviso incluído em `licenses/` |
| --- | --- | --- | --- |
| `option-ext` (`0.2.0`) | `tauri → dirs → dirs-sys` (runtime) | **MPL-2.0** (copyleft fraco por arquivo) | `option-ext-LICENSE.txt` |
| Família `icu_*` (`icu_normalizer`, `icu_collections`, `icu_locale_core`, `icu_properties`, `icu_provider`, `litemap`, `potential_utf`, `tinystr`, `writeable`, `yoke`, `zerofrom`, `zerotrie`, `zerovec`) | `reqwest`/`tauri → url → idna` (runtime) | **Unicode-3.0** | `icu_normalizer-LICENSE.txt` |
| `foldhash` (`0.2.0`) | `hashbrown` (runtime) | **Zlib** | `foldhash-LICENSE.txt` |
| `lightningcss` (`1.33.0`) | `@tailwindcss/vite` (apenas build/dev) | MPL-2.0 | Não distribuído no binário |

Os avisos completos de todas as dependências diretas de runtime e das dependências transitivas com obrigações específicas acima estão empacotados em [licenses](licenses/) e incluídos no instalador NSIS (`tauri.conf.json`). As peças Staunton SVG (`src/components/ChessPiece.tsx`) são autorais do projeto. Os arquivos de trava (`package-lock.json` e `src-tauri/Cargo.lock`) registram todas as dependências diretas e transitivas.

## Dados abertos e algoritmos incorporados

| Origem | Uso no ChessForge | Versão / Referência | Licença |
| --- | --- | --- | --- |
| [Lichess `chess-openings`](https://github.com/lichess-org/chess-openings) | Base oficial de 3.865 aberturas ECO (`a.tsv`–`e.tsv`, `src-tauri/data/lichess-openings/`) | Commit `48a8c0e733facfdc9a3723fe882e51ec28014074` (`2026-11-20`) | **CC0-1.0** (`src-tauri/data/lichess-openings/COPYING.txt`) |
| [Lichess Puzzle Database](https://database.lichess.org/#puzzles) | Base aberta de puzzles importada por streaming incremental (arquivo local ou subconjunto remoto) | `lichess_db_puzzle.csv.zst` (`Last-Modified: 2026-11-01`, `ETag: 6ae6f0f4-12766d85`) | **CC0-1.0** (Domínio Público) |
| [Open Spaced Repetition — FSRS-5](https://github.com/open-spaced-repetition) | Algoritmo de repetição espaçada implementado localmente em Rust puro (`src-tauri/src/openings/fsrs.rs`, versão `fsrs-5-v1`) | Especificação FSRS-5 (19 parâmetros padrão) | **MIT** (compatível) |
| Conteúdo Didático Original ChessForge | Exercícios autorais e guias de estudo em `src-tauri/src/academy/curriculum.rs` (sem cópia de cursos comerciais) | Autoral do projeto | Conteúdo original ChessForge |

## Stockfish 19 (processo sidecar UCI isolado — incluído nas distribuições Windows e Android)

A partir da versão `1.0.0-rc.2`, os instaladores Windows x64 e o APK Android (`arm64-v8a`) distribuem o binário oficial **Stockfish 19 (`sf_19`)** como **processo externo isolado comunicado exclusivamente via protocolo UCI (`stdin`/`stdout`)**, sem vinculação estática ou dinâmica ao código Rust/TypeScript do ChessForge ("aggregate" sob a seção 5 da GNU GPLv3):

- **Licença:** GNU General Public License v3.0 (GPL-3.0-or-later) — texto integral incluído em [licenses/stockfish/COPYING.txt](licenses/stockfish/COPYING.txt) e lista de autores em [licenses/stockfish/AUTHORS.txt](licenses/stockfish/AUTHORS.txt), ambos empacotados nos artefatos distribuídos.
- **Código-fonte correspondente exato (tag oficial `sf_19`):** [https://github.com/official-stockfish/Stockfish/releases/tag/sf_19](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19) (sem modificações pelo ChessForge).
- **Verificação criptográfica SHA-256 dos binários oficiais distribuídos (`scripts/prepare-bundled-stockfish.ps1` / `.sh`):**
  - Windows x64 (`stockfish-windows-x86-64-universal.exe` empacotado como `stockfish/stockfish-windows-x86-64.exe`): `45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0`
  - Android `arm64-v8a` (`stockfish-android-arm64-universal` empacotado como `lib/arm64-v8a/libstockfish.so`): `ffd8fc2004d3d19f9fdab95d84c92709aea92e8d3af405eda0b281b23cf1daf8`
- **Documentação oficial:** [Stockfish](https://github.com/official-stockfish/Stockfish) · [Uso e redistribuição](https://official-stockfish.github.io/docs/stockfish-wiki/Developers.html)
