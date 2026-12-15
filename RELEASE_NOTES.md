# Notas de Lançamento — ChessForge `v1.0.0-rc.4`

**Data:** `2026-12-15` · **Tipo:** Pré-lançamento (`Release Candidate` para testes reais em Windows x64 e Android `arm64-v8a`) · **Schema SQLite:** `v19` (`WAL + FTS5`) · **Android `versionCode`:** `1000004`

---

## Principais Novidades e Correções da `v1.0.0-rc.4`

### 1. Correção Crítica P0 do Crash de Abertura no Android + Compatibilidade 16 KB (`Fase 19.1`)
- **Causa raiz comprovada e corrigida:** o APK `1.0.0-rc.3` encerrava imediatamente ao abrir (*"ChessForge parou"*) porque a configuração `release` do Gradle ativava R8 (`isMinifyEnabled = true`) sem `proguard-android-optimize.txt` e com `proguard-rules.pro` vazio, removendo `SerializationFeature.values()` usado pelo `PluginManager` do Tauri na inicialização ([ANDROID_CRASH_REPORT.md](ANDROID_CRASH_REPORT.md)).
- **Alinhamento ELF de 16 KB + Stockfish 19 Android PIE:** tanto `libchessforge.so` quanto `libstockfish.so` (Stockfish 19 compilado do código-fonte oficial sem modificações com NDK 27 em modo PIE `ET_DYN`, API 24+) agora possuem **100% dos segmentos `PT_LOAD` alinhados em 16 KB (`align 2**14`)**, prontos para Android 15 e 16.
- **Validado ao vivo em emuladores oficiais Android 15 (4 KB e 16 KB):** instalação limpa, cold boot sem crash, encerramento forçado + reabertura, rotação, modo offline e execução real do protocolo UCI no `libstockfish.so` (`id name Stockfish 19` → `uciok` → `bestmove`, código `0`).
- **Correções visuais nativas no Android:** contraste claro nos ícones da barra de status, espaçamento de *safe-area* superior/inferior (sem sobreposição pela barra de gestos) e barra de avaliação em largura total acima do tabuleiro em telas estreitas.

### 2. Onboarding Personalizado + Treino de Hoje + Minha Evolução (`Fases 19.2–19.3`)
- **Onboarding de 11 etapas (100% local e offline):** boas-vindas, objetivos principal/secundários, nível de experiência, ratings separados por plataforma/modalidade (sem misturar Chess.com/Lichess/FIDE/CBX), metas de curto/médio/longo prazo (3/6/12 meses ajustáveis ou metas sem rating), modalidades prioritárias, disponibilidade variável por dia da semana com dias de descanso, preferências de estudo, integração direta com Campeonatos, diagnóstico prático opcional e resumo do plano ([ONBOARDING.md](ONBOARDING.md)).
- **Nova experiência **Treino de hoje**, **Rotina semanal** e **Minha evolução**:** distribuição semanal inteligente respeitando o orçamento real de minutos e dias de descanso, execução direta das atividades existentes, registro de tempo real, histórico de ratings por plataforma e persistência isolada por perfil na migração não destrutiva **SQLite `v19`** (`019_onboarding_goals_and_training.sql`) compatível com backup portátil `cf-backup-v1` ([PERSONALIZED_TRAINING.md](PERSONALIZED_TRAINING.md)).

### 3. Modo Simples (Padrão) vs. Modo Avançado e Linguagem Humana (`Fase 19.4`)
- **Preferência global persistida:** **Configurações → Aparência e experiência → Mostrar informações técnicas avançadas** (**desativada por padrão**).
- **Interface limpa sem perder capacidades:** no Modo Simples, siglas e jargões de engenharia (`RD ±220`, `FSRS-5`, `ACPL`, `MultiPV`, `NNUE`, `FTS5`, `Pipeline Editorial` e títulos em inglês) saem da tela principal e dão lugar a termos naturais em português brasileiro ([TERMINOLOGY_GUIDE.md](TERMINOLOGY_GUIDE.md)). Ativando o Modo Avançado, todas as métricas estatísticas e controles especializados voltam a ficar disponíveis.

### 4. Preservação Integral dos Recursos Anteriores
- Mantidas integralmente todas as 14 áreas funcionais, a correção da `EvalBar` em exploração de variantes da Etapa 18.1, as 4 academias, 13 livros offline, biblioteca histórica, backup portátil criptografado e preparação competitiva ([UX_FEATURE_MIGRATION.md](UX_FEATURE_MIGRATION.md)).

---

## Como Instalar (Tudo-em-Um — Stockfish 19 + 13 Livros Inclusos)

### Windows x64
1. Baixe `ChessForge-v1.0.0-rc.4-windows-x64-setup.exe` (**Instalador NSIS**, `78,22 MiB`) ou `ChessForge-v1.0.0-rc.4-windows-x64-portable.zip` (**Portátil**, `87,09 MiB`).
2. *(Opcional)* Verifique a integridade em `SHA256SUMS.txt`.
3. Se o SmartScreen aparecer (binário RC sem certificado Authenticode comercial), clique em **Mais informações → Executar assim mesmo**.
4. Abra o ChessForge: o **Stockfish 19 embarcado** e o onboarding personalizado já vêm prontos no primeiro acesso.

### Android (`arm64-v8a`)
1. Baixe `ChessForge-v1.0.0-rc.4-android-arm64-v8a-debug.apk` (**APK otimizado `--release` com ProGuard corrigido, alinhamento ELF 16 KB, Stockfish 19 PIE e assinatura de teste**, `90,10 MiB`, `versionCode 1000004`).
2. Permita **Instalar apps desconhecidos**, toque no APK e instale.
3. Abra o ChessForge: `libstockfish.so` (Stockfish 19 PIE 16 KB) e os 13 livros iniciais já estão embutidos e funcionam offline.

---

## Limitações Conhecidas

- A validação presencial em **smartphone Android físico** do proprietário segue pendente ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)) — o APK `1.0.0-rc.4` foi validado ao vivo em emuladores oficiais Android 15 (4 KB e 16 KB).
- Assinatura Authenticode (Windows), keystore de produção (Android) e arquivo `LICENSE` raiz aguardam definição antes da promoção para `1.0.0` estável.
