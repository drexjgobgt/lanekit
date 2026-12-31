# Every motion of LaneKit, measured per composed frame from outside: delay, time to 95 %,
# biggest step, biggest change of speed, repeated frames, overshoot, and what a turn half way does.
# -Only takes names split by commas. Stops by itself when a person touches the PC. About 2 min.
param([string]$Exe, [string]$Out, [int]$Rounds = 3, [string]$Only = '', [string]$Set = '{}')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
$c = @{ onboarded = $true; language = 'id'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; notch_visibility = 'always_show'; reveal_mode = 'edge_hover'; show_music = $false; notif_panel_open = $false; notifications = $false; show_clock = $false; show_badge = $false }
($Set | ConvertFrom-Json).PSObject.Properties | % { $c[$_.Name] = $_.Value }
$esc = 'escape'
# name, the line that is read, how to get ready, start, way back
$list = @(
  @('dock', (960,880,2,200), '', 'dock', 'dock'), @('shelf', (900,0,2,240), '', 'shelf', 'shelf'), @('panel', (1000,0,2,700), '', 'control_center', 'control_center'), @('mission', (0,560,1920,2), 'A', 'mission', 'mission'),
  @('alttab', (500,475,920,2), 'A', '+A4;+09;-09', '-A4'), @('search', (960,120,2,760), '', 'search', $esc), @('apps', (0,540,1920,2), '', 'app_grid', $esc), @('clipboard', (960,120,2,840), '', 'clipboard', $esc), @('cheat', (200,540,1520,2), '', 'cheat_sheet', $esc),
  @('tray', (400,800,1300,2), '', 'tray', $esc), @('wallpick', (0,540,1920,2), '', 'wall_picker', $esc), @('snap', (0,540,1920,2), 'A', 'snap_left', 'snap_right'), @('genie', (1400,0,2,1080), 'A', 'minimize', 'FOCUS'), @('settings', (200,540,1520,2), '', 'settings', ''), @('close', (400,420,1000,2), 'C', 'close HWND', '')
)
function Med($v) { $v = @($v | sort); if ($v.Count) { $v[[int][Math]::Floor(($v.Count - 1) / 2)] } else { 0 } }
$rows = @()
function Line($name, $p) { $p = @($p | ? { $_ }); if (!$p.Count) { "$name : no motion seen"; return }
  $m = 0..8 | % { $i = $_; Med ($p | % { $_[$i] }) }; $script:rows += [pscustomobject]@{ name = $name; delay = [int]$m[0]; t95 = [int]$m[1]; first = [int]$m[2]; step = [int]$m[3]; kink = [int]$m[4]; still = $m[5]; gap = [Math]::Round($m[6], 1); over = [int]$m[7]; frames = $m[8]; n = $p.Count }
  "{0,-18} delay {1,3:N0}  95% {2,4:N0} ms  first {3,3:N0}%  step {4,3:N0}%  kink {5,3:N0}%  still {6}  gap {7,4:N1}  over {8,2:N0}%  frames {9} (n={10})" -f (@($name) + $m + $p.Count) }
