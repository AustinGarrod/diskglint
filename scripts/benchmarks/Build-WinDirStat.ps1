#Requires -Version 7.2
# Use a clean WinDirStat 2.9.3 source tree. Build only in a new scratch directory.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][string]$Destination,
    [string]$MSBuild = 'MSBuild.exe'
)
$ErrorActionPreference = 'Stop'
$sourceRoot = (Resolve-Path -LiteralPath $Source).Path
$buildTool = (Get-Command $MSBuild -CommandType Application).Source
$dest = [IO.Path]::GetFullPath($Destination, $PWD.Path)
if (Test-Path -LiteralPath $dest) { throw 'Choose a new build directory.' }
if ($dest.StartsWith("$sourceRoot\", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Place the build directory outside the source tree.'
}
$revision = '40d77b693e1e1059aba21412268b3cbaa09cec62'
if (Test-Path -LiteralPath "$sourceRoot/.git") {
    if ((git -C $sourceRoot rev-parse HEAD) -ne $revision) { throw 'Expected WinDirStat 2.9.3.' }
    git -C $sourceRoot diff --quiet HEAD -- windirstat windirstat.sln
    if ($LASTEXITCODE) { throw 'Use an unmodified WinDirStat checkout.' }
}
$null = New-Item -ItemType Directory -Path "$dest/contrib/xxhash"
foreach ($file in 'xxhash.h', 'xxhash.c') {
    Copy-Item -LiteralPath "$sourceRoot/contrib/xxhash/$file" -Destination "$dest/contrib/xxhash"
}
foreach ($item in 'windirstat.sln', 'windirstat') {
    Copy-Item -LiteralPath (Join-Path $sourceRoot $item) -Destination $dest -Recurse
}

# Use the release optimizations without a debug symbol server. Supply version
# metadata explicitly so an enclosing checkout cannot affect the build.
@'
<Project xmlns="http://schemas.microsoft.com/developer/msbuild/2003">
  <ItemDefinitionGroup>
    <ClCompile><DebugInformationFormat>None</DebugInformationFormat></ClCompile>
    <Link><GenerateDebugInformation>false</GenerateDebugInformation></Link>
  </ItemDefinitionGroup>
</Project>
'@ | Set-Content -LiteralPath "$dest/project.targets"

function Build-ComparisonBinary([string]$Name) {
    & $buildTool "$dest/windirstat.sln" /t:Build /p:Configuration=Release /p:Platform=x64 `
        /p:PlatformToolset=v143 /p:Production=1 "/p:GitWorkTreeRootDir=$dest" `
        "/p:GitRevision=$revision" /p:GitDate=2026-10-11 `
        /p:PreferredToolArchitecture=x64 /p:ExternalCompilerOptions=/MP6 /v:minimal /nologo
    if ($LASTEXITCODE) { throw 'WinDirStat build failed.' }
    $binary = Get-Item -LiteralPath "$dest/build/WinDirStat_x64.exe"
    if ($binary.VersionInfo.ProductVersion -ne '2.9.3') { throw 'Expected WinDirStat 2.9.3.' }
    Copy-Item -LiteralPath $binary.FullName -Destination "$dest/$Name.exe"
}

Build-ComparisonBinary 'WinDirStat'

# Record the time in the one-scan /SaveTo process. A new worker starts after
# the first timestamp. Print only after the second timestamp, then save as usual.
function Add-TimingCode([string]$File, [string]$Anchor, [string]$Replacement) {
    $path = Join-Path "$dest/windirstat" $File
    $text = [IO.File]::ReadAllText($path).Replace("`r`n", "`n")
    $anchor = $Anchor.Replace("`r`n", "`n")
    if ($text.Split($anchor, [StringSplitOptions]::None).Count -ne 2) {
        throw "Expected one timing location in $File. Check the source version."
    }
    [IO.File]::WriteAllText($path, $text.Replace($anchor, $Replacement))
}

$start = "bool CWinDirStatModel::StartScan(const std::wstring& pathSpec)`n{"
Add-TimingCode 'WinDirStatModel.cpp' $start @"
std::chrono::steady_clock::time_point comparisonStart;
$start
    comparisonStart = std::chrono::steady_clock::now();
"@
$end = '        Get()->RebuildExtensionData();'
Add-TimingCode 'WinDirStatModel.Actions.cpp' $end @"
$end
        const auto comparisonEnd = std::chrono::steady_clock::now();
        extern std::chrono::steady_clock::time_point comparisonStart;
        std::cerr << "model_us=" << std::chrono::duration_cast<std::chrono::microseconds>(
            comparisonEnd - comparisonStart).count()
            << " workers=" << static_cast<int>(COptions::ScanningThreads) << std::endl;
"@
Build-ComparisonBinary 'WinDirStat-timed'
