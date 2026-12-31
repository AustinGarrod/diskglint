#Requires -Version 7.2
# Use a dedicated, disposable NTFS sample. Detailed review images can include
# the local path and stay outside version control.
[CmdletBinding()]
param([switch]$PublishScreenshots)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$sample = Join-Path $root '.local/Studio'
$output = Join-Path $root '.local/screenshots'
$old = $env:DISKGLINT_SAMPLE, $env:DISKGLINT_IMAGES, $env:DISKGLINT_DETAILS
Push-Location $root
try {
    if (-not (Test-Path -LiteralPath $sample)) {
        & "$PSScriptRoot/New-Sample.ps1" -Path $sample
    }
    $env:DISKGLINT_SAMPLE = $sample
    $env:DISKGLINT_IMAGES = $output
    $env:DISKGLINT_DETAILS = '1'
    cargo test -p diskglint --locked --bin diskglint render_desktop -- --ignored --nocapture
    if ($LASTEXITCODE) { throw 'Desktop rendering failed.' }
    if ($PublishScreenshots) {
        $dest = [IO.Directory]::CreateDirectory((Join-Path $root 'docs/images')).FullName
        foreach ($name in 'light-selected','dark','light-types','compact-drives') {
            Copy-Item -LiteralPath (Join-Path $output "$name.png") -Destination $dest -Force
        }
        Write-Host 'Updated docs/images locally. Review all four images for private paths before committing.'
    }
    Write-Host "Review all frames in $output"
} finally {
    $env:DISKGLINT_SAMPLE, $env:DISKGLINT_IMAGES, $env:DISKGLINT_DETAILS = $old
    Pop-Location
}
