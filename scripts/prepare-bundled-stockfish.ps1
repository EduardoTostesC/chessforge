# Prepara e valida criptograficamente (SHA-256) os binários oficiais Stockfish 19
# para empacotamento all-in-one no Windows x64 e Android arm64-v8a (processo UCI isolado, GPLv3).
param(
  [ValidateSet("all", "windows", "android")]
  [string]$Target = "all"
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$CacheWinDir = Join-Path $env:LOCALAPPDATA "ChessForgeDev\stockfish"
$CacheAndDir = Join-Path $env:LOCALAPPDATA "ChessForgeDev\stockfish-android"

# Hashes SHA-256 oficiais verificados da release oficial Stockfish sf_19
$WinZipUrl = "https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-windows-x86-64-universal.zip"
$WinZipSha256 = "3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7"
$WinExeSha256 = "45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0"

$AndTarUrl = "https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-android-arm64-universal.tar.gz"
$AndTarSha256 = "ebb24051aa4a222b4daaf049b882ecf1163d370c128fe02316602643f4d5e426"
$AndBinSha256 = "ffd8fc2004d3d19f9fdab95d84c92709aea92e8d3af405eda0b281b23cf1daf8"

function Assert-Sha256([string]$Path, [string]$Expected, [string]$Label) {
  $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -ne $Expected.ToLowerInvariant()) {
    throw "SHA-256 divergente para $Label ($Path): esperado $Expected, obtido $actual."
  }
}

if ($Target -eq "all" -or $Target -eq "windows") {
  $destDir = Join-Path $RepoRoot "src-tauri\bundled-stockfish"
  $destExe = Join-Path $destDir "stockfish-windows-x86-64.exe"
  New-Item -ItemType Directory -Force -Path $destDir | Out-Null

  $cachedExe = Join-Path $CacheWinDir "stockfish-windows-x86-64-universal.exe"
  if (Test-Path -LiteralPath $destExe) {
    Assert-Sha256 $destExe $WinExeSha256 "Stockfish 19 Windows x64 (staged)"
    Write-Output "[OK] Stockfish 19 Windows já posicionado e verificado: $destExe"
  } elseif (Test-Path -LiteralPath $cachedExe) {
    Assert-Sha256 $cachedExe $WinExeSha256 "Stockfish 19 Windows x64 (cache local)"
    Copy-Item -LiteralPath $cachedExe -Destination $destExe -Force
    Assert-Sha256 $destExe $WinExeSha256 "Stockfish 19 Windows x64 (staged)"
    Write-Output "[OK] Stockfish 19 Windows copiado do cache verificado: $destExe"
  } else {
    New-Item -ItemType Directory -Force -Path $CacheWinDir | Out-Null
    $zipPath = Join-Path $CacheWinDir "stockfish-windows-x86-64-universal.zip"
    if (-not (Test-Path -LiteralPath $zipPath)) {
      Write-Output "[INFO] Baixando Stockfish 19 oficial Windows x64..."
      Invoke-WebRequest -Uri $WinZipUrl -OutFile $zipPath -UseBasicParsing
    }
    Assert-Sha256 $zipPath $WinZipSha256 "Stockfish 19 Windows ZIP"
    $tmpExtract = Join-Path $CacheWinDir "extract_win"
    if (Test-Path $tmpExtract) { Remove-Item -Recurse -Force $tmpExtract }
    Expand-Archive -LiteralPath $zipPath -DestinationPath $tmpExtract -Force
    $found = Get-ChildItem -Path $tmpExtract -Recurse -Filter "stockfish-windows-x86-64*.exe" | Select-Object -First 1
    if (-not $found) { throw "Executável Stockfish Windows não encontrado após extração." }
    Assert-Sha256 $found.FullName $WinExeSha256 "Stockfish 19 Windows x64"
    Copy-Item -LiteralPath $found.FullName -Destination $destExe -Force
    Write-Output "[OK] Stockfish 19 Windows baixado, verificado e posicionado: $destExe"
  }
}

if ($Target -eq "all" -or $Target -eq "android") {
  $jniDir = Join-Path $RepoRoot "src-tauri\gen\android\app\src\main\jniLibs\arm64-v8a"
  $destSo = Join-Path $jniDir "libstockfish.so"
  New-Item -ItemType Directory -Force -Path $jniDir | Out-Null

  $cachedAnd = Join-Path $CacheAndDir "extracted\stockfish\stockfish-android-arm64-universal"
  if (Test-Path -LiteralPath $destSo) {
    Assert-Sha256 $destSo $AndBinSha256 "Stockfish 19 Android arm64-v8a (staged)"
    Write-Output "[OK] Stockfish 19 Android arm64-v8a já posicionado e verificado: $destSo"
  } elseif (Test-Path -LiteralPath $cachedAnd) {
    Assert-Sha256 $cachedAnd $AndBinSha256 "Stockfish 19 Android arm64-v8a (cache local)"
    Copy-Item -LiteralPath $cachedAnd -Destination $destSo -Force
    Assert-Sha256 $destSo $AndBinSha256 "Stockfish 19 Android arm64-v8a (staged)"
    Write-Output "[OK] Stockfish 19 Android arm64-v8a copiado do cache verificado: $destSo"
  } else {
    New-Item -ItemType Directory -Force -Path $CacheAndDir | Out-Null
    $tarPath = Join-Path $CacheAndDir "stockfish-android-arm64-universal.tar.gz"
    if (-not (Test-Path -LiteralPath $tarPath)) {
      Write-Output "[INFO] Baixando Stockfish 19 oficial Android arm64-v8a..."
      Invoke-WebRequest -Uri $AndTarUrl -OutFile $tarPath -UseBasicParsing
    }
    Assert-Sha256 $tarPath $AndTarSha256 "Stockfish 19 Android tar.gz"
    $tmpExtract = Join-Path $CacheAndDir "extracted"
    New-Item -ItemType Directory -Force -Path $tmpExtract | Out-Null
    tar -xzf $tarPath -C $tmpExtract
    if ($LASTEXITCODE -ne 0) { throw "Falha ao extrair $tarPath" }
    $found = Get-ChildItem -Path $tmpExtract -Recurse -File | Where-Object { $_.Name -match "^stockfish-android" } | Select-Object -First 1
    if (-not $found) { throw "Binário Stockfish Android não encontrado após extração." }
    Assert-Sha256 $found.FullName $AndBinSha256 "Stockfish 19 Android arm64-v8a"
    Copy-Item -LiteralPath $found.FullName -Destination $destSo -Force
    Write-Output "[OK] Stockfish 19 Android arm64-v8a baixado, verificado e posicionado: $destSo"
  }
}
