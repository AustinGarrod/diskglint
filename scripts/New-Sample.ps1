# Create a real, disposable directory for screenshots. Large files are sparse.
[CmdletBinding()]
param([string]$Path = (Join-Path $PSScriptRoot '..\.local\Studio'))
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Run in PowerShell 7 on Windows with NTFS.' }
if (Test-Path -LiteralPath $Path) { throw "Choose a new location. $Path already exists." }
$root = [IO.Directory]::CreateDirectory($Path).FullName
function New-SampleFile([string]$Relative, [double]$Megabytes) {
    $item = Join-Path $root $Relative
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item))
    $file = [IO.File]::Open($item, 'CreateNew', 'Write', 'ReadWrite')
    try {
        if ($Megabytes -gt 1) {
            fsutil sparse setflag $item | Out-Null
            if ($LASTEXITCODE) { throw "Cannot create a sparse file at $item" }
        }
        $file.SetLength([long]($Megabytes * 1000000))
    } finally { $file.Dispose() }
}
$collections = @(
    @('Films', 'mp4', 'North Shore|After the rain|Winter light|Wide open|Field notes|Aerials|City limits|Island ferry|Sunday morning|Dusk|Highline|Lookout', 12640, 0.73),
    @('Films\Outtakes', 'mov', 'Lake|Dawn|Forest|Ridge|Bay|Horizon|Snow|Rain', 920, 0.83),
    @('Photography', 'psd', 'Coast panorama|Seasons|Pines|Mist|Market|City|Park|Basin|Golden hour', 5140, 0.71),
    @('Photography\Camera roll', 'dng', 'Beach|Forest|Camp|Friends|Cottage|Mountains|Moose|Headlands|Pier', 1480, 0.9),
    @('Archives', 'zip', 'Studio backup|Client handoff|Design library|Portfolio|Textures|Invoices|Fonts|Reference|Brand kit', 9420, 0.55),
    @('Audio', 'wav', 'Session 04|Interview masters|Live recording|Ambience|Room tone|Field recording|Dialogue|Voiceover|Overdubs|Scratch', 2890, 0.82),
    @('Audio\Music', 'flac', 'Side A|Side B|Concert|EP|Singles|Samples', 820, 0.79),
    @('Applications', 'exe', 'Video editor|Illustration suite|Launcher|Capture|Synthesizer|Timeline', 3970, 0.66),
    @('Documents', 'pdf', 'Print catalogue|Research|Mood board|Proposals|Reports|Manual|Season guide|Workshop|Moodbook', 2630, 0.72),
    @('Projects', 'fig', 'Prototype|Components|Icons|Marketing|Diagrams|Landing page|Wireframes', 1750, 0.64),
    @('Downloads', 'iso', 'Recovery|Tools|Installation', 1480, 0.70),
    @('Development', 'rs', 'Example|Scanner|Library|Bindings|System', 700, 0.67),
    @('Backups', 'bak', 'Daily|Weekly|Settings', 447, 0.6),
    @('Notes', 'txt', 'Ideas|Journal|Draft', 130, 0.56)
)
foreach ($group in $collections) {
    $folder, $ext, $names, $size, $rate = $group
    foreach ($name in $names.Split('|')) {
        New-SampleFile "$folder\$name.$ext" $size
        $size = $size * $rate
    }
}
$random = [Random]::new(2014)
foreach ($group in $collections) {
    $folder = $group[0]
    $count = $random.Next(25, 550)
    for ($i = 0; $i -lt $count; $i++) {
        $ext = @('json','jpg','txt','log')[$random.Next(0,4)]
        New-SampleFile "$folder\Metadata\item-$i.$ext" ($random.Next(1,8200)/1000000)
    }
}
Write-Output $root
