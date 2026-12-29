# The first opening after a rest: the large pictures then come back from their files. Compare two builds:
# the time to the last changed picture, the longest gap between two pictures. About 70 s for two rounds.
param([string]$Exe, [string]$Out, [int]$Each = 2)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notch_visibility":"always_show","show_clock":false,"notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark","animations":"on"}'
$list = @('search', 'escape', (960, 120, 2, 700)), @('mission', 'mission', (0, 560, 1920, 2)), @('control_center', 'control_center', (1000, 50, 2, 500))
try {
  for ($i = 0; $i -le $Each; $i++) {
    $how = if ($i -lt $Each) { Start-Sleep 25; 'cold' } else { Start-Sleep 1; 'warm' }
    foreach ($s in $list) {
      [G]::Line($s[2][0], $s[2][1], $s[2][2], $s[2][3]); $w = $null
      $rec = [G]::Run(1000, @(, 100), @(, $s[0])); $p = [G]::Part($rec, $rec.marks[0], 990, [ref]$w)
      "{0,-5} {1,-15} {2}" -f $how, $s[0], (($p | % { [int]$_ }) -join ' ')
      Cmd $s[1]; Start-Sleep -Milliseconds 900
    }
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally { Finish }
