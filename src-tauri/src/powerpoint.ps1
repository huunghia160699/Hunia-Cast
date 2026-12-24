# Embedded, fixed STA COM worker. Input is JSON data, never executable code.
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$app = $null
$decks = @{}
$show = $null
$showId = $null
$showDeckId = $null
function Close-Deck($id) {
    if ($id -and $script:decks.ContainsKey($id)) {
        $old = $script:decks[$id]
        $script:decks.Remove($id)
        try { $old.Saved = -1; $old.Close() } catch {}
    }
}
function Stop-Show {
    $oldId = $script:showDeckId
    if ($null -ne $script:show) {
        try { $script:show.View.Exit() } catch {}
    }
    $script:show = $null
    $script:showId = $null
    $script:showDeckId = $null
    # Close only the dedicated slideshow copy, even if Run failed.
    Close-Deck $oldId
}
function Get-Deck($id, $path) {
    if ($script:decks.ContainsKey($id)) {
        try { $count = [int]$script:decks[$id].Slides.Count }
        catch { $count = 0 }
        if ($count -lt 1 -and $id -ne $script:showDeckId) { Close-Deck $id }
    }
    if (!$script:decks.ContainsKey($id)) {
        if ($null -eq $script:app) {
            $script:app = New-Object -ComObject PowerPoint.Application
        }
        if ($script:decks.Count -ge 8) {
            $old = @($script:decks.Keys | Where-Object { $_ -ne $script:showDeckId })[0]
            if ($old) { Close-Deck $old }
        }
        $security = $script:app.AutomationSecurity
        try {
            # Disable macros, preserve Protected View and never edit source files.
            $script:app.AutomationSecurity = 3
            # ReadOnly, Untitled (a separate copy), WithWindow=false.
            $p = $script:app.Presentations.Open($path, -1, -1, 0)
            $script:decks[$id] = $p
        } finally { $script:app.AutomationSecurity = $security }
    }
    return $script:decks[$id]
}
function Show-State {
    if ($null -eq $script:show) { return @{ active = $false; index = 0; id = '' } }
    try {
        return @{ active = $true; id = $script:showId; index = [int]$script:show.View.Slide.SlideIndex }
    } catch {
        Stop-Show
        return @{ active = $false; index = 0; id = '' }
    }
}
try {
    while ($null -ne ($line = [Console]::ReadLine())) {
        try {
            $q = ConvertFrom-Json -InputObject $line
            $result = switch ($q.op) {
                'info' {
                    $p = Get-Deck $q.id $q.path
                    @{ count = [int]$p.Slides.Count }
                }
                'slide' {
                    $p = Get-Deck $q.id $q.path
                    $slideIndex = [int]$q.index
                    $slideCount = [int]$p.Slides.Count
                    if ($slideIndex -lt 1 -or $slideIndex -gt $slideCount) {
                        # Reopen a stale COM copy once, never interrupt our active show.
                        # Preview IDs never refer to the dedicated slideshow copy.
                        Close-Deck $q.id
                        $p = Get-Deck $q.id $q.path
                        $slideCount = [int]$p.Slides.Count
                    }
                    if ($slideIndex -lt 1 -or $slideIndex -gt $slideCount) { throw "Slide $slideIndex / $slideCount khong hop le." }
                    $slide = $p.Slides.Item($slideIndex)
                    $file = [IO.Path]::Combine([IO.Path]::GetTempPath(), 'HuniaCast-' + [Guid]::NewGuid().ToString('N') + '.png')
                    try {
                        $w = [int]$q.width
                        $ratio = $p.PageSetup.SlideHeight / $p.PageSetup.SlideWidth
                        $h = [int][Math]::Max(1,[Math]::Round($w * $ratio))
                        if ($h -gt $w) { $w = [int][Math]::Max(1,[Math]::Round($w / $ratio)); $h = [int]$q.width }
                        $slide.Export($file, 'PNG', $w, $h)
                        $img = [Convert]::ToBase64String([IO.File]::ReadAllBytes($file))
                        $note = ''
                        if ($q.width -gt 400) {
                            try { $note = [string]$slide.NotesPage.Shapes.Placeholders.Item(2).TextFrame.TextRange.Text } catch {}
                        }
                        @{ url = 'data:image/png;base64,' + $img; note = $note }
                    } finally { if ([IO.File]::Exists($file)) { [IO.File]::Delete($file) } }
                }
                'start' {
                    Stop-Show
                    # Never export previews from the live slideshow presentation.
                    # A separate read-only untitled copy isolates Office rendering and navigation.
                    $script:showDeckId = 'show:' + [Guid]::NewGuid().ToString('N')
                    $p = Get-Deck $script:showDeckId $q.path
                    $settings = $p.SlideShowSettings
                    $settings.ShowType = 2
                    $settings.RangeType = 1
                    $settings.ShowPresenterView = 0
                    $settings.ShowScrollbar = 0
                    $settings.ShowWithAnimation = -1
                    $settings.ShowWithNarration = -1
                    $script:show = $settings.Run()
                    $script:showId = $q.id
                    $script:show.View.GotoSlide([int]$q.index)
                    try { $script:show.Activate() } catch {}
                    # Some Office versions expose an HWND; Rust independently validates it.
                    $hwnd = 0
                    try { $hwnd = [long]$script:show.HWND } catch {}
                    @{ hwnd = $hwnd; index = [int]$script:show.View.Slide.SlideIndex; name = [string]$p.Name }
                }
                'state' { Show-State }
                'navigate' {
                    if ($null -eq $script:show -or $script:showId -ne $q.id) { throw 'Slide show is not active.' }
                    switch ($q.action) {
                        'next' { $script:show.View.Next() }
                        'previous' { $script:show.View.Previous() }
                        'goto' { $script:show.View.GotoSlide([int]$q.index) }
                        default { throw 'Invalid slide action.' }
                    }
                    Show-State
                }
                'stop' { Stop-Show; @{ stopped = $true } }
                default { throw 'Invalid operation.' }
            }
            [Console]::WriteLine((@{ ok = $true; data = $result } | ConvertTo-Json -Depth 6 -Compress))
        } catch {
            [Console]::WriteLine((@{ ok = $false; error = [string]$_.Exception.Message } | ConvertTo-Json -Compress))
        }
    }
} finally {
    Stop-Show
    foreach ($p in $decks.Values) { try { $p.Saved = -1; $p.Close() } catch {} }
    # Never Quit the shared PowerPoint COM application.
}
