# Prepara e valida criptograficamente (SHA-256) os binários oficiais Stockfish 19
# para empacotamento all-in-one no Windows x64 e Android arm64-v8a (processo UCI isolado, GPLv3).
# No Android arm64-v8a, compila o código-fonte oficial sf_19 (verificado por SHA-256) com o
# Android NDK 27 em modo PIE + alinhamento ELF de 16 KB (LOAD align 2**14) e rede oficial NNUE
# verificada por SHA-256, garantindo compatibilidade total com Android 7–16 (páginas 4 KB e 16 KB).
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
$NnueUrlPrimary = "https://tests.stockfishchess.org/api/nn/nn-1a298aa575a0.nnue"
$NnueUrlFallback = "https://github.com/official-stockfish/networks/raw/master/nn-1a298aa575a0.nnue"
$NnueSha256 = "1a298aa575a085434d29027978dc36867fe9c5bcea9376654b7a8eba1e52dfc2"

function Assert-Sha256([string]$Path, [string]$Expected, [string]$Label) {
  $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -ne $Expected.ToLowerInvariant()) {
    throw "SHA-256 divergente para $Label ($Path): esperado $Expected, obtido $actual."
  }
}

function Assert-Elf16K([string]$SoPath, [string]$ObjdumpPath) {
  $loads = & $ObjdumpPath -p $SoPath | Select-String "^\s+LOAD\s"
  if (-not $loads) { throw "Nenhum segmento LOAD encontrado em $SoPath" }
  foreach ($line in $loads) {
    if ($line.Line -notmatch "align 2\*\*14") {
      throw "Segmento LOAD sem alinhamento 16 KB em $SoPath : $($line.Line.Trim())"
    }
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
      curl.exe -fsSL $WinZipUrl -o $zipPath
      if ($LASTEXITCODE -ne 0) { throw "Falha ao baixar $WinZipUrl" }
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
  $ndkRoot = if ($env:NDK_HOME) { $env:NDK_HOME } else { Join-Path $env:LOCALAPPDATA "ChessForgeDev\android\sdk\ndk\27.2.12479018" }
  $llvmBin = Join-Path $ndkRoot "toolchains\llvm\prebuilt\windows-x86_64\bin"
  $cxx = Join-Path $llvmBin "aarch64-linux-android24-clang++.cmd"
  $strip = Join-Path $llvmBin "llvm-strip.exe"
  $objdump = Join-Path $llvmBin "llvm-objdump.exe"

  if (-not (Test-Path -LiteralPath $cxx)) {
    throw "Android NDK 27 não encontrado em $ndkRoot (esperado $cxx)."
  }

  $jniDir = Join-Path $RepoRoot "src-tauri\gen\android\app\src\main\jniLibs\arm64-v8a"
  $destSo = Join-Path $jniDir "libstockfish.so"
  New-Item -ItemType Directory -Force -Path $jniDir | Out-Null

  $cachedPie16k = Join-Path $CacheAndDir "build-16k\libstockfish-16k.so"
  if (Test-Path -LiteralPath $cachedPie16k) {
    Assert-Elf16K $cachedPie16k $objdump
    Copy-Item -LiteralPath $cachedPie16k -Destination $destSo -Force
    Assert-Elf16K $destSo $objdump
    Write-Output "[OK] Stockfish 19 Android arm64-v8a (PIE + 16 KB) copiado do cache verificado: $destSo"
    exit 0
  }

  New-Item -ItemType Directory -Force -Path $CacheAndDir | Out-Null
  $tarPath = Join-Path $CacheAndDir "stockfish-android-arm64-universal.tar.gz"
  if (-not (Test-Path -LiteralPath $tarPath)) {
    Write-Output "[INFO] Baixando pacote oficial Stockfish 19 (sf_19)..."
    curl.exe -fsSL $AndTarUrl -o $tarPath
    if ($LASTEXITCODE -ne 0) { throw "Falha ao baixar $AndTarUrl" }
  }
  Assert-Sha256 $tarPath $AndTarSha256 "Stockfish 19 Android tar.gz oficial"

  $extractDir = Join-Path $CacheAndDir "extracted"
  $srcDir = Join-Path $extractDir "stockfish\src"
  if (-not (Test-Path -LiteralPath $srcDir)) {
    New-Item -ItemType Directory -Force -Path $extractDir | Out-Null
    tar -xzf $tarPath -C $extractDir
    if ($LASTEXITCODE -ne 0) { throw "Falha ao extrair $tarPath" }
  }

  $nnuePath = Join-Path $srcDir "nn-1a298aa575a0.nnue"
  if (-not (Test-Path -LiteralPath $nnuePath)) {
    Write-Output "[INFO] Baixando rede NNUE oficial nn-1a298aa575a0.nnue..."
    curl.exe -fsSL $NnueUrlPrimary -o $nnuePath
    if ($LASTEXITCODE -ne 0) {
      curl.exe -fsSL $NnueUrlFallback -o $nnuePath
      if ($LASTEXITCODE -ne 0) { throw "Falha ao baixar nn-1a298aa575a0.nnue" }
    }
  }
  Assert-Sha256 $nnuePath $NnueSha256 "Rede NNUE oficial Stockfish 19"

  $buildDir = Join-Path $CacheAndDir "build-16k"
  New-Item -ItemType Directory -Force -Path $buildDir | Out-Null

  $srcs = @(
    "attacks.cpp","benchmark.cpp","bitboard.cpp","evaluate.cpp","main.cpp",
    "misc.cpp","movegen.cpp","movepick.cpp","position.cpp",
    "search.cpp","thread.cpp","timeman.cpp","tt.cpp","uci.cpp","ucioption.cpp","tune.cpp","syzygy/tbprobe.cpp",
    "nnue/nnue_accumulator.cpp","nnue/nnue_misc.cpp","nnue/network.cpp",
    "nnue/features/half_ka_v2_hm.cpp","nnue/features/full_threats.cpp","nnue/features/pp_3wide.cpp",
    "engine.cpp","score.cpp","memory.cpp"
  )

  Write-Output "[INFO] Compilando Stockfish 19 oficial (sf_19) em PIE + alinhamento 16 KB para Android arm64-v8a..."
  Push-Location $srcDir
  try {
    $objs = @()
    foreach ($f in $srcs) {
      $obj = Join-Path $buildDir (($f -replace '[\\/]','_') + ".o")
      $objs += $obj
      & $cxx "-std=c++17" "-O3" "-DNDEBUG" "-DIS_64BIT" "-DUSE_NEON=8" "-DUSE_POPCNT" "-march=armv8-a" "-fPIE" "-stdlib=libc++" "-fno-exceptions" "-I." "-c" $f "-o" $obj
      if ($LASTEXITCODE -ne 0) { throw "Falha ao compilar $f" }
    }
    & $cxx "-fPIE" "-pie" "-static-libstdc++" "-Wl,-z,max-page-size=16384" "-Wl,-z,common-page-size=16384" "-o" $cachedPie16k @objs
    if ($LASTEXITCODE -ne 0) { throw "Falha ao linkar libstockfish-16k.so" }
    & $strip "--strip-unneeded" $cachedPie16k
  } finally {
    Pop-Location
  }

  Assert-Elf16K $cachedPie16k $objdump
  Copy-Item -LiteralPath $cachedPie16k -Destination $destSo -Force
  Assert-Elf16K $destSo $objdump
  Write-Output "[OK] Stockfish 19 Android arm64-v8a (PIE + 16 KB) compilado, verificado e posicionado: $destSo"
}
