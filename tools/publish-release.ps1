# Publica uma GitHub Release do jogo com exe + SHA256SUMS.txt.
# Uso: .\tools\publish-release.ps1 -Tag v0.12.2-nome -Title "v0.12.2 - nome"
#      (opcional) -NotesFile caminho\notas.md
# Requer: gh autenticado (repo privado), toolchain no PATH (snippets do README).
param(
    [Parameter(Mandatory)][string]$Tag,
    [Parameter(Mandatory)][string]$Title,
    [string]$NotesFile
)
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target" }
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build falhou" }
    $exe = Join-Path $env:CARGO_TARGET_DIR "release\voxel-skeleton.exe"
    $hash = (Get-FileHash $exe -Algorithm SHA256).Hash
    $sums = Join-Path $env:CARGO_TARGET_DIR "release\SHA256SUMS.txt"
    "$hash  voxel-skeleton.exe" | Set-Content -Encoding ascii $sums
    $args = @("release", "create", $Tag, "--title", $Title, $exe, $sums)
    if ($NotesFile) { $args += @("--notes-file", $NotesFile) }
    gh @args
    if ($LASTEXITCODE -ne 0) { throw "gh release create falhou" }
    Write-Host "release $Tag publicada (sha256 $hash)"
} finally {
    Pop-Location
}
