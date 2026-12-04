# Compilação Windows x64

Use Windows x64, Node.js 24 LTS, Rust estável no alvo `x86_64-pc-windows-msvc`, WebView2 Runtime e Visual Studio 2022 Build Tools com desenvolvimento para desktop em C++. [Pré-requisitos Tauri](https://v2.tauri.app/start/prerequisites/)

```powershell
npm ci
pwsh -NoProfile -File scripts/prepare-nsis-tools.ps1
$env:NSIS_PATH = Join-Path $env:LOCALAPPDATA "tauri\NSIS-3.13"
npm run tauri -- build --bundles nsis
```

O script `scripts/prepare-nsis-tools.ps1` prepara no cache versionado do `@tauri-apps/cli@2.13.0` (`%LOCALAPPDATA%\tauri\NSIS-3.13` e `NSIS-plugins\nsis_tauri_utils-0.6.1`) as ferramentas oficiais NSIS 3.13 e `nsis_tauri_utils` 0.6.1 com retentativas controladas e verificação criptográfica dupla (**SHA-256 + SHA-1** do arquivo e dos binários extraídos), mantendo intactas todas as validações nativas do `tauri-bundler`.

| Artefato | Caminho |
| --- | --- |
| Executável | `src-tauri/target/release/chessforge.exe` |
| Instalador NSIS | `src-tauri/target/release/bundle/nsis/ChessForge_1.0.0-rc.1_x64-setup.exe` |

O instalador NSIS segue a configuração padrão do Tauri para WebView2. A análise local requer Windows com WebView2 já instalado. O Stockfish é instalado separadamente. O executável avulso usa a mesma pasta de dados da instalação. [Empacotamento para Windows](https://v2.tauri.app/distribute/windows-installer/)

Execute o instalador para instalar ou atualizar. Para desinstalar, use **Aplicativos instalados** no Windows. Para remover também os dados locais, faça as exportações necessárias antes de remover a pasta indicada em [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md). Os binários de desenvolvimento são sem assinatura e podem acionar o SmartScreen.

## Pipeline CI (`.github/workflows/windows.yml`)

O workflow separa explicitamente compilação e empacotamento em dois jobs:

1. **`verify-and-compile`**: executa `npm ci`, `npm audit`, `cargo audit`, `npm run build`, `npm test`, `npm run test:e2e`, `cargo fmt --check`, `cargo clippy`, `cargo test` e `npm run tauri -- build --no-bundle`, publicando **`ChessForge-Windows-x64-binary-diagnostic`** (`chessforge.exe`, `SHA256SUMS-binary.txt`, `THIRD_PARTY_LICENSES.md` e `licenses/`) apenas como artefato de diagnóstico de compilação.
2. **`package-nsis`** (`needs: verify-and-compile`): valida o SHA-256 do binário compilado, prepara/verifica as ferramentas NSIS com `scripts/prepare-nsis-tools.ps1` (com cache versionado por hash), gera o instalador com `npm run tauri -- bundle --bundles nsis` e publica **`ChessForge-Windows-x64-nsis-installer`** com `SHA256SUMS-nsis.txt`. Uma falha de empacotamento mantém o workflow falho (sem divulgar release incompleta), preservando o artefato de compilação para diagnóstico.
