#Requires -Version 7.2
# Run after changing Cargo.lock or bundled assets. Review the result before release.
[CmdletBinding()]
param([string]$CargoAbout = 'cargo-about')
$ErrorActionPreference = 'Stop'
$tool = (Get-Command $CargoAbout -CommandType Application).Source
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    $raw = Join-Path $root 'target/notices-raw.txt'
    [void][IO.Directory]::CreateDirectory((Split-Path $raw))
    & $tool generate --locked --workspace --fail -o $raw packaging/notices.hbs
    if ($LASTEXITCODE) { throw 'License inventory failed.' }
    $hash = (Get-FileHash Cargo.lock -Algorithm SHA256).Hash.ToLowerInvariant()
    $body = Get-Content -Raw -LiteralPath $raw
    # cargo-about may use the SPDX template when a monorepo omits the
    # license from an individual crate. Preserve upstream notices below.
    $body = $body.Replace('Copyright (c) <year> <copyright holders>', 'See the supplementary copyright notices at the end of this file.')
    $parts = @($body, "Supplementary notices", "=====================", "Cargo.lock SHA-256 $hash")
    $extras = Get-ChildItem -Path 'assets/fonts/*-LICENSE.txt','assets/licenses/*.txt','packaging/supplement/*.txt' -File |
        Sort-Object -Property Name
    foreach ($file in $extras) {
        $parts += @('', '------------------------------------------------------------------------', $file.Name, '', (Get-Content -LiteralPath $file -Raw))
    }
    $out = ($parts -join [Environment]::NewLine) -replace "\r\n?", [string][char]10
    $out = $out -replace '(?m)[ \t]+$', ''
    $path = Join-Path $root 'packaging/THIRD-PARTY.txt'
    [IO.File]::WriteAllText($path, $out.TrimEnd() + [char]10)
    Write-Host "Updated $path"
} finally {
    Pop-Location
}
