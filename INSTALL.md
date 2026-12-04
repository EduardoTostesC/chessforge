# Instalação, Atualização e Desinstalação — ChessForge (`1.0.0-rc.1`)

> **Atenção:** `1.0.0-rc.1` é uma **release candidata** para validação final. Consulte [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md) para os critérios de aprovação da versão definitiva `1.0.0` e os limites conhecidos.

---

## 1. Windows x64

### Requisitos mínimos
- Windows 10 (64 bits, versão 1809+) ou Windows 11 (64 bits).
- Microsoft Edge WebView2 Runtime (pré-instalado no Windows 11 e presente na maioria dos sistemas Windows 10 atualizados).
- Opcional para análise com engine: executável oficial do **Stockfish** para Windows (`.exe`, distribuído separadamente sob GPLv3 em [stockfishchess.org](https://stockfishchess.org/download/)).

### Verificação de integridade (SHA-256)
Antes de executar o instalador, confira o hash SHA-256 no PowerShell:

```powershell
Get-FileHash .\ChessForge_1.0.0-rc.1_x64-setup.exe -Algorithm SHA256
```

Compare o valor retornado com o hash publicado no relatório da release ([RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md)).

### Instalação
1. Execute `ChessForge_1.0.0-rc.1_x64-setup.exe` (instalador NSIS em português brasileiro).
2. Caso o Windows SmartScreen exiba alerta de aplicativo não assinado (enquanto a assinatura Authenticode ainda não estiver configurada para a 1.0 definitiva), verifique o SHA-256 acima antes de prosseguir.
3. Abra o **ChessForge** e, em **Configurações → Stockfish**, selecione o executável `.exe` oficial do Stockfish se desejar análise local.

### Atualização a partir de versões anteriores (`0.1.x` – `0.4.x`)
- O identificador Windows (`app.chessforge.desktop`) foi preservado integralmente. O banco local permanece em `%LOCALAPPDATA%\app.chessforge.desktop\chessforge.sqlite3`.
- **Recomendação antes de atualizar:** se já usa uma versão compatível com backup portátil (`cf-backup-v1`), exporte um arquivo `.cfbackup` em **Configurações → Backup Portátil**. Em versões anteriores (`0.4.x`), feche o ChessForge completamente antes de instalar a nova versão (não copie arquivos `-wal` com o aplicativo aberto).
- Ao abrir a `1.0.0-rc.1`, as migrações SQLite não destrutivas (`v1 → v11`) rodam automaticamente em transação atômica preservando configurações, estudo aberto, catálogo, análises, repertórios e revisões FSRS-5.

### Desinstalação
- Utilize **Configurações do Windows → Aplicativos → Aplicativos instalados → ChessForge → Desinstalar** (ou o desinstalador NSIS na pasta de instalação).
- Os dados locais do usuário em `%LOCALAPPDATA%\app.chessforge.desktop\` podem ser mantidos ou removidos manualmente após exportar seu `.cfbackup`.

---

## 2. Android (`arm64-v8a`)

### Requisitos mínimos
- Android 7.0 (API 24) ou superior em arquitetura **ARM64 (`arm64-v8a`)**.
- WebView do sistema atualizada (Android System WebView / Chrome).

### Instalação do APK (testes / sideload)
- O artefato `app-universal-release-unsigned.apk` gerado sem keystore de produção precisa ser assinado com `apksigner` ou via variáveis de ambiente (`CHESSFORGE_KEYSTORE_*`, veja [BUILD_ANDROID.md](BUILD_ANDROID.md)) antes da instalação no aparelho.
- Após assinar o APK (ou usar um build assinado):
  ```powershell
  adb install -r chessforge-1.0.0-rc.1-arm64-signed.apk
  ```
- Para distribuição na Google Play, utilize o artefato **AAB** (`app-universal-release.aab`) assinado com a chave de upload da Play Console.

### Atualização no Android
- Assine a nova versão com a **mesma keystore** da instalação anterior; o Android atualizará mantendo o banco local SQLite (migrações `v1 → v11` automáticas na abertura).
- Para migrar dados entre Windows e Android, utilize **Configurações → Backup Portátil e Intercâmbio (`.cfbackup`)** — nunca copie arquivos SQLite brutos.

### Desinstalação no Android
- Desinstale normalmente pelo sistema Android. **Atenção:** o manifesto desativa intencionalmente o Android Auto Backup (`android:allowBackup="false"`) para proteger o banco WAL; exporte um `.cfbackup` criptografado antes de desinstalar caso deseje manter seus dados.

---

## 3. Limitações conhecidas na `1.0.0-rc.1`
- **Sem assinatura de código Authenticode (Windows) e sem keystore de produção versionada (Android):** necessários antes de distribuição pública final.
- **Validação presencial pendente:** a `1.0.0-rc.1` ainda aguarda testes presenciais em aparelho Android físico (`arm64-v8a`) e instalação NSIS em máquina Windows limpa.
- **Stockfish embarcado no Android (`libstockfish.so`):** não embutido no APK padrão para respeitar a licença GPLv3 sem redistribuição de pacote-fonte; consulte [BUILD_ANDROID.md](BUILD_ANDROID.md) para compilar e empacotar com os avisos GPLv3 correspondentes.
- **Tablebases Syzygy:** o usuário configura pastas locais com subconjuntos compactos (3–4 peças ~70 MB ou 3–5 peças ~1 GiB); nenhuma tablebase é baixada automaticamente.
