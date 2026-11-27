# Compilação Windows x64

Use Windows x64, Node.js 24 LTS, Rust estável no alvo `x86_64-pc-windows-msvc`, WebView2 Runtime e Visual Studio 2022 Build Tools com desenvolvimento para desktop em C++. [Pré-requisitos Tauri](https://v2.tauri.app/start/prerequisites/)

```powershell
npm ci
npm run tauri -- build --bundles nsis
```

| Artefato | Caminho |
| --- | --- |
| Executável | `src-tauri/target/release/chessforge.exe` |
| Instalador | `src-tauri/target/release/bundle/nsis/` |

O instalador NSIS segue a configuração padrão do Tauri para WebView2. A análise local requer Windows com WebView2 já instalado. O Stockfish é instalado separadamente. O executável avulso usa a mesma pasta de dados da instalação. [Empacotamento para Windows](https://v2.tauri.app/distribute/windows-installer/)

Execute o instalador para instalar ou atualizar. Para desinstalar, use **Aplicativos instalados** no Windows. Para remover também os dados locais, faça as exportações necessárias antes de remover a pasta indicada em [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md). Os binários de desenvolvimento são sem assinatura e podem acionar o SmartScreen.

O workflow `.github/workflows/windows.yml` testa e publica os dois arquivos como artefatos do job no GitHub Actions.
