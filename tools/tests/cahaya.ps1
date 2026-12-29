# The light of the hour, live. LaneKit's clock runs 240 times as fast from 16.8 on (LANEKIT_HOUR), so an
# evening passes in half a minute: the desktop is really painted again, darker each time, Notch and Dock
# change with it, and a wallpaper chosen in Windows is left alone. Then the string on the edge of the Notch.
# Uses the mouse for the last part. About 60 s. The wallpaper and its place are put back.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
function Wall { (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper }
function Light($f) { $b = New-Object Drawing.Bitmap $f; $s = New-Object Drawing.Bitmap $b, 16, 9; $n = 0; foreach ($x in 0..15) { foreach ($y in 0..8) { $n += $s.GetPixel($x, $y).GetBrightness() } }; $s.Dispose(); $b.Dispose(); [Math]::Round($n / 144, 3) }
function Look($n) { [W]::Screen(560, 0, 800, 60, "$Out\notch$n.png"); [W]::Screen(300, 900, 1300, 180, "$Out\dock$n.png") }
$was = Wall; $dir = "$Out\LaneKit\wallpapers"; "wallpaper before: $was"
$cfg = '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notch_visibility":"always","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark","wallpaper_enabled":true,"wallpaper_transition":"none","current_wallpaper":"KEY"}' -replace 'KEY', [regex]::Match((Get-Content "$PSScriptRoot\..\..\app\src\anime.rs" -Raw), 'NAMES[^=]*=\s*(?:&?\[)\s*\("([^"]+)"').Groups[1].Value
$env:LANEKIT_HOUR = '16.8x240'
[G]::Listen(); $back = $null
try {
  Begin $cfg
  Start-Sleep 5; Check 'a wallpaper that is not ours is left alone' ((Wall) -eq $was)
  # now one of ours lies there
  New-Item -ItemType Directory -Force $dir | Out-Null; (New-Object Drawing.Bitmap 64, 36).Save("$dir\anime-0-1x1.png"); [void][WP]::SystemParametersInfo(20, 0, "$dir\anime-0-1x1.png", 3)
  $lk.Refresh(); $cpu = $lk.TotalProcessorTime.TotalSeconds; $t = [Diagnostics.Stopwatch]::StartNew(); $list = @(); $last = ''; $k = 0
  [G]::Act('m:960,500')
  while ($t.Elapsed.TotalSeconds -lt 30) { $w = Wall; $at = "$w $((Get-Item $w -ErrorAction SilentlyContinue).LastWriteTime.Ticks)"
    if ($at -ne $last -and $w -match 'hour-[ab]\.png$') { Start-Sleep -Milliseconds 150; $last = "$w $((Get-Item $w).LastWriteTime.Ticks)"; $l = Light $w; $list += [pscustomobject]@{ hour = 16.8 + ($t.Elapsed.TotalSeconds + 7) / 15; file = Split-Path $w -Leaf; light = $l }; if ($k -in 0, 4, 8) { Look $k }; $k++ }
    Start-Sleep -Milliseconds 100 }
  $lk.Refresh(); $cpu = $lk.TotalProcessorTime.TotalSeconds - $cpu; Look 'end'
  $list | % { '   {0:N1} h {1} light {2}' -f $_.hour, $_.file, $_.light }
  Check 'the desktop is painted again as the evening goes on' ($list.Count -ge 4) "$($list.Count) times, $([Math]::Round($cpu / [Math]::Max(1, $list.Count), 2)) s of CPU each, everything counted"
  Check 'and it gets darker' ($list[0].light - $list[-1].light -gt 0.1) "$($list[0].light) to $($list[-1].light)"
  $n = 0.0; for ($i = 1; $i -lt $list.Count; $i++) { $n = [Math]::Max($n, [Math]::Abs($list[$i].light - $list[$i - 1].light) / ($list[$i].hour - $list[$i - 1].hour) / 12) }; Check 'in small steps' ($n -gt 0 -and $n -lt 0.08) "at most $([Math]::Round($n, 3)) in five minutes"
  # ---- the string
  $back = [G]::Back(); $r = (State).notch.rest; [G]::Act('m:960,500'); Start-Sleep -Milliseconds 1500
  function Swing { $q = [G]::Run(2600, [double[]](300, 520), [string[]]("p:960,300,960,$($r[1] + 6),160", 'p:960,8,960,400,160')); $o = [G]::Last($q, 0); "$([int]$o[0]) ms, $([int]$o[1]) pictures"; $script:n = $o }
  [G]::Line([int]$r[0] - 40, [int]$r[3] - 4, [int]($r[2] - $r[0]) + 80, 14)
  $s = Swing; $on = $n; Check 'a pointer that brushes the Notch makes the light swing' ($on[1] -gt 8) $s
  Check 'and it comes to rest' ($on[0] -lt 2500) $s
  Cmd 'set daylight_shell false'; Start-Sleep -Milliseconds 700; Look 'off'; $s = Swing; Check 'switched off there is less to move' ($n[1] -le $on[1]) $s
} catch { "$_ $($_.ScriptStackTrace)" } finally { if ($back) { [G]::Drop($back) }; Finish; [void][WP]::SystemParametersInfo(20, 0, $was, 3); $env:LANEKIT_HOUR = $null; "wallpaper now: $(Wall)" }
