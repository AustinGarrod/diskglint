#Requires -Version 7.2
# No hosted builds. Add -MacTargets when both Apple rustup targets are present.
[CmdletBinding()]
param([switch]$MacTargets)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
$flags = $env:RUSTDOCFLAGS
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE) { throw 'Formatting failed.' }
    cargo clippy --workspace --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Lint failed.' }
    cargo test --workspace --locked
    if ($LASTEXITCODE) { throw 'Tests failed.' }
    $env:RUSTDOCFLAGS = '-D warnings'
    cargo doc --workspace --no-deps --locked
    if ($LASTEXITCODE) { throw 'Rust documentation failed.' }
    if ($MacTargets) {
        foreach ($target in 'aarch64-apple-darwin', 'x86_64-apple-darwin') {
            cargo check --workspace --locked --all-targets --target $target
            if ($LASTEXITCODE) { throw "Type check failed for $target." }
        }
    }
} finally {
    $env:RUSTDOCFLAGS = $flags
    Pop-Location
}
