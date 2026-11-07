# Exports every slide of one presentation as a PNG through the installed
# PowerPoint (M4-06, docs/presentations.md). Run by src/import/powerpoint.rs with
# its arguments in SELA_PPT_* variables, so no path passes through a command
# line. Each stdout line is one report; the reader stops at `done` or `fail`.
#
# Macros stay off, nothing is shown, and the no-password suffix makes a
# protected file fail instead of opening a password prompt.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$source = $env:SELA_PPT_SOURCE
$out = $env:SELA_PPT_OUT
$width = [int]$env:SELA_PPT_WIDTH
$limit = [int]$env:SELA_PPT_SLIDE_LIMIT

$msoAutomationSecurityForceDisable = 3
$ppAlertsNone = 1
$msoMedia = 16
$msoTrue = -1
$msoFalse = 0

$app = $null
$deck = $null
$others = $false
try {
    $before = @(Get-Process POWERPNT -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    $others = $before.Count -gt 0
    try {
        $app = New-Object -ComObject PowerPoint.Application
    } catch {
        'fail missing'
        exit 3
    }
    $started = @(Get-Process POWERPNT -ErrorAction SilentlyContinue |
        Where-Object { $before -notcontains $_.Id })
    if ($started.Count -eq 1) { "started $($started[0].Id)" }
    $app.AutomationSecurity = $msoAutomationSecurityForceDisable
    $app.DisplayAlerts = $ppAlertsNone
    try {
        $deck = $app.Presentations.Open("${source}::sela-no-password::", $msoTrue, $msoFalse, $msoFalse)
    } catch {
        'fail open'
        exit 4
    }
    $count = $deck.Slides.Count
    $slideWidth = $deck.PageSetup.SlideWidth
    $slideHeight = $deck.PageSetup.SlideHeight
    "deck $count $([int]$slideWidth) $([int]$slideHeight)"
    if ($count -gt $limit) {
        'fail too-many'
        exit 5
    }
    $height = [int][math]::Round($width * $slideHeight / $slideWidth)
    foreach ($slide in $deck.Slides) {
        $index = $slide.SlideIndex
        $hidden = [int]($slide.SlideShowTransition.Hidden -ne $msoFalse)
        $effects = $slide.TimeLine.MainSequence.Count
        $media = 0
        foreach ($shape in $slide.Shapes) {
            if ($shape.Type -eq $msoMedia) { $media++ }
        }
        $file = Join-Path $out ('slide-{0:d4}.png' -f $index)
        $slide.Export($file, 'PNG', $width, $height)
        "slide $index $hidden $effects $media"
    }
    'done'
} catch {
    'fail export'
    exit 6
} finally {
    if ($deck) { try { $deck.Close() } catch { } }
    # A PowerPoint the operator had open stays: it may hold their work.
    if ($app -and -not $others -and $app.Presentations.Count -eq 0) {
        try { $app.Quit() } catch { }
    }
}
