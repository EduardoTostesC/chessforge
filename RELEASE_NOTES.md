# Notas de Lançamento — ChessForge `v1.0.0-rc.2`

**Data:** `2026-12-08` · **Tipo:** Pré-lançamento (`Release Candidate` para testes reais em Windows x64 e Android `arm64-v8a`) · **Schema SQLite:** `v18` (`WAL + FTS5`)

---

## O Que Há de Novo na `v1.0.0-rc.2`

### 1. Experiência Tudo-em-Um (Zero Downloads Externos)
- **Stockfish 19 oficial embarcado de fábrica** em ambas as plataformas:
  - **Windows x64:** `stockfish/stockfish-windows-x86-64.exe` incluído tanto no instalador NSIS quanto no pacote portátil ZIP, com autodescoberta automática no primeiro clique (mantendo suporte opcional para engines UCI personalizadas em Configurações).
  - **Android `arm64-v8a`:** `lib/arm64-v8a/libstockfish.so` embutido nativamente no APK otimizado (`--release`, `89,67 MiB`, compatível com W^X/SELinux via `nativeLibraryDir`), sem exigir instalações externas.
  - **Conformidade GPLv3 integral:** avisos legais, `licenses/stockfish/COPYING.txt`, `licenses/stockfish/AUTHORS.txt` e referência ao código-fonte oficial `sf_19` acompanham todas as distribuições ([THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)).
- **13 livros interativos pré-instalados offline:** os 11 livros base nas 11 categorias obrigatórias + os dois cadernos autorais recém-verificados (*Caderno Tático I — Fundamentos e Reconhecimento Tático* e *Caderno Tático II — Ataques Descobertos, Duplos e Garfos*).

### 2. Novos Recursos de Visão Geral, Diagnóstico e Plataforma Completa (14 Módulos)
- **Visão Geral real (`OverviewView`):** métricas reais consultadas do SQLite local (ratings por plataforma, precisão média, V/E/D, top aberturas, revisões FSRS-5 pendentes, livros em andamento, torneios e próxima ação recomendada).
- **Diagnóstico Técnico em Configurações (`SettingsView`):** status do Stockfish 19 embarcado, versão/schema, plataforma, aviso de licenças e exportação sanitizada em JSON para reporte de bugs.
- **Ecossistema completo integrado:** 14 módulos independentes em `pt-BR` (`Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, `Livros`, `Biblioteca`, `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações` e `Configurações`) + Backup Portátil Criptografado Windows ↔ Android (`.cfbackup` com Argon2id + XChaCha20-Poly1305).
- **Segurança atualizada:** `serde_json` atualizado `1.0.154 → 1.0.157` (corrigindo `RUSTSEC-2026-0649` e `RUSTSEC-2026-0650`) e `pin-project-lite` `0.2.18 → 0.2.19` (`0` vulnerabilidades em `npm audit` e `cargo audit`, SBOM CycloneDX com `659` componentes e `0` GPL/AGPL em runtime).

---

## Como Instalar

### Windows x64
1. Baixe `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` (**Instalador NSIS**, `78,04 MiB`) ou `ChessForge-v1.0.0-rc.2-windows-x64-portable.zip` (**Portátil**, `86,84 MiB`).
2. *(Opcional)* Confira o hash em `SHA256SUMS.txt` (`Get-FileHash -Algorithm SHA256 <arquivo>`).
3. No instalador, se o Windows SmartScreen exibir aviso (binário RC sem certificado Authenticode comercial), clique em **Mais informações → Executar assim mesmo**.
4. Abra o ChessForge e use imediatamente offline — o Stockfish 19 já vem ativo.

### Android (`arm64-v8a`)
1. Baixe `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk` (**APK otimizado `--release` com assinatura de teste**, `89,67 MiB`).
2. Habilite **Instalar apps desconhecidos** no aparelho, toque no APK e conclua a instalação.
3. Abra o ChessForge: `libstockfish.so` (Stockfish 19) e os 13 livros iniciais já funcionam offline.

---

## Limitações Conhecidas desta Pré-Versão (`1.0.0-rc.2`)

- **Assinatura comercial pendente:** o instalador Windows não possui certificado Authenticode e o APK Android utiliza assinatura de teste/debug para *sideloading* (Google Play / assinatura de produção virão na `1.0.0` estável).
- **Validação presencial em aparelho Android físico:** o APK foi compilado, verificado (`libchessforge.so` + `libstockfish.so` + `apksigner verify` + zero `.exe`) e a interface validada em viewports mobile `390×844` / `844×390`, mas aguarda execução presencial em smartphone físico ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
- **Curadoria incremental de livros privados:** *Xadrez Vitorioso: Táticas* tem `40/212` páginas processadas (`18,87%`); os próximos intervalos continuam de forma incremental sem incluir PDFs comerciais no repositório ou instaladores.
