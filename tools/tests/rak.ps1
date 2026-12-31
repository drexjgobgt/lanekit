# The shelf in the Notch with real apps: dragged to the top edge, let go, dragged out again, contents
# compared. -Pair browser | folder | code (Explorer to the shelf to there) | page (words, a link and a
# picture out of a page, all at once, after a restart, a missing file) | calm (when it must not open,
# keys, a maximized window) | chat (Discord: until it offers to take the file, then Esc. Nothing is dropped).
param([string]$Exe, [string]$Out, [string]$Pair = 'browser', [int]$Rounds = 20)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
$from = "$Out\LKTEST-files"; $into = "$Out\LKTEST-in"; $prof = "$Out\profile-$Pair"
foreach ($d in $from, $into) { Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $d | Out-Null }
function Sha($f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower().Substring(0, 16) }
function Made($n) { $f = "$from\LKTEST-$n.txt"; [IO.File]::WriteAllText($f, "$n " + ((1..400 | % { Get-Random }) -join ' ')); $f }
[G]::Listen(); $WinSecs = 200
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"smart_dodge","notifications":false,"show_music":false,"language":"id","color_mode":"dark"}'
if ($Pair -eq 'chat') { Cmd 'quit'; [void]$lk.WaitForExit(4000); $env:LANEKIT_TEST_TITLE = $null; $script:lk = Start-Process $Exe -PassThru -RedirectStandardError "$Out\err.txt"; $null = $lk.Handle; Start-Sleep 4 }
$back = [G]::Back(); $shell = New-Object -ComObject Shell.Application
function Win($m) { (State).windows | ? { $_.title -match $m } | select -First 1 }
function Wait-Win($m) { [void](Until { [bool](Win $m) } 15000); $w = Win $m; if (-not $w) { throw "no window $m" }; [IntPtr][int64]$w.hwnd }
function Put($h, $x, $y, $w, $t) { if ([W]::IsZoomed($h)) { [void][W]::PostMessage($h, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); [void](Until { -not [W]::IsZoomed($h) }); Start-Sleep -Milliseconds 500 }; [void][W]::SetWindowPos($h, [IntPtr]::Zero, $x, $y, $w, $t, 0x14); Start-Sleep -Milliseconds 150 }
function Folder($d) { Start-Process explorer.exe $d; Wait-Win ([IO.Path]::GetFileName($d)) }
function Find-Item($h, $name) { $e = [Windows.Automation.AutomationElement]::FromHandle($h); for ($n = 0; $n -lt 24; $n++) { $all = try { $e.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) } catch {}; $i = $all | ? { $_.Current.Name -like "$name*" -and $_.Current.BoundingRectangle.Width -gt 5 -and $_.Current.ControlType.ProgrammaticName -notmatch 'Window|Pane|Document|Edit|TitleBar' } | select -Last 1; if ($i) { $r = $i.Current.BoundingRectangle; return [int]($r.X + [Math]::Min(40, $r.Width / 2)), [int]($r.Y + $r.Height / 2) }; Start-Sleep -Milliseconds 200 }; Shot 'stuck'; throw "no $name" }
function Shot($n) { [W]::Screen(0, 0, 1920, 1080, "$Out\$n.png") }
$now = 700, 60
function Go($x, $y, $ms = 160) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("p:$($script:now[0]),$($script:now[1]),$x,$y,$ms"); [G]::Act("m:$x,$y"); $script:now = $x, $y }
function Let { [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Press { [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60 }
function Named($h) { $s = New-Object Text.StringBuilder 200; [void][W]::GetWindowText($h, $s, 200); "$s" }
# take hold of something in a window
function Grab($h, $p) { Focus $h; if (-not (Until { (Fg) -eq $h } 1500)) { throw 'the source does not come to the front' }; Go $p[0] $p[1]; Start-Sleep -Milliseconds 80
  if (-not (Until { [G]::Root($p[0], $p[1]) -eq $h } 1200)) { Shot 'stuck'; throw "something else lies under the pointer: $(Named ([G]::Root($p[0], $p[1])))" }
  Press; Go ($p[0] + 14) ($p[1] + 10) 80; Go ($p[0] + 40) ($p[1] + 24) 80 }
function Things { @((State).notch.shelf.things) }
$times = @()
# up to the edge, onto the shelf, let go. Empty when it has $n more things than before
function Park($n = 1) {
  $t0 = @(Things).Count; $t = [Diagnostics.Stopwatch]::StartNew(); Go 960 20 220
  if (-not (Until { (State).notch.rack } 1500)) { Shot 'stuck'; Go 1880 1000; Let; return "the shelf does not open, carry $((State).dock.carry)" }
  Go 960 60 60; if (-not (Until { (State).notch.shelf.over } 1200)) { Shot 'stuck'; Let; return 'it does not see what comes' }
  $script:times += $t.ElapsedMilliseconds; Start-Sleep -Milliseconds 120; Let
  if (Until { @(Things).Count -eq $t0 + $n } 2500) { '' } else { Shot 'stuck'; "it holds $(@(Things).Count) instead of $($t0 + $n)" } }
# opened with its key, whatever it was before
function Open { [void](Until { -not (State).notch.rack } 700); if (-not (State).notch.rack) { Cmd 'shelf'; [void](Until { (State).notch.rack }) } }
# take hold of a tile, or of all of them, and carry it there
function Out($spot, $x, $y, $drop = $true) {
  if (-not (Until { [bool](State).notch.shelf.spots.$spot } 1500)) { Shot 'stuck'; return "no $spot" }
  Start-Sleep -Milliseconds 350; $r = (State).notch.shelf.spots.$spot; $p = [int](($r[0] + $r[2]) / 2), [int]($r[1] * 0.6 + $r[3] * 0.4)
  Go $p[0] $p[1] 140; if (-not (Until { (Named ([G]::Root($p[0], $p[1]))) -eq 'LaneKit Notch' } 600)) { Shot 'stuck'; return "over the tile lies $(Named ([G]::Root($p[0], $p[1])))" }
  Start-Sleep -Milliseconds 60; Press; Go ($p[0] + 10) ($p[1] + 12) 70; Go ($p[0] + 24) ($p[1] + 40) 70; if (-not (Until { (State).notch.shelf.ours } 1500)) { Shot 'stuck'; Let; return 'nothing is carried' }
  Go $x $y 260; Start-Sleep -Milliseconds 200; if ($drop) { Let; [void](Until { -not (State).notch.shelf.ours } 3000) }; '' }
function Chrome { Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' -ArgumentList "--user-data-dir=`"$prof`"", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--force-renderer-accessibility', '--new-window', ('"file:///' + ("$PSScriptRoot\rak.html" -replace '\\', '/') + '"'); Wait-Win 'LKTEST page' }
$good = 0; $why = @()
try {
  if ($Pair -ne 'page') { $file = Made 1; $src = Folder $from; Put $src 60 330 760 620 }
  if ($Pair -in 'browser', 'page', 'calm') { $dst = Chrome; Put $dst 860 330 1000 700; $spot = 1500, 800 }
  if ($Pair -eq 'folder' -or $Pair -eq 'page') { $in = Folder $into; Put $in $(if ($Pair -eq 'page') { 60 } else { 900 }) 330 760 620; if ($Pair -eq 'folder') { $dst = $in; $spot = 1400, 800 } }
  if ($Pair -eq 'code') {
    Start-Process "$env:LOCALAPPDATA\Programs\Microsoft VS Code\Code.exe" -ArgumentList "--user-data-dir `"$prof`"", "--extensions-dir `"$prof\ext`"", '--disable-extensions', '--disable-workspace-trust', '--skip-welcome', '--skip-release-notes', '-n', "`"$into`""
    $dst = Wait-Win 'LKTEST-in'; Put $dst 860 330 1040 700; $spot = 1500, 700; Start-Sleep 4 }
  Start-Sleep -Milliseconds 1000
  if ($Pair -in 'browser', 'folder', 'code') {
    for ($i = 1; $i -le $Rounds; $i++) {
      if ($i -gt 1) { Remove-Item $file; $file = Made $i; Start-Sleep -Milliseconds 500 }; $sum = Sha $file
      Grab $src (Find-Item $src "LKTEST-$i"); $w = Park; if ($i -eq 1) { Start-Sleep -Milliseconds 300; Shot "$Pair-in" }
      if (-not $w) { $w = Out 'tile0' $spot[0] $spot[1] }
      $ok = -not $w -and $(switch ($Pair) {
        'browser' { Until { [bool](Win "LKTEST got \d+ files 1 $sum") } 3500 }
        'folder' { Until { (Test-Path "$into\LKTEST-$i.txt") -and (Sha "$into\LKTEST-$i.txt") -eq $sum } 4000 }
        'code' { Until { [bool](Win "LKTEST-$i\.txt") } 4000 } })
      $left = @(Things).Count; if ($ok -and $left -eq 0 -and (Test-Path $file) -and (Sha $file) -eq $sum) { $good++ } else { $why += "$i $w left $left $((Win 'LKTEST got|LKTEST-in').title)"; Go 1880 1000; if ($left) { $why; throw 'the shelf is not empty' } }
    }
    Check "Explorer to the shelf to $Pair, contents compared, the original stays, the shelf is empty again" ($good -eq $Rounds) "$good of $Rounds, open after $([int]($times | measure -Average).Average) ms with the way there, worst $([int]($times | measure -Maximum).Maximum) $($why -join '; ')"
  }
  if ($Pair -eq 'page') {
    $f = Made 'passing'; $src = $dst
    Grab $src (Find-Item $src 'LKTEST words'); $w = Park; $t = Things; Check 'words out of a page' (-not $w -and $t[0].what.Text -eq 'LKTEST words to carry') "$w $($t[0].what | ConvertTo-Json -Compress)"
    Grab $src (Find-Item $src 'LKTEST link'); $w = Park; $t = Things; Check 'a link' (-not $w -and $t[0].what.Link.url -eq 'https://example.com/lktest?a=1') "$w $($t[0].what | ConvertTo-Json -Compress)"
    Grab $src (Find-Item $src 'LKTEST picture'); $w = Park; $t = Things; $pic = $t[0].what.File; Check 'a picture becomes a file on the shelf' (-not $w -and $pic -and (Test-Path $pic) -and (Get-Item $pic).Length -gt 200) "$w $pic"
    $size = try { $b = [Drawing.Image]::FromFile($pic); "$($b.Width)x$($b.Height)"; $b.Dispose() } catch { "$_" }; Check 'and it opens as the picture it was' ($size -eq '400x280') $size
    Start-Sleep -Milliseconds 500; Shot 'page-three'
    $ids = (Things).id -join ','; Cmd 'quit'; [void]$lk.WaitForExit(4000); $script:lk = Start-Process $Exe -PassThru -RedirectStandardError "$Out\err.txt"; $null = $lk.Handle; [void](Until { (State).windows.Count -ge 4 } 8000); Check 'after a restart the same things are there' (((Things).id -join ',') -eq $ids -and $ids) "$ids"
    Start-Sleep 1; Focus $dst; Open; $w = Out 'tile2' $spot[0] $spot[1]; $ok = Until { [bool](Win 'LKTEST got \d+ text LKTEST words to carry') } 2500; Check 'words into a page' (-not $w -and $ok) "$w $((Win 'LKTEST').title) left $(@(Things).Count)"
    Open; $w = Out 'tile1' $spot[0] $spot[1]; $ok = Until { [bool](Win 'LKTEST got \d+ link https://example.com/lktest\?a=1') } 2500; Check 'a link into a page' (-not $w -and $ok) "$w $((Win 'LKTEST').title) left $(@(Things).Count)"
    # words alone into a folder become a file there; then all at once: a picture and words
    Focus $src; [void](Until { -not (State).notch.rack } 1500); Grab $src (Find-Item $src 'LKTEST words'); $w = Park; Focus $in; Open; $w = "$w$(Out 'tile0' 400 700)"; $f1 = "$into\LKTEST words to carry.txt"; $ok = Until { Test-Path $f1 } 2500; Check 'words into a folder' ($ok -and (Get-Content $f1 -Raw) -eq 'LKTEST words to carry') "$w $((Get-ChildItem $into).Name -join ', ')"; Get-ChildItem $into | Remove-Item
    Focus $src; [void](Until { -not (State).notch.rack } 1500); Grab $src (Find-Item $src 'LKTEST words'); $w = Park; $n = @(Things).Count; Focus $in; Open; $w = "$w$(Out 'all' 400 700)"; $ok = Until { @(Get-ChildItem $into).Count -eq $n } 4000; $l = (Get-ChildItem $into).Name -join ', '; Check 'all at once into a folder' (-not $w -and $ok -and $n -eq 2) "$w $n things: $l, left $(@(Things).Count)"
    $q = Get-ChildItem $into -Filter *.png | select -First 1; Check 'the picture is the same' ($q -and (Test-Path $pic) -and (Sha $q.FullName) -eq (Sha $pic))
    # a file that is taken away
    $src = Folder $from; Put $src 60 330 760 620; Grab $src (Find-Item $src 'LKTEST-passing'); $w = Park; Remove-Item $f; Go 1880 1000 200; [void](Until { -not (State).notch.rack } 3000); Open; $ok = Until { (Things)[0].missing } 2500; Start-Sleep -Milliseconds 300; Shot 'page-missing'; Check 'a file that is gone says so' (-not $w -and $ok) $w
  }
  if ($Pair -eq 'calm') {
    $rack = { (State).notch.rack }
    # a window moved by its title along the top edge
    Focus $dst; $r = (Win 'LKTEST page').frame; Go ($r[0] + 600) ($r[1] + 14); Press; Go 960 12 260; Start-Sleep -Milliseconds 500; $a = & $rack; Go 900 200 200; Let; Start-Sleep -Milliseconds 300; Check 'moving a window along the top edge does not open it' (-not $a); if ([W]::IsZoomed($dst)) { Shot 'zoomed' }; Put $dst 860 330 1000 700
    # words marked with the pointer from below to the edge
    Focus $dst; Go 1500 900; Press; Go 960 12 260; Start-Sleep -Milliseconds 500; $a = & $rack; Go 1500 900 160; Let; Check 'marking words up to the edge does not open it' (-not $a)
    # passing by lower down, then given up
    Grab $src (Find-Item $src 'LKTEST-1'); Go 960 110 200; Start-Sleep -Milliseconds 400; $a = & $rack; Go 960 14 120; $b = Until $rack 900; Shot 'calm-open'; Go 300 700 240; $c = Until { -not (& $rack) } 1500; Raw @([byte]0x1B); Start-Sleep -Milliseconds 100; Let; Check 'it waits for the edge, opens there, and goes when the file goes elsewhere' (-not $a -and $b -and $c) "$a $b $c"; Check 'and holds nothing' (@(Things).Count -eq 0)
    # over a maximized window
    [void][W]::PostMessage($src, 0x112, [IntPtr]0xF030, [IntPtr]::Zero); [void](Until { [W]::IsZoomed($src) }); Start-Sleep -Milliseconds 700; $hid = -not (State).notch.show; Grab $src (Find-Item $src 'LKTEST-1'); $w = Park; Shot 'calm-max'; Check 'over a maximized window' ($hid -and -not $w) "hidden before $hid $w"; Go 1000 800; Put $src 60 330 760 620
    [void](Until { -not (& $rack) } 3000)
    # keys only
    Focus $dst; $f0 = Fg; Raw @([byte]0xA4, [byte]0xA0, [byte]0x52); $o = Until $rack 1200; Start-Sleep -Milliseconds 350; [Windows.Forms.Clipboard]::Clear(); if ((Named (Fg)) -eq 'LaneKit Notch') { Raw @([byte]0x0D) }; Start-Sleep -Milliseconds 400; $clip = [Windows.Forms.Clipboard]::GetFileDropList(); Shot 'calm-keys'; Check 'opened and copied with keys' ($o -and $clip.Count -eq 1 -and $clip[0] -eq $file) "open $o clip $($clip -join ',') front $(Named (Fg))"
    if (-not (& $rack)) { Raw @([byte]0xA4, [byte]0xA0, [byte]0x52); [void](Until $rack 1200); Start-Sleep -Milliseconds 350 }
    if ((Named (Fg)) -eq 'LaneKit Notch') { Raw @([byte]0x2E) }; $gone = Until { @(Things).Count -eq 0 } 1200; if ((Named (Fg)) -eq 'LaneKit Notch') { Raw @([byte]0xA2, [byte]0x5A) }; $again = Until { @(Things).Count -eq 1 } 1200; Check 'Delete takes it off, Ctrl Z brings it back' ($gone -and $again) "$gone $again"
    if ((Named (Fg)) -eq 'LaneKit Notch') { Raw @([byte]0x1B) }; $shut = Until { -not (& $rack) } 1200; $home1 = Until { (Fg) -eq $f0 } 1500; Check 'Esc closes it and the window from before has the keys' ($shut -and $home1) "$shut $home1"
    # dragged out over another app that has the keyboard, then given up
    Focus $dst; Open; $w = Out 'tile0' 1500 800 $false; $f0 = Fg; Raw @([byte]0x1B); $end = Until { -not (State).notch.shelf.ours } 1500; Let; Start-Sleep -Milliseconds 400; Check 'Esc gives up a drag out of the shelf, it stays there' (-not $w -and $end -and @(Things).Count -eq 1 -and (Win 'LKTEST page')) "$w $end"
    Check 'the original is untouched' (Test-Path $file)
  }
  if ($Pair -eq 'chat') {
    $dst = [IntPtr][int64]((State).windows | ? { $_.title -like '*Discord' } | select -First 1).hwnd; if ($dst -eq [IntPtr]::Zero) { throw 'SKIP no Discord window' }
    function Look { $b = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $v = for ($x = 780; $x -lt 1140; $x += 20) { for ($y = 440; $y -lt 640; $y += 20) { $c = $b.GetPixel($x, $y); $c.R + $c.G + $c.B } }; $b.Dispose(); $v }
    function Far($a, $b) { $n = 0; for ($j = 0; $j -lt $a.Count; $j++) { if ([Math]::Abs($a[$j] - $b[$j]) -gt 12) { $n++ } }; $n / $a.Count }
    Grab $src (Find-Item $src 'LKTEST-1'); $w = Park; Focus $dst; Start-Sleep -Milliseconds 1200; $plain = Look
    for ($i = 1; $i -le $Rounds -and -not $w; $i++) {
      Open; $q = Out 'tile0' 960 620 $false; $seen = -not $q -and (Until { (Far (Look) $plain) -gt 0.3 } 1500); if ($i -eq 1) { Shot 'chat-offer' }
      Raw @([byte]0x1B); $end = Until { -not (State).notch.shelf.ours } 1500; if (-not $end) { Go 960 20 200 }; Let; if (-not $end) { throw 'Esc did not end it' }; Start-Sleep -Milliseconds 300; if ($seen -and @(Things).Count -eq 1) { $good++ } else { $why += "$i $q things $(@(Things).Count)" }
    }
    Check 'the shelf to Discord: it offers to take the file, and Esc leaves it on the shelf' ($good -eq $Rounds) "$good of $Rounds $w $($why -join '; ')"
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  Let; [G]::Drop($back); foreach ($w in @($shell.Windows())) { try { if ($w.LocationURL -match 'LKTEST-(files|in)') { $w.Quit() } } catch {} }
  Get-CimInstance Win32_Process -Filter "Name='chrome.exe' or Name='Code.exe'" | ? { $_.CommandLine -like "*$prof*" } | % { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Finish
}
