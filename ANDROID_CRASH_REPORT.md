# Relatório Forense de Estabilidade Android (`ANDROID_CRASH_REPORT.md`)

> **Data:** 2026-12-15  
> **Versão com falha reproduzida:** `1.0.0-rc.3` (`versionCode = 1000003`, commit `92b1813ed98f0c604d8e97c4d4211e875a5fd261`)  
> **Versão corrigida:** `1.0.0-rc.4` (`versionCode = 1000004`)  
> **Pacote Android (`applicationId`):** `app.chessforge.android`

---

## 1. Sintoma Relatado pelo Proprietário

Ao instalar e tocar no ícone do ChessForge no smartphone Android (APK `v1.0.0-rc.3`), o sistema operacional exibia imediatamente *"ChessForge parou"* antes de apresentar a tela principal, inviabilizando qualquer utilização mobile.

---

## 2. Ambiente de Reprodução Forense

Para investigar com evidências reais de runtime Android (e não apenas inspeção estática), foram configurados dois emuladores oficiais Android 15 (API 35) com o Android Emulator `37.3.10`:

| Emulador AVD | Versão Android | SDK | ABI suportada | Tamanho de página (`getconf PAGE_SIZE`) |
| --- | --- | --- | --- | --- |
| `chessforge_api35_4k` | Android 15 | 35 | `x86_64,arm64-v8a` | `4096` (4 KB) |
| `chessforge_api35_16k` | Android 15 | 35 | `x86_64,arm64-v8a` | `16384` (16 KB) |

---

## 3. Reprodução Real e Log Exato (`adb logcat -b crash -d`)

Instalando o APK exato `ChessForge-v1.0.0-rc.3-android-arm64-v8a-debug.apk` no emulador `chessforge_api35_4k` e executando `am start -W -n app.chessforge.android/.MainActivity`:

- **Resultado observado:** `LaunchState: UNKNOWN (0)`, processo encerrado em menos de 1 segundo (`pidof app.chessforge.android` vazio).
- **Log real capturado em `adb logcat -b crash -d`:**

```text
FATAL EXCEPTION: main
Process: app.chessforge.android, PID: 2963
java.lang.ExceptionInInitializerError
    at x10.<init>(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:116)
    at app.tauri.plugin.PluginManager.<clinit>(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:26)
    at app.chessforge.android.TauriActivity.onCreate(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:4)
    at app.chessforge.android.MainActivity.onCreate(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:146)
Caused by: java.lang.RuntimeException: java.lang.NoSuchMethodException: z80.values []
    at java.lang.Enum.enumValues(Enum.java:313)
    at java.lang.Class.getEnumConstants(Class.java:4104)
    at vx.b(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:1)
    at y80.<clinit>(r8-map-id-7582c84c67d9fb3088912a4bd676641b9b70e44074e0c8bbe1350c854bde59d5:10)
```

### Simbolicação exata via `mapping.txt`

Consultando `src-tauri/gen/android/app/build/outputs/mapping/universalRelease/mapping.txt`:

- `x10` → `com.fasterxml.jackson.databind.ObjectMapper`
- `y80` → `com.fasterxml.jackson.databind.SerializationConfig`
- `z80` → `com.fasterxml.jackson.databind.SerializationFeature`
- `vx` → `com.fasterxml.jackson.databind.cfg.MapperConfig`

---

## 4. Causa Raiz Confirmada (#1) e Risco Secundário Confirmado (#2)

### Causa Raiz #1 — Crash fatal imediato na abertura em TODOS os aparelhos Android (Confirmada)
1. Em `src-tauri/gen/android/app/build.gradle.kts`, o tipo `release` habilitava `isMinifyEnabled = true` (otimização/ofuscação R8), **mas omitia `getDefaultProguardFile("proguard-android-optimize.txt")`**.
2. O arquivo `src-tauri/gen/android/app/proguard-rules.pro` estava vazio (apenas comentários), enquanto `gradle.properties` definia `android.proguard.failOnMissingFiles=false`.
3. O R8 removeu o método sintético `public static SerializationFeature[] values()` usado por reflexão (`Class.getEnumConstants()`) durante o inicializador estático `app.tauri.plugin.PluginManager.<clinit>()` → `ObjectMapper.<init>()`, disparado no primeiro `MainActivity.onCreate()` antes mesmo de o WebView ou o banco SQLite abrirem.
4. **Por que a CI anterior não pegou:** o workflow `android.yml` compilava com `--debug` (`isMinifyEnabled = false`), enquanto o APK distribuído (`release.yml`) compilava a variante `release` com R8 ativo.

