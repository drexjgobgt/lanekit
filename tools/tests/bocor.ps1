# Does LaneKit leak? Everything it does, over and over in one run: every panel, Alt+Tab, Mission Control, desktops,
# the pointer over the Dock with its window pictures, windows that open, close, shrink into the Dock, settings, and
# every fifth time a notification and another wallpaper. Memory, handles, GDI and USER objects after every round.
# A leak still grows in the last third. -Only takes names split by commas. A round takes about 7 s; the
# wallpaper and the notifications are put back. Uses the mouse and stops when a person is back.
param([string]$Exe, [string]$Out, [int]$Rounds = 60, [string]$Only = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type -TypeDefinition (Get-Content "$PSScriptRoot\timbang.cs" -Raw) -ReferencedAssemblies System.Core
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
function Wall { (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper }
$was = Wall; $WinSecs = $Rounds * 15 + 120; $aumid = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
function Nap($ms) { Start-Sleep -Milliseconds $ms }
$do = [ordered]@{
  search = { Cmd 'search'; Nap 300; Cmd 'escape'; Nap 200 }
  panel = { Cmd 'control_center'; Nap 300; Cmd 'control_center'; Nap 200 }
  pages = { Cmd 'control_center'; Nap 350; foreach ($n in @('tab1', 'tab2', 'tab0', 'mixer', 'back', 'timer', 'back') + $(if ($i % 5 -eq 0) { 'night', 'night' })) { $q = (State).notch.cc.$n; if ($q) { [G]::Act("c:$([int](($q[0] + $q[2]) / 2)),$([int](($q[1] + $q[3]) / 2))"); Nap 220 } }; Cmd 'control_center'; Nap 200 }
  copies = { Cmd 'clipboard'; Nap 350; Cmd 'escape'; Nap 200 }
  apps = { Cmd 'app_grid'; Nap 350; Cmd 'escape'; Nap 200 }
  mission = { Cmd 'mission'; Nap 400; Cmd 'mission'; Nap 350 }
  alttab = { [G]::Act('+A4;+09;-09;~220;-A4'); Nap 200 }
  slide = { Cmd 'goto 2'; Nap 350; Cmd 'goto 1'; Nap 350 }
  dock = { $r = (State).dock.rest; $y = [int](($r[1] + $r[3]) / 2); [G]::Act("p:$($r[0] + 20),$y,$($r[2] - 20),$y,900"); [G]::Act('m:960,500'); Nap 250 }
  tray = { Cmd 'tray'; Nap 300; Cmd 'escape'; Nap 200 }
  picker = { Cmd 'wall_picker'; Nap 400; Cmd 'escape'; Nap 250 }
  window = { $f = New-Object Windows.Forms.Form; $f.Text = 'LKTEST-D'; $f.SetBounds(300, 200, 640, 400); $f.StartPosition = 'Manual'; $f.Show(); [Windows.Forms.Application]::DoEvents(); Nap 250; $f.Close(); $f.Dispose(); [Windows.Forms.Application]::DoEvents(); Nap 200 }
  shrink = { Focus $B; Cmd 'minimize'; Nap 350; Focus $B; Nap 350 }
  settings = { Cmd 'settings'; Nap 450; $h = [W]::List($lk.Id) | ? { $_ -match 'LaneKit Settings' } | select -First 1; if ($h) { [void][W]::PostMessage([IntPtr][int64]$h.Split('|')[0], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }; Nap 250 }
  note = { if ($i % 5 -eq 0) { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>LaneKit test $i</text></binding></visual><audio silent=`"true`"/></toast>"); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($aumid).Show((New-Object Windows.UI.Notifications.ToastNotification $x)) } }
  wall = { if ($i % 5 -eq 0) { Cmd 'wall_next'; Nap 1500 } }
}
$names = @($do.Keys | ? { -not $Only -or $_ -in $Only.Split(',') })
[G]::Listen(); $all = @()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","language":"en","color_mode":"dark"}'
try {
  Start-Sleep 6; $t = [Diagnostics.Stopwatch]::StartNew()
  for ($i = 1; $i -le $Rounds; $i++) {
    foreach ($n in $names) { if ([G]::Person()) { throw 'STOP a person is back' }; if ($lk.HasExited) { throw "STOP LaneKit ended, exit $($lk.ExitCode), during $n" }; & $do[$n] }
    $s = [Tb]::Now($lk.Id); $all += , @($s.Private, $s.Handles, $s.Gdi, $s.User)
    if ($i % [Math]::Max(1, [int]($Rounds / 15)) -eq 0) { "{0,5:N0} s  round {1,4}  private {2,6:N1}  handles {3,4}  gdi {4,3}  user {5,3}" -f $t.Elapsed.TotalSeconds, $i, $s.Private, $s.Handles, $s.Gdi, $s.User }
  }
  Start-Sleep 24; $s = [Tb]::Now($lk.Id); "after 24 s of rest     private {0,6:N1}  handles {1,4}  gdi {2,3}  user {3,3}  ws {4,6:N1}  gpu {5,6:N1}" -f $s.Private, $s.Handles, $s.Gdi, $s.User, $s.Ws, ((Get-Counter "\GPU Process Memory(pid_$($lk.Id)_*)\Total Committed").CounterSamples | measure CookedValue -Sum | % { $_.Sum / 1MB })
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  # the straight line through the last third: how much it rises there
  if ($all.Count -ge 9) { $from = [int]($all.Count * 2 / 3); $m = $all.Count - $from; $k = 0
    foreach ($w in @('private MB', 4), @('handles', 12), @('gdi', 6), @('user', 6)) { $sx = 0; $sy = 0; $xy = 0; $xx = 0; for ($j = 0; $j -lt $m; $j++) { $v = $all[$from + $j][$k]; $sx += $j; $sy += $v; $xy += $j * $v; $xx += $j * $j }; $up = ($m * $xy - $sx * $sy) / ($m * $xx - $sx * $sx) * $m; Check "$($w[0]) no longer rises in the last $m rounds" ($up -lt $w[1]) ('{0:+0.0;-0.0}' -f $up); $k++ } }
  $all | ConvertTo-Json | Out-File "$Out\bocor.json" -Encoding utf8; Finish
  try { [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($aumid) } catch {}
  if ((Wall) -ne $was) { [void][WP]::SystemParametersInfo(20, 0, $was, 3) }; "wallpaper is back: $((Wall) -eq $was)"
}
