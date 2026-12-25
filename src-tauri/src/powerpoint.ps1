# Embedded, fixed STA COM worker. Input is JSON data, never executable code.
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$app = $null
$decks = @{}
$show = $null
$showId = $null
$showDeckId = $null
$lastSlideIndex = 0
# RPC_E_CALL_REJECTED / RPC_E_SERVERCALL_RETRYLATER: Office is temporarily busy.
function Test-ComBusy($err) {
    $ex = $err.Exception
    while ($null -ne $ex) {
        if ($ex.HResult -eq -2147418111 -or $ex.HResult -eq -2147417846) { return $true }
        if ($ex.Message -match '0x80010001|0x8001010A|RPC_E_CALL_REJECTED|RPC_E_SERVERCALL_RETRYLATER') { return $true }
        $ex = $ex.InnerException
    }
    return $false
}
# Retry the individual rejected COM call, never the whole request (Run/Next
# must not be replayed if a later state read fails).
function Invoke-Com([scriptblock]$call, [int]$attempts = 8) {
    for ($i = 0; $i -lt $attempts; $i++) {
        try { return (& $call) }
        catch {
            if (!(Test-ComBusy $_) -or $i -ge ($attempts - 1)) { throw }
            Start-Sleep -Milliseconds ([Math]::Min(450, 100 + 70 * $i))
        }
    }
}
function Close-Deck($id) {
    if ($id -and $script:decks.ContainsKey($id)) {
        $old = $script:decks[$id]
        try {
            Invoke-Com { $old.Saved = -1 }
            Invoke-Com { $old.Close() }
        } catch { if (Test-ComBusy $_) { throw } }
        $script:decks.Remove($id)
    }
}
function Stop-Show {
    $oldId = $script:showDeckId
    if ($null -ne $script:show) {
        try { Invoke-Com { $script:show.View.Exit() } } catch { if (Test-ComBusy $_) { throw } }
    }
    $script:show = $null
    $script:showId = $null
    $script:showDeckId = $null
    $script:lastSlideIndex = 0
    # Close only the dedicated slideshow copy, even if Run failed.
    Close-Deck $oldId
}
function Get-Deck($id, $path) {
    if ($script:decks.ContainsKey($id)) {
        try { $count = [int](Invoke-Com { $script:decks[$id].Slides.Count }) }
        catch { if (Test-ComBusy $_) { throw }; $count = 0 }
        if ($count -lt 1 -and $id -ne $script:showDeckId) { Close-Deck $id }
    }
    if (!$script:decks.ContainsKey($id)) {
        if ($null -eq $script:app) {
            $script:app = Invoke-Com { New-Object -ComObject PowerPoint.Application }
        }
        if ($script:decks.Count -ge 8) {
            $old = @($script:decks.Keys | Where-Object { $_ -ne $script:showDeckId })[0]
            if ($old) { Close-Deck $old }
        }
        $security = Invoke-Com { $script:app.AutomationSecurity }
        try {
            # Disable macros, preserve Protected View and never edit source files.
            Invoke-Com { $script:app.AutomationSecurity = 3 }
            # ReadOnly, Untitled (a separate copy), WithWindow=false.
            $p = Invoke-Com { $script:app.Presentations.Open($path, -1, -1, 0) }
            $script:decks[$id] = $p
        } finally { Invoke-Com { $script:app.AutomationSecurity = $security } }
    }
    return $script:decks[$id]
}
function Show-State {
    if ($null -eq $script:show) { return @{ active = $false; index = 0; id = '' } }
    try {
        $script:lastSlideIndex = [int](Invoke-Com { $script:show.View.Slide.SlideIndex } 3)
        return @{ active = $true; id = $script:showId; index = $script:lastSlideIndex }
    } catch {
        if (Test-ComBusy $_) { throw }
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
                    @{ count = [int](Invoke-Com { $p.Slides.Count }) }
                }
                'slide' {
                    $p = Get-Deck $q.id $q.path
                    $slideIndex = [int]$q.index
                    $slideCount = [int](Invoke-Com { $p.Slides.Count })
                    if ($slideIndex -lt 1 -or $slideIndex -gt $slideCount) {
                        # Reopen a stale COM copy once, never interrupt our active show.
                        # Preview IDs never refer to the dedicated slideshow copy.
                        Close-Deck $q.id
                        $p = Get-Deck $q.id $q.path
                        $slideCount = [int](Invoke-Com { $p.Slides.Count })
                    }
                    if ($slideIndex -lt 1 -or $slideIndex -gt $slideCount) { throw "Slide $slideIndex / $slideCount khong hop le." }
                    $slide = Invoke-Com { $p.Slides.Item($slideIndex) }
                    $file = [IO.Path]::Combine([IO.Path]::GetTempPath(), 'HuniaCast-' + [Guid]::NewGuid().ToString('N') + '.png')
                    try {
                        $w = [int]$q.width
                        $ratio = (Invoke-Com { $p.PageSetup.SlideHeight }) / (Invoke-Com { $p.PageSetup.SlideWidth })
                        $h = [int][Math]::Max(1,[Math]::Round($w * $ratio))
                        if ($h -gt $w) { $w = [int][Math]::Max(1,[Math]::Round($w / $ratio)); $h = [int]$q.width }
                        Invoke-Com { $slide.Export($file, 'PNG', $w, $h) }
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
                    $settings = Invoke-Com { $p.SlideShowSettings }
                    $deckName = [string](Invoke-Com { $p.Name })
                    # ppShowTypeSpeaker (1): Office creates a real fullscreen Slide Show
                    # instead of the windowed Office frame (ppShowTypeWindow = 2).
                    Invoke-Com { $settings.ShowType = 1 }
                    Invoke-Com { $settings.RangeType = 1 }
                    Invoke-Com { $settings.ShowPresenterView = 0 }
                    Invoke-Com { $settings.ShowWithAnimation = -1 }
                    Invoke-Com { $settings.ShowWithNarration = -1 }
                    $script:show = Invoke-Com { $settings.Run() }
                    $script:showId = $q.id
                    # Slide Show starts on slide 1; avoid an unnecessary GoTo/Activate
                    # during the Office startup transition when starting at slide 1.
                    $script:lastSlideIndex = 1
                    if ([int]$q.index -ne 1) {
                        Invoke-Com { $script:show.View.GotoSlide([int]$q.index) }
                        $script:lastSlideIndex = [int]$q.index
                    }
                    # Some Office versions expose an HWND; Rust independently validates it.
                    $hwnd = 0
                    try { $hwnd = [long](Invoke-Com { $script:show.HWND } 3) } catch {}
                    $fullscreen = $false
                    try { $fullscreen = ([int](Invoke-Com { $script:show.IsFullScreen } 3) -eq -1) } catch {}
                    @{ hwnd = $hwnd; index = $script:lastSlideIndex; name = $deckName; fullscreen = $fullscreen }
                }
                'state' { Show-State }
                'navigate' {
                    if ($null -eq $script:show -or $script:showId -ne $q.id) { throw 'Slide show is not active.' }
                    switch ($q.action) {
                        'next' { Invoke-Com { $script:show.View.Next() } }
                        'previous' { Invoke-Com { $script:show.View.Previous() } }
                        'goto' { Invoke-Com { $script:show.View.GotoSlide([int]$q.index) } }
                        default { throw 'Invalid slide action.' }
                    }
                    # Navigation was accepted. Never repeat it just because reading
                    # the new index is busy during an animation or transition.
                    try { Show-State } catch {
                        if (!(Test-ComBusy $_)) { throw }
                        @{ active = $true; id = $script:showId; index = $script:lastSlideIndex }
                    }
                }
                'stop' { Stop-Show; @{ stopped = $true } }
                default { throw 'Invalid operation.' }
            }
            [Console]::WriteLine((@{ ok = $true; data = $result } | ConvertTo-Json -Depth 6 -Compress))
        } catch {
            [Console]::WriteLine((@{ ok = $false; busy = (Test-ComBusy $_); error = [string]$_.Exception.Message } | ConvertTo-Json -Compress))
        }
    }
} finally {
    try { Stop-Show } catch {}
    foreach ($p in $decks.Values) { try { Invoke-Com { $p.Saved = -1 }; Invoke-Com { $p.Close() } } catch {} }
    # Never Quit the shared PowerPoint COM application.
}