### Risco de Compatibilidade #2 — Alinhamento ELF de 16 KB e Binário Stockfish Android (Confirmado via `llvm-objdump`)
A auditoria ELF com `llvm-objdump -p` no APK `v1.0.0-rc.3` revelou:
- `libchessforge.so` possuía segmentos `PT_LOAD` alinhados em **`2**12` (4 KB)** em vez de `2**14` (16 KB).
- O binário pré-compilado oficial `stockfish-android-arm64-universal` (`libstockfish.so`) era empacotado como **`ET_EXEC` estático não-PIE**, compilado para `android29` com segmentos `LOAD` em **`2**12` (4 KB)** — o que, além de incompatível com o requisito de 16 KB do Android 15+, provocava `SIGSEGV` sob `ndk_translation` no emulador Android 15.

### Hipóteses investigadas e descartadas
- **Exportações JNI ausentes:** descartada (`llvm-nm -D libchessforge.so` confirmou todas as funções `Java_app_chessforge_android_*` e `Java_app_tauri_plugin_PluginManager_*`).
- **Panic no setup Rust/SQLite:** descartada para o crash de abertura, pois a exceção ocorria em Java antes do carregamento da UI; ainda assim, endurecemos `ProcessSession::start` (removendo `.expect()` de pipes) e a restauração do rascunho de workspace em `App.tsx`.

---

## 5. Correções Implementadas

1. **ProGuard / R8 (`src-tauri/gen/android/app/build.gradle.kts` e `src-tauri/gen/android/app/proguard-rules.pro`):**
   - Incluído `getDefaultProguardFile("proguard-android-optimize.txt")` no build `release`.
   - Adicionadas regras explícitas preservando `values()` / `valueOf(String)` de todos os `enum`, `com.fasterxml.jackson.**`, `app.tauri.**`, `app.chessforge.android.**`, `@app.tauri.annotation.*`, `@android.webkit.JavascriptInterface`, `kotlin.Metadata`, `androidx.lifecycle.**` e atributos `Signature,InnerClasses,EnclosingMethod,RuntimeVisibleAnnotations,AnnotationDefault,SourceFile,LineNumberTable`.
2. **Alinhamento ELF de 16 KB em `libchessforge.so` (`.cargo/config.toml`):**
   - Adicionado `rustflags = ["-C", "link-arg=-Wl,-z,max-page-size=16384"]` para `aarch64-linux-android` e `x86_64-linux-android`.
   - Verificado com `llvm-objdump -p`: todos os 4 segmentos `PT_LOAD` de `libchessforge.so` agora possuem **`align 2**14` (16 KB)**.
3. **Stockfish 19 Android compilado em PIE + 16 KB + API 24+ (`scripts/prepare-bundled-stockfish.ps1` e `scripts/prepare-bundled-stockfish.sh`):**
   - A partir do pacote oficial `sf_19` (SHA-256 `ebb24051aa4a...`) e da rede oficial `nn-1a298aa575a0.nnue` (SHA-256 `1a298aa575a0...`), sem qualquer modificação no código-fonte do Stockfish (GPLv3 integralmente preservada), compilamos com NDK 27 (`aarch64-linux-android24-clang++`) usando `-fPIE -pie -static-libstdc++ -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384`.
   - Verificado com `llvm-readelf -h` e `llvm-objdump -p`: `Type: DYN (PIE)`, `Machine: AArch64`, e todos os 4 segmentos `PT_LOAD` com **`align 2**14` (16 KB)**.
