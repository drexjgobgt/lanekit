# Files carried from one app to another over the Dock, with real apps: held on the icon until the window
# comes, let go inside it. -Pair browser | code | back (from the browser into a folder) | edge (Esc, a
# minimised window) | chat (Discord: until it offers to take the file, then Esc; the last one is dropped and its
# attachment taken off again. Nothing is ever sent). Chrome and VS Code run with a profile of their own. About 3 s a round.
param([string]$Exe, [string]$Out, [string]$Pair = 'browser', [int]$Rounds = 20)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
$from = "$Out\LKTEST-files"; $into = "$Out\LKTEST-in"; $prof = "$Out\profile-$Pair"
foreach ($d in $from, $into) { Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $d | Out-Null }
$file = "$from\LKTEST-$(Get-Random -Maximum 99999).txt"; [IO.File]::WriteAllText($file, ('isi ' + ((1..400 | % { Get-Random }) -join ' ')))
function Sha($f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower().Substring(0, 16) }
$sum = Sha $file
[G]::Listen(); $WinSecs = 170
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":false,"show_music":false,"language":"id","color_mode":"dark"}'
$back = [G]::Back(); $procs = @(); if ($Pair -eq 'chat') { Cmd 'quit'; [void]$lk.WaitForExit(4000); $env:LANEKIT_TEST_TITLE = $null; $script:lk = Start-Process $Exe -PassThru -RedirectStandardError "$Out\err.txt"; $null = $lk.Handle; Start-Sleep 4 }; $shell = New-Object -ComObject Shell.Application
function Win($m) { (State).windows | ? { $_.title -match $m } | select -First 1 }
function Wait-Win($m) { [void](Until { [bool](Win $m) } 15000); $w = Win $m; if (-not $w) { throw "no window $m" }; [IntPtr][int64]$w.hwnd }
function Put($h, $x, $y, $w, $t) { if ([W]::IsZoomed($h)) { [void][W]::PostMessage($h, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); [void](Until { -not [W]::IsZoomed($h) }); Start-Sleep -Milliseconds 500 }; [void][W]::SetWindowPos($h, [IntPtr]::Zero, $x, $y, $w, $t, 0x14); Start-Sleep -Milliseconds 150 }
function Folder($d) { Start-Process explorer.exe $d; Wait-Win ([IO.Path]::GetFileName($d)) }
function Where-Item($h, $name) { for ($n = 0; $n -lt 20; $n++) { try { return Find-Item $h $name } catch { Start-Sleep -Milliseconds 200 } }; [W]::Screen(0, 0, 1920, 1080, "$Out\stuck.png"); Find-Item $h $name }
function Find-Item($h, $name) { $e = [Windows.Automation.AutomationElement]::FromHandle($h); $c = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::ListItem); $i = $e.FindAll('Descendants', $c) | ? { $_.Current.Name -like "$name*" } | select -First 1; if (-not $i) { throw 'the file is not in the folder window' }; $r = $i.Current.BoundingRectangle; [int]($r.X + [Math]::Min(60, $r.Width / 2)), [int]($r.Y + $r.Height / 2) }
$now = 700, 60
function Go($x, $y, $ms = 160) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("p:$($script:now[0]),$($script:now[1]),$x,$y,$ms"); [G]::Act("m:$x,$y"); $script:now = $x, $y }
function Grab($h, $p) { Focus $h; if (-not (Until { (Fg) -eq $h } 1500)) { throw 'the source does not come to the front' }; Go $p[0] $p[1]; Start-Sleep -Milliseconds 80
  if (-not (Until { [G]::Root($p[0], $p[1]) -eq $h } 1200)) { $s = New-Object Text.StringBuilder 200; [void][W]::GetClassName([G]::Root($p[0], $p[1]), $s, 200); [W]::Screen(0, 0, 1920, 1080, "$Out\stuck.png"); throw "something else lies under the pointer: $s" }
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; Go ($p[0] + 14) ($p[1] + 14) 80; Go ($p[0] + 40) ($p[1] + 40) 80 }
function Let { [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
# down to the edge, onto the icon of that window, and until the window is there
function Fetch($h) {
  Go 960 1078 220; if (-not (Until { $s = State; $s.dock.carry -and $s.dock.show } 2000)) { [W]::Screen(0, 0, 1920, 1080, "$Out\stuck.png"); return "the Dock does not come, carry $($s.dock.carry) show $($s.dock.show)" }
  Start-Sleep -Milliseconds 260
  $i = (((State).windows | ? { $_.hwnd -eq [int64]$h }).icon); if (-not $i) { return 'no icon' }
  $t = [Diagnostics.Stopwatch]::StartNew(); Go ([int](($i[0] + $i[2]) / 2)) ([int](($i[1] + $i[3]) / 2)) 180
  $ok = Until { (Fg) -eq $h -or @((State).dock.peek | ? { $_[0] -eq [int64]$h }).Count } 1800
  if (-not $ok) { [W]::Screen(0, 0, 1920, 1080, "$Out\stuck.png"); return 'neither the window nor its picture came' }
  if ((Fg) -ne $h) { Start-Sleep -Milliseconds 300; $q = (State).dock.peek | ? { $_[0] -eq [int64]$h } | select -First 1; Go ([int](($q[1] + $q[3]) / 2)) ([int](($q[2] + $q[4]) / 2)) 200; if (-not (Until { (Fg) -eq $h } 1800)) { [W]::Screen(0, 0, 1920, 1080, "$Out\stuck.png"); return 'the picture did not bring it' } }
  $script:times += $t.ElapsedMilliseconds; ''
}
$times = @(); $good = 0; $why = @()
try {
  $src = Folder $from; Put $src 60 90 760 620
  if ($Pair -in 'browser', 'back', 'edge') {
    $procs += Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' -PassThru -ArgumentList "--user-data-dir=`"$prof`"", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--new-window', ('"file:///' + ("$PSScriptRoot\seret.html" -replace '\\', '/') + '"')
    $dst = Wait-Win 'LKTEST dr'; Put $dst 700 60 1100 760; $spot = 1300, 560
  }
  if ($Pair -eq 'code') {
    $procs += Start-Process "$env:LOCALAPPDATA\Programs\Microsoft VS Code\Code.exe" -PassThru -ArgumentList "--user-data-dir `"$prof`"", "--extensions-dir `"$prof\ext`"", '--disable-extensions', '--disable-workspace-trust', '--skip-welcome', '--skip-release-notes', '-n', "`"$into`""
    $dst = Wait-Win 'LKTEST-in'; Put $dst 700 60 1100 760; $spot = 1300, 380; Start-Sleep 4
  }
  Start-Sleep -Milliseconds 1200
  if ($Pair -in 'browser', 'code') {
    for ($i = 1; $i -le $Rounds; $i++) {
      if ($Pair -eq 'code') { $file = "$from\LKTEST-r$i-$(Get-Random -Maximum 9999).txt"; [IO.File]::WriteAllText($file, "$i $(Get-Random)"); $sum = Sha $file; Get-ChildItem $from | ? FullName -ne $file | Remove-Item; Start-Sleep -Milliseconds 900 }
      Grab $src (Where-Item $src ([IO.Path]::GetFileNameWithoutExtension($file))); $w = Fetch $dst
      if (-not $w) { Go $spot[0] $spot[1] 260; Start-Sleep -Milliseconds 260 } else { Go 1880 600 200 }
      if ($i -eq 1) { [W]::Screen(0, 0, 1920, 1080, "$Out\$Pair.png") }
      Let
      $want = if ($Pair -eq 'browser') { "LKTEST drop $($good + 1) $sum" } else { [regex]::Escape([IO.Path]::GetFileName($file)) }
      $ok = -not $w -and (Until { [bool](Win $want) } 3500); if ($ok -and (Test-Path $file) -and (Sha $file) -eq $sum) { $good++ } else { $why += "$i $w $((Win 'LKTEST-in|LKTEST dr').title)" }
    }
    Check "Explorer to $Pair over the Dock, contents compared" ($good -eq $Rounds) "$good of $Rounds, window there after $([int]($times | measure -Average).Average) ms (hold included), worst $([int]($times | measure -Maximum).Maximum) $($why -join '; ')"
  }
  if ($Pair -eq 'back') {
    $in = Folder $into; Put $in 80 120 700 560
    for ($i = 1; $i -le $Rounds; $i++) {
      $f = (Win 'LKTEST dr').frame; $e = [Windows.Automation.AutomationElement]::FromHandle($dst); if ($i -eq 1) { [void]$e.FindFirst('Descendants', [Windows.Automation.Condition]::TrueCondition); Start-Sleep 1; $r = $e.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.Name -eq 'drag me' } | select -First 1; $g = if ($r) { $q = $r.Current.BoundingRectangle; [int]($q.X + 20), [int]($q.Y + 12) } else { ($f[0] + 150), ($f[1] + 200) } }
      Grab $dst $g; $w = Fetch $in
      if (-not $w) { Go 520 560 260; Start-Sleep -Milliseconds 260 } else { Go 1880 600 200 }
      if ($i -eq 1) { [W]::Screen(0, 0, 1920, 1080, "$Out\$Pair.png") }
      Let
      $ok = -not $w -and (Until { @(Get-ChildItem $into -Filter 'LKTEST-page-*.bin').Count -gt $good } 4000); Start-Sleep -Milliseconds 150
      $t = (Win 'LKTEST dr').title; $new = Get-ChildItem $into -Filter 'LKTEST-page-*.bin' | sort LastWriteTime | select -Last 1
      if ($ok -and $t -match 'LKTEST drag \d+ (\w+)' -and $Matches[1] -eq (Sha $new.FullName)) { $good++ } else { $why += "$i $w $t" }
    }
    Check 'the browser to a folder over the Dock, contents compared' ($good -eq $Rounds) "$good of $Rounds, window there after $([int]($times | measure -Average).Average) ms (hold and choice included), worst $([int]($times | measure -Maximum).Maximum) $($why -join '; ')"
  }
  if ($Pair -eq 'edge') {
    # given up with Esc: Esc belongs to the drag, the window before it comes back
    Grab $src (Where-Item $src 'LKTEST-'); $w = Fetch $dst; Go 1300 560 200; if (-not $w -and (Fg) -eq $dst) { Raw @([byte]0x1B) }; $home1 = Until { (Fg) -eq $src } 2000; Let; Check 'Esc: the window from before is in front again' (-not $w -and $home1) $w
    Check 'and nothing was dropped' ((Win 'LKTEST dr').title -notmatch 'drop \d') (Win 'LKTEST dr').title
    # crossing the Dock quickly brings nothing
    Grab $src (Where-Item $src 'LKTEST-'); Go 960 1078 200; [void](Until { (State).dock.show } 2000); Start-Sleep -Milliseconds 260; $r = (State).dock.live; Go ($r[0] + 20) 1050 150; Go ($r[2] - 20) 1050 420; Go 1880 500 160; $q = (Fg) -eq $src; Check 'passing over the icons brings no window' $q; Go 400 640 200; Let; Start-Sleep -Milliseconds 300
    # a minimised window
    [void][W]::PostMessage($dst, 0x112, [IntPtr]0xF020, [IntPtr]::Zero); $m = Until { [W]::IsIconic($dst) } 2500; Start-Sleep -Milliseconds 600
    Grab $src (Where-Item $src 'LKTEST-'); $w = Fetch $dst; $up = Until { -not [W]::IsIconic($dst) } 1500; Start-Sleep -Milliseconds 400; Go $spot[0] $spot[1] 260; Start-Sleep -Milliseconds 260; Let; Check 'a minimised window comes up and takes the file' ($m -and -not $w -and $up -and (Until { [bool](Win "LKTEST drop \d+ $sum") } 3500)) "$w"
    # several windows of one app
    Grab $src (Where-Item $src 'LKTEST-'); $w = Fetch $B; Check 'one of three windows: chosen by its picture' (-not $w -and (Fg) -eq $B) $w; Go 1880 500 200; Let; Start-Sleep -Milliseconds 400
    # an ordinary press that carries nothing wakes nothing
    Focus $dst; Go 1500 700; [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Go 960 1000 250; Go 960 1078 200; Start-Sleep -Milliseconds 400; $s = (State).dock; Let; Check 'a press that carries no file does not count as one' (-not $s.carry)
  }
  if ($Pair -eq 'chat') {
    $dst = [IntPtr][int64]((State).windows | ? { $_.title -like '*Discord' } | select -First 1).hwnd; if ($dst -eq [IntPtr]::Zero) { throw 'SKIP no Discord window' }
    function Look { $b = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $v = for ($x = 420; $x -lt 1500; $x += 40) { for ($y = 200; $y -lt 900; $y += 40) { $c = $b.GetPixel($x, $y); $c.R + $c.G + $c.B } }; $b.Dispose(); $v }
    function Far($a, $b) { $n = 0; for ($j = 0; $j -lt $a.Count; $j++) { if ([Math]::Abs($a[$j] - $b[$j]) -gt 12) { $n++ } }; $n / $a.Count }
    Focus $dst; Start-Sleep -Milliseconds 900; $plain = Look
    for ($i = 1; $i -le $Rounds; $i++) {
      Grab $src (Where-Item $src 'LKTEST-'); $w = Fetch $dst; if ($w) { $why += "$i $w"; Go 1880 600 200; Let; continue }
      Go 960 520 260; $seen = Until { (Far (Look) $plain) -gt 0.3 } 1500; if ($seen) { $good++ } else { $why += "$i no offer" }
      if ($i -eq $Rounds) { break }
      Raw @([byte]0x1B); if (-not (Until { -not (State).dock.carry } 1500)) { throw 'Esc did not end it' }; Let; Start-Sleep -Milliseconds 250
    }
    Check 'Explorer to Discord over the Dock: it offers to take the file' ($good -eq $Rounds) "$good of $Rounds, window there after $([int]($times | measure -Average).Average) ms $($why -join '; ')"
    [W]::Screen(0, 0, 1920, 1080, "$Out\chat-offer.png")
    if ($seen) { Let; Start-Sleep 3; [W]::Screen(0, 0, 1920, 1080, "$Out\chat-attached.png")
      $e = [Windows.Automation.AutomationElement]::FromHandle($dst); $x = $null; [void](Until { $script:x = $e.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Button))) | ? { $_.Current.Name -match 'Remove Attachment|Hapus Lampiran' } | select -First 1; [bool]$script:x } 6000)
      Check 'the attachment is there' ([bool]$script:x); if ($script:x) { $script:x.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep 1 }; [W]::Screen(0, 0, 1920, 1080, "$Out\chat-after.png") }
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  Let; [G]::Drop($back); foreach ($w in @($shell.Windows())) { try { if ($w.LocationURL -match 'LKTEST-(files|in)') { $w.Quit() } } catch {} }
  Get-CimInstance Win32_Process -Filter "Name='chrome.exe' or Name='Code.exe'" | ? { $_.CommandLine -like "*$prof*" } | % { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Finish
}
