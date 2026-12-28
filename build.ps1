param(
    [switch]$Test,
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
if ($SkipTests -and -not $Test) {
    & (Join-Path $PSScriptRoot 'scripts\publish.ps1') -SkipTests
} else {
    & (Join-Path $PSScriptRoot 'scripts\publish.ps1')
}
