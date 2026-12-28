# A snapped window waits out of sight while its picture moves. Does it always come back? 60 snaps
# at random moments, a click on the way, and LaneKit killed on the way. Uses the mouse. About 60 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Begin '{"onboarded":true,"language":"en","touchpad_enabled":false,"animations":"on","notifications":false}'
try {
  $scr = 1920, 1080
  function In($h) { $f = (Frame $h).Split(',') | % { [int]$_ }; $f[0] -ge -12 -and $f[1] -ge -12 -and $f[2] -le $scr[0] + 12 -and $f[3] -le $scr[1] + 12 }
  $acts = 'snap_left', 'snap_right', 'snap_up', 'snap_down'; $rnd = New-Object Random 7
  $lost = 0
  foreach ($i in 1..12) {
    Focus $A
    foreach ($k in 1..5) { Cmd $acts[$rnd.Next(4)]; Start-Sleep -Milliseconds $rnd.Next(0, 260) }
    if (-not (Until { In $A } 2500)) { $lost++; "lost at $(Frame $A)" }
    Start-Sleep -Milliseconds 500; if (-not (In $A)) { $lost++; "lost later at $(Frame $A)" }
    if ([W]::IsIconic($A)) { Cmd "focus $([int64]$A)"; Start-Sleep -Milliseconds 600 }
  }
  Check '60 snaps at random moments: the window is always back on the screen' ($lost -eq 0) "$lost lost"
  Focus $A; [void][W]::SetWindowPos($A, [IntPtr]::Zero, 340, 200, 850, 540, 0x14); Start-Sleep -Milliseconds 300
  Cmd 'snap_left'; Start-Sleep -Milliseconds 90; [W]::Click(1500, 900)
  Check 'a click on the way: the window is there at once' (Until { In $A } 400) (Frame $A)
  Start-Sleep -Milliseconds 500; Focus $A; [void][W]::SetWindowPos($A, [IntPtr]::Zero, 340, 200, 850, 540, 0x14); Start-Sleep -Milliseconds 300
  Cmd 'snap_right'; $away = Until { -not (In $A) } 400; Stop-Process -Id $lk.Id -Force
  $back = Until { Near $A @(964, 36, 1912, 1072) 3 } 4000
  $script:res += [pscustomobject]@{ ok = $away -and $back; test = 'killed on the way: the guard brings the window back'; detail = Frame $A }; "away $away back $back $(Frame $A)"
} finally { Finish }
