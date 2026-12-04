<#
.SYNOPSIS
Baixa, valida criptograficamente (SHA-256 e SHA-1) e prepara as ferramentas oficiais NSIS
exigidas pelo @tauri-apps/cli 2.13.0 (tauri-bundler 2.11.0) no cache versionado do Tauri.

.DESCRIPTION
Mantém a validação de integridade estrita sem desabilitar verificações do Tauri.
Adiciona retentativas com backoff exponencial, conferência de Content-Length e limpeza
atômica de arquivos parciais para mitigar falhas transitórias de download no GitHub Actions.
#>
[CmdletBinding()]
param(
    [string]$ToolsRoot = (Join-Path $env:LOCALAPPDATA "tauri"),
    [int]$MaxAttempts = 4
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13

$NsisSpec = @{
    Name           = "NSIS-3.13"
    Url            = "https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip"
    ZipSha256      = "BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8"
    ZipSha1        = "DB14F8AF2EA346B786C6AE19343F61AAF5E09B8E"
    ExpectedBytes  = 2363925
    TargetDir      = (Join-Path $ToolsRoot "NSIS-3.13")
    VerifyExeRel   = "NSIS.exe"
    VerifyExeSha1  = "6D45D4E8CCF18FE1FDAC9164058F356102A2ECF2"
}

$PluginSpec = @{
    Name        = "nsis_tauri_utils-0.6.1"
    Url         = "https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.6.1/nsis_tauri_utils.zip"
    ZipSha256   = "83AEDE92017AC290A7F2BD606B01950CAB2C0E88093D5F2DC9D2AE83BD94DB96"
    TargetDir   = (Join-Path (Join-Path $ToolsRoot "NSIS-plugins") "nsis_tauri_utils-0.6.1")
    DllHashes   = @{
        "Plugins\x86-unicode\nsis_tauri_utils.dll"   = "FC918620B9B0CF5166BF2D341E961C60A10B27161F668225E6BFF41E5371A8B9"
        "Plugins\x86-ansi\nsis_tauri_utils.dll"      = "F4987CF181A1B52DCDCE0FC0CE5E1674BEE9B6D10BDA9BFD69E136B36D517014"
        "Plugins\amd64-unicode\nsis_tauri_utils.dll" = "5DC24F5CEB783D7E90BFBE62548CFBB059B1CB9AD7618CBDBFA28FA5D3B992D6"
    }
}

function Test-FileHashMatch {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$Algorithm,
        [Parameter(Mandatory)][string]$Expected
    )
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $actual = (Get-FileHash -LiteralPath $Path -Algorithm $Algorithm).Hash.ToUpperInvariant()
    return $actual -eq $Expected.ToUpperInvariant()
}

function Invoke-VerifiedDownload {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][string]$Url,
        [Parameter(Mandatory)][string]$Destination,
        [Parameter(Mandatory)][string]$ExpectedSha256,
        [string]$ExpectedSha1 = "",
        [long]$ExpectedBytes = 0
    )

    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        if (Test-Path -LiteralPath $Destination) {
            Remove-Item -LiteralPath $Destination -Force
        }
        try {
            Write-Host "[$Name] Tentativa $attempt/$MaxAttempts - baixando $Url"
            Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing -TimeoutSec 60 -UserAgent "ChessForge-CI/0.4.1"

            $length = (Get-Item -LiteralPath $Destination).Length
            if ($ExpectedBytes -gt 0 -and $length -ne $ExpectedBytes) {
                throw "Tamanho divergente para ${Name}: esperado $ExpectedBytes bytes, recebido $length bytes."
            }

            $actualSha256 = (Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash.ToUpperInvariant()
            if ($actualSha256 -ne $ExpectedSha256.ToUpperInvariant()) {
                throw "SHA-256 divergente para ${Name}: esperado $ExpectedSha256, obtido $actualSha256."
            }

            if ($ExpectedSha1) {
                $actualSha1 = (Get-FileHash -LiteralPath $Destination -Algorithm SHA1).Hash.ToUpperInvariant()
                if ($actualSha1 -ne $ExpectedSha1.ToUpperInvariant()) {
                    throw "SHA-1 divergente para ${Name}: esperado $ExpectedSha1, obtido $actualSha1."
                }
            }

            Write-Host "[$Name] Integridade verificada (SHA-256=$actualSha256)."
            return
        }
        catch {
            if (Test-Path -LiteralPath $Destination) {
                Remove-Item -LiteralPath $Destination -Force -ErrorAction SilentlyContinue
            }
            Write-Warning "[$Name] Falha na tentativa ${attempt}/${MaxAttempts}: $_"
            if ($attempt -eq $MaxAttempts) {
                throw "Não foi possível obter ${Name} íntegro após $MaxAttempts tentativas: $_"
            }
            $delay = [int][Math]::Pow(2, $attempt)
            Write-Host "[$Name] Aguardando ${delay}s antes de nova tentativa..."
            Start-Sleep -Seconds $delay
        }
    }
}

