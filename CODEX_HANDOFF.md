# Auditoria de transferência do ChessForge

**Data:** 15 de dezembro de 2026 · **Versão atual:** `1.0.0-rc.4` *(evolução auditada sobre `1.0.0-rc.3` / `92b1813e`)*

## Atualização da Etapa 19 (`1.0.0-rc.4`)

Todos os bloqueios críticos do Android (crash de inicialização R8/ProGuard e compatibilidade ELF 16 KB) e os objetivos de onboarding personalizado, Treino de hoje e Modo Simples/Avançado foram implementados e validados:
- **Crash P0 do Android investigado, corrigido e validado ao vivo** ([`ANDROID_CRASH_REPORT.md`](ANDROID_CRASH_REPORT.md)): causa raiz comprovada em `adb logcat` + `mapping.txt` (`NoSuchMethodException: SerializationFeature.values []` por ausência de `proguard-android-optimize.txt` e `proguard-rules.pro` vazio). Corrigido em `build.gradle.kts` + `proguard-rules.pro`, com alinhamento ELF 16 KB (`align 2**14`) em `libchessforge.so` (`.cargo/config.toml`) e `libstockfish.so` (Stockfish 19 compilado do código-fonte oficial `sf_19` com NDK 27 em PIE API 24+). Validado ao vivo em emuladores Android 15 4 KB e 16 KB (`0` crashes, `0` avisos 16 KB, rotação, offline e execução UCI real de `libstockfish.so` com código `0`).
- **Onboarding 11 etapas + Treino de hoje + SQLite `v19`:** migração não destrutiva `019_onboarding_goals_and_training.sql`, `src-tauri/src/onboarding.rs` (isolamento por perfil + `cf-backup-v1`), `OnboardingWizard.tsx` e `TodayWorkoutView.tsx` (Treino de hoje, Rotina semanal, Minha evolução com ratings separados por plataforma).
- **Modo Simples (padrão) vs. Modo Avançado:** preferência persistida *Mostrar informações técnicas avançadas* (desativada por padrão), `PreferencesContext.tsx`, `terminology.ts` e remoção de jargões técnicos do fluxo comum preservando 100% das capacidades.
- **CI Android + `versionCode = 1000004`:** `android.yml` compila `--release` (testando R8) e tanto `android.yml` quanto `release.yml` validam alinhamento ELF 16 KB automaticamente.
- **Pendências remanescentes pré-`1.0.0` estável:** teste presencial em smartphone Android físico, certificado Authenticode (Windows), keystore de produção (Android) e arquivo `LICENSE` raiz.

---

## Atualização da Etapa 18 (`1.0.0-rc.3`)

