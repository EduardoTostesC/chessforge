Este diretório recebe o executável oficial verificado do Stockfish 19 (GPLv3, processo UCI isolado)
durante o empacotamento Windows x64 via:

  powershell -ExecutionPolicy Bypass -File scripts/prepare-bundled-stockfish.ps1 -Target windows

O executável `stockfish-windows-x86-64.exe` é ignorado no Git (.gitignore) para não inflar o histórico,
sendo verificado por SHA-256 e incluído automaticamente no instalador NSIS e pacote portátil.
Código-fonte oficial Stockfish 19: https://github.com/official-stockfish/Stockfish/releases/tag/sf_19
Licença completa incluída em `licenses/stockfish/COPYING.txt`.
