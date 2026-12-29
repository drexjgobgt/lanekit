# What LaneKit weighs: at rest, with each panel open, after all of them, in use. Everything is asked from
# Windows (memory by kind, graphics memory, handles, CPU and wake-ups per thread). It fails when LaneKit weighs more than it did. About 2 min. Needs a PC nobody touches.
param([string]$Exe, [string]$Out, [int]$Rest = 20, [string]$Only = '', [string]$Cfg = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -TypeDefinition (Get-Content "$PSScriptRoot\timbang.cs" -Raw) -ReferencedAssemblies System.Core
$hz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz' * 1e6
$c = '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","language":"en","color_mode":"dark"}'
if ($Cfg) { $c = $c.TrimEnd('}') + ',' + $Cfg + '}' }
function Gpu { try { $v = (Get-Counter "\GPU Process Memory(pid_$($lk.Id)_*)\Total Committed" -ErrorAction Stop).CounterSamples | measure CookedValue -Sum; $v.Sum / 1MB } catch { -1 } }
$rows = @()
function Row($n) { $s = [Tb]::Now($lk.Id); $r = [pscustomobject]@{ what = $n; private = $s.Private; ws = $s.Ws; gpu = (Gpu); handles = $s.Handles; gdi = $s.Gdi; user = $s.User }; $script:rows += $r; "{0,-16} private {1,6:N1}  ws {2,6:N1}  gpu {3,6:N1}  handles {4,4}  gdi {5,3}  user {6,3}" -f $n, $r.private, $r.ws, $r.gpu, $r.handles, $r.gdi, $r.user }
function Spend($n, $secs, $do) {
  $a = [Tb]::Threads($lk.Id); $p = [Tb]::Cyc($lk.Id); $t = [Diagnostics.Stopwatch]::StartNew(); if ($do) { & $do } else { Start-Sleep $secs }; $q = [Tb]::Cyc($lk.Id); $b = [Tb]::Threads($lk.Id); $s = $t.Elapsed.TotalSeconds
  $cpu = ($q - $p) / $hz / $s * 100; $w = 0; $l = foreach ($k in $b.Keys) { $o = $a[$k]; $d = [pscustomobject]@{ cpu = ($b[$k].cyc - $(if ($o) { $o.cyc } else { 0 })) / $hz / $s * 100; wake = ($b[$k].sw - $(if ($o) { $o.sw } else { 0 })) / $s; name = $b[$k].name }; $w += $d.wake; $d }
  "{0,-16} CPU {1:N3} % of one core, {2:N0} wake-ups a second, {3} threads" -f $n, $cpu, $w, $b.Count
  $l | sort cpu -Descending | select -First 8 | % { $at = [long]0; $nm = $_.name; if ([long]::TryParse($nm, [ref]$at)) { $m = $lk.Modules | ? { $at -ge [long]$_.BaseAddress -and $at -lt [long]$_.BaseAddress + $_.ModuleMemorySize } | select -First 1; $nm = "($($m.ModuleName))" }; "      {0,6:N3} %  {1,5:N1}/s  {2}" -f $_.cpu, $_.wake, $nm }
  $script:rows += [pscustomobject]@{ what = "$n cpu"; private = $cpu; ws = $w }
}
Begin $c
try {
  Start-Sleep 26; $lk.Refresh(); Row 'start'; Spend 'rest' $Rest; Row 'rest'
  [Tb]::Map($lk.Id, 1000000) | select -First 14
  if ($Only -ne 'rest') {
    foreach ($q in @('search', 'escape'), @('app_grid', 'escape'), @('control_center', 'control_center'), @('wall_picker', 'escape'), @('mission', 'mission'), @('clipboard', 'escape'), @('cheat_sheet', 'escape'), @('tray', 'escape'), @('settings', '')) {
      Cmd $q[0]; Start-Sleep -Milliseconds 1800; Row $q[0]
      if ($q[1]) { Cmd $q[1] } else { $h = [W]::List($lk.Id) | ? { $_ -match 'LaneKit Settings|Setelan LaneKit' } | select -First 1; if ($h) { [void][W]::PostMessage([IntPtr][int64]$h.Split('|')[0], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) } }
      Start-Sleep -Milliseconds 700 }
    Row 'all closed'; Start-Sleep 30; Row 'after 30 s'; [Tb]::Map($lk.Id, 1000000) | select -First 10
    Spend 'in use' 0 { 1..5 | % { Cmd 'goto 2'; Start-Sleep -Milliseconds 700; Cmd 'goto 1'; Start-Sleep -Milliseconds 700; Cmd 'mission'; Start-Sleep -Milliseconds 900; Cmd 'mission'; Start-Sleep -Milliseconds 700 } }
    Row 'after use'
  }
  # the limits: measured in December 2026 as 47 to 50, 62, 125 to 135 and 0.35 to 1.0 (what else Windows does counts in it), plus some room
  $at = { param($n, $k) ($rows | ? what -eq $n | select -Last 1).$k }
  Check 'private memory at rest' ((& $at 'rest' 'private') -lt 58) ('{0:N1} of 58 MB' -f (& $at 'rest' 'private'))
  Check 'graphics memory at rest' ((& $at 'rest' 'gpu') -lt 75) ('{0:N1} of 75 MB' -f (& $at 'rest' 'gpu'))
  Check 'CPU at rest' ((& $at 'rest cpu' 'private') -lt 1.5) ('{0:N2} of 1.5 % of one core' -f (& $at 'rest cpu' 'private'))
  if ($Only -ne 'rest') { Check 'private memory after every panel' ((& $at 'after 30 s' 'private') -lt 95) ('{0:N1} of 95 MB' -f (& $at 'after 30 s' 'private')) }
} catch { "$_ $($_.ScriptStackTrace)" } finally { $rows | ConvertTo-Json | Out-File "$Out\timbang.json" -Encoding utf8; Finish }
