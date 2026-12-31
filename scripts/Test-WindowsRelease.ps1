#Requires -Version 7.2
# Use only on a trusted local build or a separately verified release.
# -Install tests the real per-user installer and uninstaller. Refuse to
# touch existing installations, their registration or a shortcut.
[CmdletBinding()]
param(
    [string]$Directory = (Join-Path $PSScriptRoot '../dist/windows-x64'),
    [switch]$Install
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or -not [Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }
$dist = (Get-Item -LiteralPath $Directory).FullName
$lines = @(Get-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt'))
if ($lines.Count -ne 2) { throw 'Expected two checksums.' }
$artifacts = @{}
$release = $null
foreach ($line in $lines) {
    if ($line -cnotmatch '^([0-9a-f]{64})  (Diskglint-(\d+\.\d+\.\d+)-windows-x64-(setup\.exe|portable\.zip))$') {
        throw 'Invalid checksum entry.'
    }
    $sum, $file, $version, $kind = $Matches[1], $Matches[2], $Matches[3], $Matches[4]
    if ($release -and $release -ne $version) { throw 'Mixed versions.' }
    $release = $version
    $item = Join-Path $dist $file
    if ((Get-FileHash -LiteralPath $item -Algorithm SHA256).Hash -ne $sum) { throw "Checksum mismatch for $file." }
    $artifacts[$kind] = $item
}
if ($artifacts.Count -ne 2) { throw 'Expected an installer and a ZIP.' }
Write-Host "Both checksums match for $release."

function Invoke-ReleaseTool([string]$File, [string]$Arguments, [int]$Expected = 0) {
    $program = Start-Process -FilePath $File -WorkingDirectory $temp -ArgumentList $Arguments -PassThru -WindowStyle Hidden -Wait
    if ($program.ExitCode -ne $Expected) { throw "$File exited with $($program.ExitCode). Expected $Expected." }
}

function Test-Report([string]$Executable, [string]$Name) {
    $product = (Get-Item -LiteralPath $Executable).VersionInfo
    if ($product.FileVersion -ne $release -or $product.ProductName -ne 'Diskglint') { throw 'Version mismatch.' }
    $csv = Join-Path $temp "$Name report.csv"
    $parameters = '--export "{0}" "{1}"' -f $testFolder, $csv
    Invoke-ReleaseTool $Executable $parameters
    $report = @(Import-Csv -LiteralPath $csv)
    if ($report.Count -ne 4 -or $report[0].Files -ne '2' -or $report[0].Folders -ne '1' -or
        $report[0].'Logical bytes' -ne '13' -or $report[0].Partial -ne 'false' -or
        $report.'Relative path' -notcontains 'Photos\海.jpg') {
        throw 'Unexpected contents in the exported report.'
    }
    $original = (Get-FileHash -LiteralPath $csv).Hash
    Invoke-ReleaseTool $Executable $parameters 1
    if ((Get-FileHash -LiteralPath $csv).Hash -ne $original) { throw 'Existing output was modified.' }
    Write-Host "$Name passed version, scan, CSV, Unicode and overwrite checks."
}

function Test-Setup {
    $programs = [Environment]::GetFolderPath('Programs')
    $shortcut = Join-Path $programs 'Diskglint.lnk'
    $dest = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs/Diskglint'
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Diskglint'
    foreach ($item in @($dest,$shortcut,$key)) {
        if (Test-Path -LiteralPath $item) { throw "A pre-existing path prevents the installation test. $item" }
    }
    $uninstall = Join-Path $dest 'Uninstall.exe'
    $keep = Join-Path $dest ('independent-' + [guid]::NewGuid() + '.txt')
    $app = Join-Path $dest 'Diskglint.exe'
    Invoke-ReleaseTool $artifacts['setup.exe'] '/S'
    try {
        $record = Get-ItemProperty -LiteralPath $key
        if ($record.InstallLocation -ne $dest -or $record.DisplayVersion -ne $release -or
            -not (Test-Path -LiteralPath $shortcut -PathType Leaf)) { throw 'Installation registration incomplete.' }
        $keep | Set-Content -LiteralPath $keep -NoNewline
        foreach ($name in $contents) {
            if ((Get-FileHash -LiteralPath (Join-Path $dest $name)).Hash -ne
                (Get-FileHash -LiteralPath (Join-Path $portable $name)).Hash) { throw "$name differs between packages." }
        }
        Test-Report $app 'Installed'
        Invoke-ReleaseTool $artifacts['setup.exe'] '/S'
        Write-Host 'Repeat installation completed.'
    } finally {
        if ((Test-Path -LiteralPath $uninstall -PathType Leaf) -and
            (Get-ItemProperty -LiteralPath $key).InstallLocation -eq $dest) {
            Invoke-ReleaseTool $uninstall '/S'
            $until = [datetime]::UtcNow.AddSeconds(15)
            while ((Test-Path -LiteralPath $uninstall) -and [datetime]::UtcNow -lt $until) {
                Start-Sleep -Milliseconds 150
            }
        }
    }
    foreach ($item in @($uninstall,$shortcut,$key,$app)) {
        if (Test-Path -LiteralPath $item) { throw "Uninstall did not remove $item." }
    }
    if ((Get-Content -LiteralPath $keep -Raw) -ne $keep) { throw 'Uninstall damaged an unrelated file.' }
    Remove-Item -LiteralPath $keep
    [IO.Directory]::Delete($dest, $false)
    Write-Host 'Uninstall preserved the independent file and removed the app, shortcut and registration.'
}

$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$leaf = 'Diskglint check é ' + [guid]::NewGuid()
$temp = [IO.Directory]::CreateDirectory((Join-Path $tempRoot $leaf)).FullName
$previous = $env:Path
try {
    $testFolder = Join-Path $temp 'Café archive'
    [void][IO.Directory]::CreateDirectory((Join-Path $testFolder 'Photos'))
    [IO.File]::WriteAllText((Join-Path $testFolder 'Photos/海.jpg'), '123456789')
    [IO.File]::WriteAllText((Join-Path $testFolder 'notes.txt'), '1234')
    [IO.Compression.ZipFile]::ExtractToDirectory($artifacts['portable.zip'], $temp)
    $portable = Join-Path $temp 'Diskglint'
    $contents = @('Diskglint.exe','LICENSE.txt','README.txt','THIRD-PARTY.txt','Rust-Notices.html')
    foreach ($name in $contents) {
        if (-not (Test-Path -LiteralPath (Join-Path $portable $name) -PathType Leaf)) { throw "Missing $name" }
    }
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    Test-Report (Join-Path $portable 'Diskglint.exe') 'Portable'
    if ($Install) { Test-Setup }
} finally {
    $env:Path = $previous
    $folder = Get-Item -LiteralPath $temp -Force
    if ($folder.Parent.FullName -eq $tempRoot -and $folder.Name -eq $leaf -and
        -not ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        Remove-Item -LiteralPath $folder.FullName -Recurse -Force
    }
}