Begin ($c | ConvertTo-Json -Compress)
$back = [G]::Back(); foreach ($h in $A, $B, $C) { [void][W]::SetForegroundWindow($h) }; [W]::SetCursorPos(960, 640) | Out-Null; Start-Sleep -Milliseconds 1200
# the Dock is read between two icons: they bounce a little, the glass does not
try {
  if (!$Only -or $Only -match 'dock') { [G]::Cmd('dock'); Start-Sleep -Milliseconds 700; $i = @((State).dock.icons); if ($i.Count -gt 4) { $list[0][1][0] = [int](($i[3][2] + $i[4][0]) / 2) }; [G]::Cmd('dock'); Start-Sleep -Milliseconds 700; "Dock read at $($list[0][1][0])" }
  foreach ($s in $list) {
    if ($Only -and $s[0] -notin $Only.Split(',')) { continue }
    $o = @(); $z = @(); $t = @(); if ($s[0] -eq 'genie') { $q = (Frame $A).Split(','); $s[1][0] = [int](([int]$q[0] + [int]$q[2]) / 2) }; $act = $s[3] -replace 'HWND', [int64]$C; $rev = $s[4] -replace 'FOCUS', "focus $([int64]$A)"; [G]::Line($s[1][0], $s[1][1], $s[1][2], $s[1][3])
    $n = if ($s[0] -eq 'close') { 1 } else { $Rounds }
    for ($k = 1; $k -le $n; $k++) {
      if ([G]::Person()) { throw 'STOP a person is back' }
      if ($s[2]) { $w = Get-Variable $s[2] -ValueOnly; if ($s[0] -eq 'snap') { [G]::Cmd("focus $([int64]$w)"); Start-Sleep -Milliseconds 300; [G]::Cmd('snap_right'); Start-Sleep -Milliseconds 700 } else { [G]::Cmd("focus $([int64]$w)"); Start-Sleep -Milliseconds 700 } }
      $y = $null
      if ($rev) {
        $r = [G]::Run(2100, @(100, 1150), @($act, $rev)); $o += , [G]::Part($r, $r.marks[0], $r.marks[1] - 40, [ref]$y); [G]::Save("$Out\g_$($s[0])_buka.csv", $r, $y); $z += , [G]::Part($r, $r.marks[1], 2095, [ref]$y); [G]::Save("$Out\g_$($s[0])_tutup.csv", $r, $y); Start-Sleep -Milliseconds 350
      } else { $r = [G]::Run(1500, @(, 100), @(, $act)); $o += , [G]::Part($r, $r.marks[0], 1495, [ref]$y); [G]::Save("$Out\g_$($s[0])_buka.csv", $r, $y); Start-Sleep -Milliseconds 350 }
    }
    Line "$($s[0]) buka" $o; if ($rev) { Line "$($s[0]) tutup" $z }
    # turned round 60 ms after its first picture: the way is measured against the fully open picture
    if ($rev -and $s[0] -ne 'alttab') {
      $full = [G]::Run(1500, @(, 60), @(, $act)); [G]::Act($rev); Start-Sleep -Milliseconds 900
      if ($s[0] -eq 'snap') { [G]::Cmd('snap_right'); Start-Sleep -Milliseconds 700 }
      $d = [int]($o | ? { $_ } | % { $_[0] } | sort | select -First 1) + 60
      $r = [G]::Run(1500, @(60, (60 + $d)), @($act, $rev)); $r.f.Add($full.f[$full.f.Count - 1]); $r.t.Add(1600)
      $y = [G]::Way($r, 0, $r.f.Count - 1); if ($y) { [G]::Save("$Out\g_$($s[0])_balik.csv", $r, $y); $j = 0.0; $top = 0.0; for ($i = 2; $i -lt $y.Count - 1; $i++) { $j = [Math]::Max($j, [Math]::Abs($y[$i] - 2 * $y[$i - 1] + $y[$i - 2])); $top = [Math]::Max($top, $y[$i]) }
        $last = 0; for ($i = 1; $i -lt $y.Count - 1; $i++) { if ([Math]::Abs($y[$i] - $y[$y.Count - 2]) -gt 0.03) { $last = $r.t[$i] } }
        $rows += [pscustomobject]@{ name = "$($s[0]) balik"; kink = [int]($j * 100); top = [int]($top * 100); t95 = [int]($last - $r.marks[1]) }; "{0,-18} peak {1:N0}%  kink {2:N0}%  back after {3:N0} ms" -f "$($s[0]) balik", ($top * 100), ($j * 100), ($last - $r.marks[1]) }
      Start-Sleep -Milliseconds 300
    }
  }
  function Fx($name) { Start-Sleep -Milliseconds 900; $f = @((State).fx_ms); $d = @(); for ($i = 1; $i -lt $f.Count; $i++) { $d += $f[$i] - $f[$i - 1] }; $d = @($d | sort); if ($d.Count) { "$name : $($f.Count) frames, $([int]$f[-1]) ms, median $([math]::Round($d[$d.Count/2],1)), worst $([math]::Round($d[-1],1)) ms"; $script:rows += [pscustomobject]@{ name = $name; t95 = [int]$f[-1]; frames = $f.Count; gap = [math]::Round($d[-1], 1) } } }
  if (!$Only -or $Only -match 'slide') { [G]::Cmd('goto 2'); Fx 'slide 1-2'; [G]::Cmd('goto 1'); Fx 'slide 2-1' }
} catch { "$_" } finally { foreach ($k in 0xA4, 9) { [G]::K($k, $true) }; [G]::Drop($back); $rows | ConvertTo-Json | Out-File "$Out\gerak.json" -Encoding utf8; Finish }
