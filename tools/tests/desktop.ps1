# Looks, widgets, tasks and focus: a look is put on and taken off again, the cards take clicks and can
# be moved, draw nothing while covered, survive Show Desktop and a restart; a task is typed and a
# focus holds a message. The wallpaper of this PC is put back. Stops when a person touches the PC.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
function Wall { (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper }
$orig = Wall; [IO.File]::WriteAllText("$Out\wallpaper-before.txt", $orig)
[G]::Listen(); $WinSecs = 170; $shell = New-Object -ComObject Shell.Application; $bare = $false
function Calm { if ([G]::Person()) { throw 'STOP a person is back' } }
function Wid($n) { (State).widgets | ? { $_.id -eq $n } }
function Title($x, $y) { $s = New-Object Text.StringBuilder 200; [void][W]::GetWindowText([G]::Root($x, $y), $s, 200); "$s" }
function Press($x, $y, $want) { Calm; [W]::SetCursorPos($x, $y) | Out-Null; if (-not (Until { (Title $x $y) -like $want } 1200)) { throw "'$(Title $x $y)' is at $x,$y and not $want" }; Start-Sleep -Milliseconds 80; [W]::Click($x, $y) }
function Spot($n) { $r = (State).notch.cc.$n; if ($r) { , @([int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2)) } }
function Deeds { $got = $null; try { $got = Get-Content "$Out\LaneKit\tasks.json" -Raw | ConvertFrom-Json } catch {}; if ($got) { $got } else { [pscustomobject]@{ tasks = @(); habits = @([pscustomobject]@{ days = @() }) } } }
function Conf { Get-Content "$Out\LaneKit\config.json" -Raw | ConvertFrom-Json }
function Paints { $o = @{}; (State).widgets | % { $o[$_.id] = $_.paints }; $o }
function More($a, $b) { ($b.Keys | sort | % { "$_ $($b[$_] - $a[$_])" }) -join ', ' }
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":true,"show_music":false,"language":"id","color_mode":"dark","animations":"on"}'
try {
  $c0 = Conf; Check 'no widgets until they are asked for' (-not (State).widgets)
  $shell.ToggleDesktop(); $bare = $true; Start-Sleep -Milliseconds 900
  $t = [Diagnostics.Stopwatch]::StartNew(); Cmd 'look danau'; $ok = Until { $s = State; $s.look -eq 'danau' -and @($s.widgets | ? { $_.hwnd -ne 0 }).Count -eq 5 } 6000; $ms = $t.ElapsedMilliseconds
  Check 'one look: five cards and its name' $ok "$ms ms"; $ok = Until { (Wall) -ne $orig } 6000; Check 'and another wallpaper' $ok; Start-Sleep -Milliseconds 2500; [W]::Screen(0, 0, 1920, 1080, "$Out\look.png"); Calm
  $w = @((State).widgets); Check 'every card stands where it should' (@($w | ? { $card = $_; @(0..3 | ? { [Math]::Abs($card.rect[$_] - $card.want[$_]) -gt 2 }).Count }).Count -eq 0) (($w | % { "$($_.id) $($_.rect -join ',') wants $($_.want -join ',')" }) -join ' | ')
  $see = $w | % { $x = [int](($_.rect[0] + $_.rect[2]) / 2); $y = $_.rect[1] + 40; Title $x $y }; Check 'on the bare desktop all can be seen and touched' (@($see | ? { $_ -like 'LaneKit Widget*' }).Count -eq 5) ($see -join ', ')
  $q = (Wid 'habits').rect; $col = ([int](Get-Date).DayOfWeek + 6) % 7; $x = $q[0] + 15 + 157 + [int](32.4 * $col); $y = $q[1] + 90; Press $x $y 'LaneKit Widget habits'; $d = (Get-Date).ToString('yyyy-MM-dd')
  Check 'a click ticks today' (Until { @((Deeds).habits[0].days) -contains $d } 2000) "$(@((Deeds).habits[0].days))"
  Start-Sleep -Milliseconds 300; $q = (Wid 'days').rect; $x = $q[0] + 40; $y = $q[1] + 40; [W]::SetCursorPos($x, $y) | Out-Null; if ((Title $x $y) -ne 'LaneKit Widget days') { throw 'not the card' }
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); for ($i = 1; $i -le 40; $i++) { [W]::Move($x - 5 * $i, $y + 6 * $i); Start-Sleep -Milliseconds 10 }; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700
  $z = (Wid 'days').rect; Check 'a card follows the pointer' ([Math]::Abs($z[0] - $q[0] + 200) -le 13 -and [Math]::Abs($z[1] - $q[1] - 240) -le 13) "$($q -join ',') to $($z -join ',')"; Check 'and its place is kept' ((Conf).widget_places.days.Count -eq 2) "$((Conf).widget_places.days)"; [W]::Screen(0, 0, 1920, 1080, "$Out\moved.png")
  [W]::SetCursorPos(960, 700) | Out-Null; Start-Sleep -Milliseconds 800; $n0 = Paints; Start-Sleep 5; $n1 = Paints; Check 'at rest they hardly draw' (@($n1.Keys | ? { $n1[$_] - $n0[$_] -gt 3 }).Count -eq 0) "in 5 s: $(More $n0 $n1)"
  Calm; $shell.ToggleDesktop(); $bare = $false; Start-Sleep -Milliseconds 900
  [void][W]::PostMessage($A, 0x112, [IntPtr]0xF030, [IntPtr]::Zero); Focus $A; $ok = Until { @((State).widgets | ? { -not $_.covered }).Count -eq 0 } 3000; Check 'under a maximized window all know it' $ok; Start-Sleep -Milliseconds 500; $n0 = Paints; Start-Sleep 5; $n1 = Paints; Check 'and draw nothing at all' (@($n1.Keys | ? { $n1[$_] -ne $n0[$_] }).Count -eq 0) "in 5 s: $(More $n0 $n1)"
  # a task, typed
  Cmd 'control_center'; [void](Until { Spot 'tab1' } 2500); $n = (State).notch.cc | Get-Member -MemberType NoteProperty | % Name; "     spots: $($n -join ' ')"
  $tab = $n | ? { $_ -match 'tab' } | sort | select -Index 1; $p = Spot $tab; Start-Sleep -Milliseconds 500; Press $p[0] $p[1] 'LaneKit Notch*'; [void](Until { Spot 'task-new' } 2000); Start-Sleep -Milliseconds 500
  $p = Spot 'task-new'; Press $p[0] $p[1] 'LaneKit Notch*'; Start-Sleep -Milliseconds 500; $o = 0; [void][W]::GetWindowThreadProcessId((Fg), [ref]$o)
  if ($o -eq $lk.Id) { Calm; [Windows.Forms.SendKeys]::SendWait('beli kopi{ENTER}'); [void](Until { @((Deeds).tasks).Count -eq 1 }); [Windows.Forms.SendKeys]::SendWait('tulis bab dua{ENTER}') }
  Check 'two tasks are typed one after the other' (Until { (@((Deeds).tasks) | % text) -join '|' -eq 'beli kopi|tulis bab dua' } 2000) "$((@((Deeds).tasks) | % text) -join '|') keys went to us: $($o -eq $lk.Id)"
  $p = Spot 'task0'; Press ($p[0] - 100) $p[1] 'LaneKit Notch*'; Check 'a click crosses one off' (Until { (Deeds).tasks[0].done } 2000); Start-Sleep -Milliseconds 500; [W]::Screen(200, 0, 1520, 920, "$Out\tasks.png")
  $p = Spot 'task1'; [W]::SetCursorPos($p[0], $p[1]) | Out-Null; [void](Until { Spot 'task1go' } 1500); $p = Spot 'task1go'; Press $p[0] $p[1] 'LaneKit Notch*'; Check 'a focus starts from a task' (Until { (State).notch.focus -and (State).notch.focus[0] -eq 'tulis bab dua' } 2000) "$((State).notch.focus)"
  Start-Sleep -Milliseconds 400; $t1 = (State).notch.timer; $p = Spot 'focus-pause'; Press $p[0] $p[1] 'LaneKit Notch*'; Check 'it can be paused' (Until { (State).notch.focus[2] } 1500); Start-Sleep -Milliseconds 600; Press $p[0] $p[1] 'LaneKit Notch*'; Check 'and goes on' (Until { -not (State).notch.focus[2] -and (State).notch.timer -gt $t1 - 8 } 1500) "$t1 then $((State).notch.timer)"
  Cmd 'control_center'; Start-Sleep -Milliseconds 700
  if ((State).notes_ok) {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>LaneKit test</text><text>ini cuma tes</text></binding></visual><audio silent="true"/></toast>'); $id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; $toast = New-Object Windows.UI.Notifications.ToastNotification $x; $toast.Tag = 'lk'; $toast.Group = 'lk'
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show($toast); $ok = Until { (State).notch.focus[1] -ge 1 } 6000; $hud = (State).notch.hud; [Windows.UI.Notifications.ToastNotificationManager]::History.Remove('lk', 'lk', $id); Check 'a message waits during the focus' ($ok -and $hud -ne 'Note') "held $((State).notch.focus[1]), Notch shows '$hud'"
  } else { '     the notification list cannot be read here' }
  # a restart
  $was = ((State).widgets | sort id | % { $_.want -join ',' }) -join '|'; Cmd 'quit'; [void]$lk.WaitForExit(4000); $script:lk = Start-Process $Exe -PassThru; $null = $lk.Handle; $ok = Until { @((State).widgets | ? { $_.hwnd -ne 0 }).Count -eq 5 } 9000; Start-Sleep -Milliseconds 800; $now = ((State).widgets | sort id | % { $_.want -join ',' }) -join '|'; Check 'after a restart they are where they were' ($ok -and $was -eq $now) $(if ($was -ne $now) { "$was / $now" })
  Check 'the tasks are there too' (@((Deeds).tasks).Count -eq 2)
  Cmd 'look -'; $ok = Until { $s = State; -not $s.look -and -not $s.widgets } 4000; Check 'one click back: no cards, no look' $ok; Check 'the wallpaper is the one from before' (Until { (Wall) -eq $orig } 6000)
  Start-Sleep -Milliseconds 500; $c1 = Conf; $diff = $c0.PSObject.Properties | ? { $_.Name -in 'theme', 'color_mode', 'accent_source', 'custom_accent_hex', 'current_wallpaper', 'photo' } | ? { "$($_.Value)" -ne "$($c1.($_.Name))" } | % Name; Check 'theme and accent as before' (-not $diff) "$diff"; Check 'no window is left over' (@([W]::List($lk.Id) | ? { $_ -match 'True.*LaneKit Widget' }).Count -eq 0)
} catch { "$_"; Check 'ran to the end' $false "$_ line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim().Substring(0, 60))" }
finally {
  [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); if ($bare) { $shell.ToggleDesktop() }
  Finish; if ((Wall) -ne $orig) { [void][WP]::SystemParametersInfo(20, 0, $orig, 3) }; "wallpaper as before: $((Wall) -eq $orig)"
}