Todos os bloqueios de CI/CD, versão Android e confiabilidade analítica apontados na auditoria `1.0.0-rc.2` foram endereçados nesta entrega:
- **Bug crítico da `EvalBar` em variantes corrigido** ([`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md)): controlador compartilhado `useInteractiveAnalysis`, contrato explícito `WhiteEval`, separação Modo Revisão vs. Modo Exploração, regressão E2E `variant-analysis-regression.spec.ts` e regressão Rust com Stockfish 19 real (`3/3`).
- **Workflows Android e Release corrigidos:** `.github/workflows/android.yml` e `.github/workflows/release.yml` agora passam explicitamente `packages: 'platform-tools platforms;android-36 build-tools;36.0.0 ndk;27.2.12479018'` ao `android-actions/setup-android@v3` (eliminando a falha do pacote legado `tools`), restringem `contents: write` apenas ao job `publish-github-release`, validam tag por regex sem interpolação, verificam ABI/assinatura/`0 .exe` no APK antes do upload e executam `sha256sum -c SHA256SUMS.txt` antes de criar a release.
- **`versionCode` corrigido e verificado:** `src-tauri/tauri.android.conf.json` fixa `"versionCode": 1000003` (confirmado em `tauri.properties` gerado pelo build `1.0.0-rc.3`, garantindo atualização limpa sobre `1000000` da `rc.2`).
- **Pendências remanescentes pré-`1.0.0` estável:** teste presencial em smartphone Android `arm64-v8a` físico (`adb devices` vazio no ambiente), alinhamento ELF 16 KiB em hardware Android 15+, assinatura Authenticode (Windows), keystore de produção (Android) e definição do arquivo `LICENSE` raiz.

---

## Histórico da auditoria anterior (`1.0.0-rc.2` — 8 de dezembro de 2026)

O GitHub confirma `main` no mesmo commit do workspace. A tag anotada `v1.0.0-rc.2` corresponde ao mesmo objeto local e remoto e aponta para esse commit. A API pública de releases retornou `[]`. Os três artefatos existem no workspace e passaram na verificação SHA-256. [Branch no GitHub](https://api.github.com/repos/EduardoTostesC/chessforge/git/ref/heads/main) · [Tag no GitHub](https://api.github.com/repos/EduardoTostesC/chessforge/git/ref/tags/v1.0.0-rc.2) · [API de releases](https://api.github.com/repos/EduardoTostesC/chessforge/releases)

O workspace Windows e a pasta privada de livros estão acessíveis. A alteração preexistente em `scripts/prepare-bundled-stockfish.ps1` remove apenas o BOM UTF-8. A branch `feat/persistent-uci-streaming` permanece local, com `a42554b` fora da história de `main`. A implementação atual de UCI persistente foi desenvolvida na linha de `fefa8af` e passou nos testes de sessão e integração.

## CI e publicação

| Execução | Resultado confirmado no GitHub |
| --- | --- |
| [Windows x64](https://github.com/EduardoTostesC/chessforge/actions/runs/47986223518) | Verificação, compilação e empacotamento NSIS aprovados. |
| [Android arm64-v8a](https://github.com/EduardoTostesC/chessforge/actions/runs/47986223622/job/147207220870) | `android-actions/setup-android@v3` falhou antes da instalação do SDK 36 e do NDK. |
| [Release unificada](https://github.com/EduardoTostesC/chessforge/actions/runs/47986223512) | Windows aprovado. [Build Android](https://github.com/EduardoTostesC/chessforge/actions/runs/47986223512/job/147207223355) falhou pelo mesmo motivo. O job de publicação foi ignorado. |

Os dois logs completos registram `ubuntu-26.04`, download bem-sucedido das ferramentas Android 16.0 e aceite das licenças. A falha ocorre na chamada `sdkmanager tools`, que retorna código 1 e registra `Failed to find package 'tools'`. O pacote legado é solicitado pela configuração padrão da action. O passo seguinte, que instalaria os componentes explícitos do ChessForge, foi ignorado. [Configuração de `setup-android@v3`](https://github.com/android-actions/setup-android/blob/v3/action.yml)

A inspeção estática de [release.yml](.github/workflows/release.yml) revelou riscos adicionais de publicação. No disparo manual, os jobs fazem checkout da ref escolhida para a execução, enquanto o publicador usa uma entrada separada para a tag. Isso permite associar binários de um commit a outra tag. O texto dessa entrada é interpolado diretamente no shell. A permissão `contents: write` vale para os jobs de build, e o fallback com `--clobber` pode sobrescrever assets de uma release existente. A coleta do APK usa o primeiro arquivo encontrado e o job não verifica assinatura, ABI ou conteúdo antes do upload. O manifesto de checksums é concatenado na publicação sem validação contra os arquivos baixados.

## Artefatos locais

| Arquivo em `dist-release/` | Tamanho | Verificação |
| --- | ---: | --- |
| `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` | 81.831.672 bytes | SHA-256 confere. Authenticode retorna `NotSigned`. Instalação limpa pendente. |
| `ChessForge-v1.0.0-rc.2-windows-x64-portable.zip` | 91.055.725 bytes | SHA-256 e CRC conferem. Contém aplicação, Stockfish, avisos e licenças. O hash do Stockfish coincide com o valor fixado no projeto. |
| `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk` | 94.027.727 bytes | SHA-256, CRC e assinatura APK v2 conferem. Certificado Android Debug. APK `arm64-v8a`, `minSdk 24`, `targetSdk 36`, `extractNativeLibs=true`. Contém `libchessforge.so`, `libstockfish.so`, `AUTHORS.txt` e `COPYING.txt`. O hash do Stockfish coincide com o valor fixado e o ELF é AArch64. |

O APK declara `versionName=1.0.0-rc.2` e `versionCode=1000000`. O `tauri.properties` gerado localmente também contém `1000000` e é ignorado pelo Git. Os relatórios anteriores registravam `1000002`. O código de versão e a continuidade da chave de teste precisam ser verificados antes de testar a atualização por cima de uma instalação existente.

Os segmentos ELF carregáveis de `libchessforge.so` e de `libstockfish.so` incluem alinhamento de 4 KiB (`0x1000`). `zipalign -c -P 16` passou para o APK, uma verificação do contêiner que é independente do alinhamento ELF. O APK fica sem compatibilidade nativa demonstrada com páginas de 16 KiB. O critério de aceite deve cobrir o processo Stockfish também, com execução em um ambiente `arm64-v8a` de 16 KiB. [Guia Android para páginas de 16 KiB](https://developer.android.com/guide/practices/page-sizes)

O manifesto local comprova a correspondência dos arquivos com os hashes registrados. A correspondência exata dos executáveis com um commit e ambiente de build ainda carece de metadados de proveniência ou reconstrução verificada. `adb devices -l` retornou lista vazia. Ficam pendentes instalação e atualização no Android, execução UCI pelo aplicativo Android e instalação/desinstalação e primeiro uso em Windows limpo.

## Arquitetura, módulos e cobertura

React 19, TypeScript e Vite formam a interface compartilhada em pt-BR. Tauri 2 liga o frontend ao Rust. A persistência usa SQLite com WAL, FTS5 e migrações `001` a `018`. `chess.js` e `cozy-chess` validam posições e lances. O Stockfish é um processo UCI persistente com fila, cache e cancelamento. O processamento editorial privado é independente, em Python. Consulte [ARCHITECTURE.md](ARCHITECTURE.md), [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) e [ENGINE_PROTOCOL.md](ENGINE_PROTOCOL.md).

| Módulos | Evidência local e limites |
| --- | --- |
| Visão geral e Banco de partidas | Catálogo SQLite, deduplicação, busca FTS5, transposições, isolamento dos dados de adversários e integração visual em navegador. |
| Táticas, Aberturas, Meio-jogo e Finais | Testes de legalidade e fluxos de treino. Há 31 trilhas táticas, 37 famílias de aberturas com classificação Lichess CC0, 28 conceitos de meio-jogo e 40 módulos de finais. A profundidade por família, acervo de exercícios e revisão pedagógica continuam em expansão. |
| Livros e Biblioteca | Os dois cadernos autorais passam nos testes de importação e correção de exercícios. A biblioteca cobre 12 mestres, 12 partidas iniciais e 4 estudos na suíte Rust. A meta de 825 partidas pertence ao roadmap. Visualizar PDF no WebView Android segue pendente. |
| Campeonatos | Plano, checklist, análise de adversários e revisão pós-rodada têm cobertura. Simulação completa com relógio, incremento e pareamento segue parcial. |
| Análise | Stockfish embarcado no Windows passou em dois testes UCI reais. Testes adicionais cobrem troca rápida de posição, resultados obsoletos, falha, timeout, fila persistente e identidade do cache. |
| Treinador pessoal e Revisões | Planejamento adaptativo, critérios de geração e FSRS-5 exercitados. A retenção e a utilidade pedagógica em uso longitudinal ainda exigem avaliação. |
| Integrações | Testes cobrem histórico, retomada, deduplicação e tombstones. Sincronização ao vivo com Chess.com e Lichess ficou pendente. |
| Configurações | Descoberta de engine e backup validados em testes Rust. Fluxos de diálogo, permissões, diagnóstico e SAF/Share exigem confirmação no app instalado. |

Os testes Rust passaram em migração legada, acesso concorrente WAL, confirmação e rollback de restauração, exportação criptografada, importação idempotente e rejeição de dados adulterados. `cf-backup-v1` tem cobertura documentada para os domínios base e livros, com tabelas auxiliares de academias ainda pendentes. O round-trip em testes no Windows usa o mesmo formato, com transferência entre dispositivos reais pendente. [PLATFORM_PARITY.md](PLATFORM_PARITY.md) · [BACKUP_FORMAT.md](BACKUP_FORMAT.md)

## Verificações executadas

| Verificação | Resultado na auditoria |
| --- | --- |
| TypeScript, Vite e Vitest | Compilação aprovada, 38/38 testes. Vite sinalizou o chunk principal de 1.101,44 kB minificado, 309,49 kB gzip. |
| Playwright | 29/29 em Edge sobre `vite preview`, com IPC Tauri simulado e viewports desktop e mobile. |
| Rust | `cargo fmt --check`, `cargo clippy --offline --locked --all-targets -- -D warnings` e 134/134 testes regulares aprovados. Também passaram os dois testes com o Stockfish 19 embarcado e o teste ignorado de escala, executado no perfil de testes. |
| Book Pipeline | Pytest 9/9 com diretório temporário gravável. Ruff aprovado. |
| Dependências | `npm audit --audit-level=low` retornou zero vulnerabilidades. `cargo audit` saiu com sucesso e três avisos permitidos para `chrono 0.4.45`, `proc-macro-error 1.0.4` e `glib 0.18.5`. A contagem de componentes do SBOM permanece a do relatório histórico. |

O APK e o portátil contêm `COPYING.txt`, `AUTHORS.txt` e `THIRD_PARTY_LICENSES.md`. A documentação referencia o upstream `sf_19` e os checksums fixados. Antes de redistribuir, confirme que a referência entregue disponibiliza o código-fonte correspondente exato e que está presente também no instalador NSIS. A licença raiz depende de decisão do proprietário. A checagem por padrões de arquivo não encontrou PDFs, bancos pessoais, backups ou chaves no índice Git atual. [Termos de distribuição do Stockfish](https://official-stockfish.github.io/docs/stockfish-wiki/Developers.html#terms-of-use)

## Livros privados

A pasta `C:\ChessForge-Private\Books` contém um PDF e o diretório `_pipeline`. O checkpoint confirma 40 páginas processadas de 212 e lote recomendado de 10. A documentação registra 49 posições reconstruídas, 43 validadas com metadados parciais e engine, 6 em revisão e 79 referências. Os dois cadernos autorais em `docs/books/packs` somam 12 posições e 12 exercícios. A biblioteca histórica de 15 títulos faz parte do inventário de transferência. O ponto de retomada é o lote físico 41–50, a partir do Diagrama 29 de *A cravada*. [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md) · [BOOKS_AUDIT_REPORT.md](BOOKS_AUDIT_REPORT.md)

## Ordem de continuidade

1. Configurar explicitamente os pacotes Android nos dois workflows e manter o aceite de licenças e os checksums do Stockfish verificáveis. Obter um build verde em runner limpo.
2. Fixar e validar os metadados do APK, assinatura, ABI, bibliotecas e alinhamento ELF. Separar o APK de teste da distribuição de produção e provar a continuidade de atualização com preservação de dados.
3. Vincular os dois builds à mesma tag verificada, restringir as permissões de escrita ao job de publicação e verificar os arquivos após o download. Confirmar a disponibilidade do código-fonte correspondente do Stockfish para cada distribuição.
4. Validar instalação limpa e primeiro clique de análise no Windows. Em Android físico, verificar instalação, abertura, engine, uso offline, suspensão, rotação e atualização. Executar também o roteiro de backup entre plataformas. Os critérios presenciais estão em [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md).
5. Retomar a expansão de aberturas, simulador de campeonatos e o próximo lote editorial após a estabilização da entrega.

Esta etapa atualizou a documentação da auditoria. A correção dos workflows e a publicação seguem pendentes.
