#Requires -Version 7.2
[CmdletBinding()]
param([string]$MakeNsis = 'makensis.exe')
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Use a Windows x64 build host.' }
$nsis = (Get-Command $MakeNsis -CommandType Application).Source
$root = Split-Path $PSScriptRoot
$triple = 'x86_64-pc-windows-msvc'
$before = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $root
try {
    $meta = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
    $version = ($meta.packages | Where-Object name -EQ diskglint).version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Use a numeric release version.' }
    $lock = (Get-FileHash Cargo.lock -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not (Select-String -Quiet -SimpleMatch "Cargo.lock SHA-256 $lock" packaging/THIRD-PARTY.txt)) {
        throw 'Dependency notices are stale. Run scripts/Update-Notices.ps1.'
    }
    $manifest = [xml](Get-Content -Raw packaging/windows/diskglint.manifest)
    if ($manifest.assembly.assemblyIdentity.version -ne "$version.0") {
        throw 'Update the assembly version in packaging/windows/diskglint.manifest.'
    }
    $std = Join-Path (rustc --print sysroot) 'share/doc/rust/COPYRIGHT-library.html'
    if (-not (Test-Path -LiteralPath $std -PathType Leaf)) { throw 'Missing Rust library copyright file.' }
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        "--remap-path-prefix=$root=/diskglint",
        "--remap-path-prefix=$env:USERPROFILE=/developer"
    ) -join [char]31
    cargo build --release --locked -p diskglint --target $triple
    if ($LASTEXITCODE) { throw 'Windows build failed.' }
    $binary = Get-Item -LiteralPath (Join-Path $meta.target_directory "$triple/release/diskglint.exe")
    if ($binary.VersionInfo.ProductVersion -ne $version -or $binary.VersionInfo.ProductName -ne 'Diskglint') {
        throw 'Unexpected Windows version resource.'
    }

    $stage = [IO.Directory]::CreateDirectory((Join-Path $root "target/package-windows/$version")).FullName
    $dist = [IO.Directory]::CreateDirectory((Join-Path $root 'dist/windows-x64')).FullName
    $base = "Diskglint-$version-windows-x64"
    $package = Join-Path $dist "$base-portable.zip"
    $installer = Join-Path $dist "$base-setup.exe"
    $files = [ordered]@{
        'Diskglint.exe' = $binary.FullName
        'README.txt' = 'packaging/windows/README.txt'
        'LICENSE.txt' = 'LICENSE'
        'THIRD-PARTY.txt' = 'packaging/THIRD-PARTY.txt'
        'Rust-Notices.html' = $std
    }
    $bytes = 0L
    foreach ($file in $files.GetEnumerator()) {
        $target = Join-Path $stage $file.Key
        Copy-Item -LiteralPath $file.Value -Destination $target -Force
        $bytes += (Get-Item -LiteralPath $target).Length
    }
    $kb = [math]::Ceiling($bytes/1024) + 128
    & $nsis /V2 /WX /INPUTCHARSET UTF8 "/DVERSION=$version" "/DSTAGE=$stage" "/DOUTPUT=$installer" "/DSIZE_KB=$kb" 'packaging/windows/Diskglint.nsi'
    if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
    $stream = [IO.File]::Open($package, 'Create', 'Write')
    try {
        $archive = [IO.Compression.ZipArchive]::new($stream, 'Create')
        try {
            foreach ($name in $files.Keys) {
                $source = Join-Path $stage $name
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $source, "Diskglint/$name", 'SmallestSize')
            }
        } finally { $archive.Dispose() }
    } finally { $stream.Dispose() }

    $lines = foreach ($file in @($installer,$package)) {
        $sum = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$sum  $([IO.Path]::GetFileName($file))"
    }
    $lines | Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    Write-Host "Packaged Diskglint $version in $dist"
    $lines
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $before
    Pop-Location
}
