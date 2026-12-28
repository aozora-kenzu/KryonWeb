param(
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargoToml = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $version = $Matches[1]
} else {
    throw 'Could not parse version from Cargo.toml'
}

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:RUSTFLAGS = "-C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:libucrt.lib -C link-arg=/DEFAULTLIB:ucrt.lib --remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$root=kryonweb"

$outDir = Join-Path $root 'dist\win-x64'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

function Write-Sha256File([string]$FilePath) {
    $hash = (Get-FileHash -LiteralPath $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = Split-Path -Leaf $FilePath
    $shaPath = "$FilePath.sha256"
    [System.IO.File]::WriteAllText($shaPath, "$hash  $name`r`n", [System.Text.Encoding]::ASCII)
}

if (-not $SkipTests) {
    Write-Host "Running kryonweb unit tests..." -ForegroundColor Cyan
    cargo test -p kryonweb
    if ($LASTEXITCODE -ne 0) {
        throw "cargo test -p kryonweb failed with exit code $LASTEXITCODE"
    }
}

Write-Host "Building KryonWeb v$version (release)..." -ForegroundColor Cyan
cargo build --release -p kryonweb
if ($LASTEXITCODE -ne 0) {
    throw "cargo build -p kryonweb failed with exit code $LASTEXITCODE"
}
$exeOut = Join-Path $outDir 'KryonWeb.exe'
Copy-Item -LiteralPath (Join-Path $target 'release\kryonweb.exe') -Destination $exeOut -Force
Write-Sha256File $exeOut

if (-not $SkipTests) {
    Write-Host "Running kryonweb-setup unit tests..." -ForegroundColor Cyan
    cargo test -p kryonweb-setup
    if ($LASTEXITCODE -ne 0) {
        throw "cargo test -p kryonweb-setup failed with exit code $LASTEXITCODE"
    }
}

Write-Host "Building KryonWeb-Setup v$version (release)..." -ForegroundColor Cyan
cargo build --release -p kryonweb-setup
if ($LASTEXITCODE -ne 0) {
    throw "cargo build -p kryonweb-setup failed with exit code $LASTEXITCODE"
}
$setupOut = Join-Path $outDir 'KryonWeb-Setup.exe'
Copy-Item -LiteralPath (Join-Path $target 'release\kryonweb-setup.exe') -Destination $setupOut -Force
Write-Sha256File $setupOut

$zipName = "KryonWeb-v$version-win-x64-portable.zip"
Write-Host "Packaging $zipName..." -ForegroundColor Cyan
$stageRoot = Join-Path $target 'portable'
$portableDir = Join-Path $stageRoot 'KryonWeb'
if (Test-Path $stageRoot) { Remove-Item $stageRoot -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $portableDir 'data') | Out-Null
Copy-Item -LiteralPath $exeOut -Destination $portableDir -Force
Copy-Item -LiteralPath (Join-Path $root 'assets\portable.txt') -Destination (Join-Path $portableDir 'data\README.txt') -Force
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $portableDir 'LICENSE.txt') -Force
$zipOut = Join-Path $outDir $zipName
if (Test-Path $zipOut) { Remove-Item $zipOut -Force }
Compress-Archive -Path $portableDir -DestinationPath $zipOut -Force
Write-Sha256File $zipOut

Write-Host ""
Write-Host "Artifacts in dist\win-x64\:" -ForegroundColor Green
Get-ChildItem -LiteralPath $outDir -File | Sort-Object Name | ForEach-Object {
    if ($_.Extension -ne '.sha256') {
        $h = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
        '{0,-40} {1,8:N0} KB  {2}' -f $_.Name, ($_.Length / 1KB), $h
    }
}