4. **Robustez de inicialização e UX nativa Android (`MainActivity.kt`, `src-tauri/src/engine.rs`, `src/App.tsx`, `src/styles.css`):**
   - Configurado contraste adequado da barra de status e navegação (`SystemBarStyle.dark(Color.TRANSPARENT)`).
   - Removidos `.expect()` na abertura dos pipes UCI em `ProcessSession::start` e protegido `importStudy` na restauração do rascunho em `App.tsx`.
   - Corrigidos três defeitos visuais detectados nas capturas reais do emulador: espaçamento seguro superior (`env(safe-area-inset-top)`), barra inferior sem sobreposição com a barra de gestos do Android, e `.board-row` em mobile corrigido para exibir a barra de avaliação em largura total acima do tabuleiro.

---

## 6. Evidências de Verificação Real Pós-Correção

| Verificação | Ambiente real executado | Resultado |
| --- | --- | --- |
| Instalação limpa + abertura fria (4 KB) | `chessforge_api35_4k` (Android 15, SDK 35, `PAGE_SIZE=4096`) | **PASSOU** — `LaunchState: COLD`, PID ativo `4890`, **0 crashes** no buffer `logcat -b crash`, UI completa renderizada (`docs/screenshots/android-native-api35-4k-settled.png`) |
| Encerramento forçado + reabertura | `chessforge_api35_4k` (`am force-stop` + `am start`) | **PASSOU** — `LaunchState: COLD` em `1438 ms`, PID `5087` ativo |
| Modo offline + rotação (retrato ↔ paisagem) | `chessforge_api35_4k` (`svc wifi/data disable`, `user_rotation 1 -> 0`) | **PASSOU** — processo manteve o mesmo PID `5087` sem crash |
| Instalação limpa + abertura fria (16 KB) | `chessforge_api35_16k` (Android 15, SDK 35, `PAGE_SIZE=16384`) | **PASSOU** — `LaunchState: COLD` em `3070 ms`, PID ativo `2813`, **0 crashes** e **0 alertas de página 16 KB** (`docs/screenshots/android-native-api35-16k-boot.png`) |
| Alinhamento ELF `libchessforge.so` e `libstockfish.so` | `llvm-objdump -p` (NDK `27.2.12479018`) | **PASSOU** — 100% dos 8 segmentos `PT_LOAD` (`4` em cada `.so`) em `align 2**14` (16 KB) |
| APK final `1.0.0-rc.4` (`versionCode = 1000004`) — abertura fria + rotação + reabertura em 16 KB | `chessforge_api35_16k` (Android 15, SDK 35, `PAGE_SIZE=16384`) | **PASSOU** — `LaunchState: COLD` (`1022 ms`, PID `3023`), reabertura após `force-stop` (`767 ms`, PID `4133`) mantida em rotação retrato ↔ paisagem (`PID 4133`), **0 crashes** do `app.chessforge.android`, **0 avisos de página 16 KB** e onboarding renderizado com safe-area limpa (`docs/screenshots/android-native-api35-16k-boot.png`) |
| Execução UCI real de `libstockfish.so` (Stockfish 19 PIE + 16 KB) no Android 15 16 KB | `adb shell` em `chessforge_api35_16k` executando `lib/arm64/libstockfish.so` (`99.895.848 bytes`) | **PASSOU (exit code `0`)** — respondeu `id name Stockfish 19`, `uciok`, `readyok` e `bestmove a7a6 ponder f3e5` em `position startpos moves e2e4 e7e5 g1f3` (`go depth 8`) |

---

## 7. Limitações Conhecidas e Instruções para Coleta de Logs em Aparelho Físico

- **Limitação explícita:** embora a correção tenha sido comprovada em execução real nos emuladores oficiais Android 15 (4 KB e 16 KB), **ainda não foi executada no smartphone físico do proprietário** (ambiente sem aparelho físico conectado via USB).
- **Caso ocorra qualquer problema no aparelho físico, colete o log exato em 3 comandos:**
  1. Conecte o celular no PC com Depuração USB ativada.
  2. Abra o terminal na pasta do ADB e execute:
     ```powershell
     adb logcat -c
     adb shell am start -W -n app.chessforge.android/.MainActivity
     adb logcat -b crash -d > chessforge-android-crash.txt
     ```
  3. Envie o arquivo `chessforge-android-crash.txt` (sem incluir PGNs ou dados pessoais).
