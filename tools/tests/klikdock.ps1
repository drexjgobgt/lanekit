# The Dock stays in use while the list of running apps is open: every click on it does what it always does,
# and closes the list. Uses the mouse, about 30 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark"}'
function Go($x, $y) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("m:$x,$($y - 2)"); Start-Sleep -Milliseconds 60; [G]::Act("m:$x,$y"); Start-Sleep -Milliseconds 350 }
function Hit($x, $y) { Go $x $y; [W]::Click($x, $y) }
function Mid($i) { $r = (State).dock.icons[$i]; [int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2) }
function Ready { [void](Until { $s = State; $s.overlay -eq 'Tray' -and $s.placed } 2500); Start-Sleep -Milliseconds 700 }
function Shut { Until { $s = State; -not $s.overlay -and -not $s.placed } 2500 }
$back = [G]::Back()
try {
  $n = (State).dock.icons.Count; $arrow = Mid ($n - 3); $apps = Mid ($n - 4); $first = Mid 0
  Focus $A; Hit @arrow; Ready; Check 'the arrow opens the list' ((State).overlay -eq 'Tray')
  Go @apps; [W]::Screen(600, 500, 760, 580, "$Out\label.png"); Check 'the Dock hears the pointer' ((State).dock.hover)
  Hit @arrow; Check 'the arrow closes it again' (Shut); Check 'and the app from before is in front' (Until { (Fg) -eq $A } 1500)
  Focus $A; $s = State; Hit @apps; Start-Sleep -Milliseconds 900; $plain = Fg
  Focus $A; Hit @arrow; Ready; Hit @apps; Check 'a click on an app closes the list' (Shut); Start-Sleep -Milliseconds 900
  $now = Fg; Check 'and goes on to another window of that app, as without the list' ($plain -ne $A -and $now -ne $A -and $now -in $B, $C) "$now, without the list $plain"
  Focus $A; Hit @arrow; Ready; Hit 960 300; Check 'a click outside closes it' (Shut)
  Focus $A; Hit @arrow; Ready; $r = (State).dock.rest; Hit $apps[0] ($r[3] + 5); Check 'so does a click on the bare Dock' (Shut) "$((State).overlay) live $((State).dock.live) rest $r"
  Focus $A; Hit @arrow; Ready; Cmd 'escape'; Check 'and Esc' (Shut)
  Focus $A; Hit @arrow; Ready; Hit @first; Check 'the app list takes its place' (Until { (State).overlay -match 'Apps' } 2500) (State).overlay
  Start-Sleep -Milliseconds 600; Go @apps; [W]::Screen(0, 0, 1920, 1080, "$Out\apps.png"); Cmd 'escape'; Check 'and closes' (Shut)
} catch { "$_ $($_.ScriptStackTrace)" } finally { [G]::Drop($back); Finish }