New-Item -ItemType Directory -Force -Path $ToolsRoot | Out-Null

# 1. Preparar NSIS 3.13
$nsisExePath = Join-Path $NsisSpec.TargetDir $NsisSpec.VerifyExeRel
$makensisPath = Join-Path $NsisSpec.TargetDir "makensis.exe"
$nsisCacheValid = (Test-Path -LiteralPath $makensisPath -PathType Leaf) -and
    (Test-FileHashMatch -Path $nsisExePath -Algorithm "SHA1" -Expected $NsisSpec.VerifyExeSha1)

if ($nsisCacheValid) {
    Write-Host "[NSIS-3.13] Cache local validado em $($NsisSpec.TargetDir)."
} else {
    $tempRoot = Join-Path ([IO.Path]::GetTempPath()) ("chessforge-nsis-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
    try {
        $zipPath = Join-Path $tempRoot "nsis-3.13.zip"
        Invoke-VerifiedDownload `
            -Name $NsisSpec.Name `
            -Url $NsisSpec.Url `
            -Destination $zipPath `
            -ExpectedSha256 $NsisSpec.ZipSha256 `
            -ExpectedSha1 $NsisSpec.ZipSha1 `
            -ExpectedBytes $NsisSpec.ExpectedBytes

        $extractDir = Join-Path $tempRoot "extract"
        Expand-Archive -LiteralPath $zipPath -DestinationPath $extractDir -Force
        $extractedRoot = Join-Path $extractDir "nsis-3.13"
        if (-not (Test-Path -LiteralPath $extractedRoot -PathType Container)) {
            throw "Estrutura inesperada no arquivo nsis-3.13.zip."
        }
        if (-not (Test-FileHashMatch -Path (Join-Path $extractedRoot $NsisSpec.VerifyExeRel) -Algorithm "SHA1" -Expected $NsisSpec.VerifyExeSha1)) {
            throw "NSIS.exe extraído falhou na verificação SHA-1."
        }

        if (Test-Path -LiteralPath $NsisSpec.TargetDir) {
            Remove-Item -LiteralPath $NsisSpec.TargetDir -Recurse -Force
        }
        Move-Item -LiteralPath $extractedRoot -Destination $NsisSpec.TargetDir
        Write-Host "[NSIS-3.13] Instalado e verificado em $($NsisSpec.TargetDir)."
    }
    finally {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# 2. Preparar nsis_tauri_utils 0.6.1
$pluginCacheValid = $true
foreach ($entry in $PluginSpec.DllHashes.GetEnumerator()) {
    $dllPath = Join-Path $PluginSpec.TargetDir $entry.Key
    if (-not (Test-FileHashMatch -Path $dllPath -Algorithm "SHA256" -Expected $entry.Value)) {
        $pluginCacheValid = $false
        break
    }
}

if ($pluginCacheValid) {
    Write-Host "[nsis_tauri_utils-0.6.1] Cache local validado em $($PluginSpec.TargetDir)."
} else {
    $tempRoot = Join-Path ([IO.Path]::GetTempPath()) ("chessforge-nsis-plugin-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
    try {
        $zipPath = Join-Path $tempRoot "nsis_tauri_utils.zip"
        Invoke-VerifiedDownload `
            -Name $PluginSpec.Name `
            -Url $PluginSpec.Url `
            -Destination $zipPath `
            -ExpectedSha256 $PluginSpec.ZipSha256

        $extractDir = Join-Path $tempRoot "extract"
        Expand-Archive -LiteralPath $zipPath -DestinationPath $extractDir -Force

        foreach ($entry in $PluginSpec.DllHashes.GetEnumerator()) {
            $dllPath = Join-Path $extractDir $entry.Key
            if (-not (Test-FileHashMatch -Path $dllPath -Algorithm "SHA256" -Expected $entry.Value)) {
                throw "DLL $($entry.Key) extraída falhou na verificação SHA-256."
            }
        }

        $pluginsParent = Split-Path -Parent $PluginSpec.TargetDir
        New-Item -ItemType Directory -Force -Path $pluginsParent | Out-Null
        if (Test-Path -LiteralPath $PluginSpec.TargetDir) {
            Remove-Item -LiteralPath $PluginSpec.TargetDir -Recurse -Force
        }
        Move-Item -LiteralPath $extractDir -Destination $PluginSpec.TargetDir
        Write-Host "[nsis_tauri_utils-0.6.1] Instalado e verificado em $($PluginSpec.TargetDir)."
    }
    finally {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "Ferramentas NSIS verificadas e prontas em $ToolsRoot."
