# The app list on this PC: a picture of the first page and of the end, and what
# scrolling through every icon does to the memory. About 45 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Begin '{"onboarded":true,"language":"en","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"animations":"on","notifications":false}'
function Mem($t) { $lk.Refresh(); "{0,-28} private {1:N0} MB, working set {2:N0} MB" -f $t, ($lk.PrivateMemorySize64 / 1MB), ($lk.WorkingSet64 / 1MB) }
try {
  [W]::SetCursorPos(1880, 200) | Out-Null; Start-Sleep -Milliseconds 1500; Mem 'at rest'
  Focus $A; $t = [Diagnostics.Stopwatch]::StartNew(); Cmd 'app_grid'; [void](Until { (State).placed }); "on screen after $($t.ElapsedMilliseconds) ms"; Start-Sleep -Milliseconds 1500; [W]::Screen(0, 0, 1920, 1080, "$Out\list1.png"); Mem 'first page'
  1..8 | % { Raw 0x22; Start-Sleep -Milliseconds 450 }; Start-Sleep -Milliseconds 600; [W]::Screen(0, 0, 1920, 1080, "$Out\list2.png"); Mem 'all the way down'
  Cmd 'escape'; Start-Sleep -Milliseconds 1200; Mem 'closed'
  Start-Sleep -Milliseconds 22000; Mem 'closed for 22 s'
  Cmd 'app_grid'; Start-Sleep -Milliseconds 350; [W]::Screen(0, 0, 1920, 1080, "$Out\list3.png"); Cmd 'escape'; Start-Sleep -Milliseconds 700; Check 'closed again' (!(State).overlay)
} catch { "$_" } finally { Finish }
