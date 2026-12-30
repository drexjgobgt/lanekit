# The quick buttons of the user, and how the Notch changes shape. About 40 s.
# Wi-Fi and Bluetooth are not in the panel here, and an app under test cannot switch them.
# Everything is read back from the state, the saved settings, or Windows. The volume is put back.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class At{public struct PT{public int x,y;}[DllImport("user32")]static extern IntPtr WindowFromPoint(PT p);[DllImport("user32")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);public static uint Pid(int x,int y){PT p;p.x=x;p.y=y;uint i;GetWindowThreadProcessId(WindowFromPoint(p),out i);return i;}[DllImport("user32")]public static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);}'
function Conf { Get-Content "$Out\LaneKit\config.json" -Raw | ConvertFrom-Json }
function Spot($n) { $r = (State).notch.cc.$n; if ($r) { , @([int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2), $r[0], $r[1], $r[2], $r[3]) } }
function Go($x, $y) { [void][W]::SetCursorPos($x, $y); [W]::Move($x, $y) }
# never press on somebody else's window
function Ours($x, $y) { Until { [At]::Pid($x, $y) -eq $lk.Id } 900 }
function Tap($x, $y) { Go $x $y; if (Ours $x $y) { Start-Sleep -Milliseconds 60; [At]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 40; [At]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 60 } else { "  not ours at $x $y" } }
function Press($n) { $s = Spot $n; if ($s) { Tap $s[0] $s[1] } else { "  no $n on the screen" } }
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","notifications":false,"show_music":false,"animations":"on","language":"id","color_mode":"dark","quick_buttons":["files","search"]}'
try {
  Start-Sleep -Milliseconds 1200
  # ---- the bar
  $n = (State).notch.rest; $w0 = $n[2] - $n[0]; Cmd 'set show_cpu false'; Cmd 'set show_ram false'
  Check 'the Notch is as wide as what is in it' (Until { $m = (State).notch.rest; ($m[2] - $m[0]) -lt $w0 - 60 }) "$w0 -> $((State).notch.rest[2] - (State).notch.rest[0]) px"
  Cmd 'set notch_size "wide"'; Check 'the wide style is always the same width' (Until { $m = (State).notch.rest; ($m[2] - $m[0]) -eq 495 }); Cmd 'set notch_size "fit"'
  Cmd 'set notch_shape "island"'; Start-Sleep -Milliseconds 400; $p = (State).notch.rest; $x = [int](($p[0] + $p[2]) / 2); Tap $x 18; Check 'the island opens the panel too' (Until { (State).notch.panel }); Start-Sleep -Milliseconds 400; Cmd 'win'; [void](Until { -not (State).notch.panel }); Cmd 'set notch_shape "notch"'; Start-Sleep -Milliseconds 500
  Cmd 'goto 2'; Check 'a new desktop shows itself in the Notch' (Until { (State).notch.hud -eq 'Desktop' } 2500); Cmd 'goto 1'; Start-Sleep -Milliseconds 900; Check 'and the message leaves again' (Until { -not (State).notch.hud } 4000)
  Cmd 'goto 2'; [void](Until { (State).notch.hud -eq 'Desktop' } 2500); Start-Sleep -Milliseconds 300; Tap 960 14; Check 'a click opens the panel also while a message is shown' (Until { (State).notch.panel }); Start-Sleep -Milliseconds 500; Cmd 'win'; [void](Until { -not (State).notch.panel }); Cmd 'goto 1'; Start-Sleep -Milliseconds 900; [void](Until { -not (State).notch.hud } 4000)
  # ---- the quick buttons
  Tap 960 14; [void](Until { (State).notch.panel }); Start-Sleep -Milliseconds 500; $want = 'files', 'search', 'night', 'dashboard', 'wallpaper', 'settings', 'timer', 'game'
  Check 'the buttons of the user, filled up with the usual ones' (@($want | ? { Spot $_ }).Count -eq 8 -and -not (Spot 'capture'))
  Cmd ('set quick_buttons ' + ('["apps","mission","search","cheat","dark","draw","running","sound"]' -replace '"', '\"')); Check 'other buttons take their place at once' (Until { (Spot 'apps') -and (Spot 'sound') -and -not (Spot 'files') }); Start-Sleep -Milliseconds 300; [W]::Screen(280, 0, 1360, 1000, "$Out\done.png")
  foreach ($b in @('Apps', 'apps'), @('Mission', 'mission'), @('Search', 'search'), @('Cheat', 'cheat')) {
    if (-not (State).notch.panel) { Tap 960 14; [void](Until { (State).notch.panel }) }; Start-Sleep -Milliseconds 450; Press $b[1]; $ok = Until { "$((State).overlay)" -like "$($b[0])*" }; Cmd 'escape'; Check "button opens $($b[0])" ($ok -and (Until { -not (State).overlay })); Start-Sleep -Milliseconds 300 }
  Tap 960 14; [void](Until { (State).notch.panel }); Start-Sleep -Milliseconds 500
  # a page in the middle of its way is turned round
  $bad = 0; 1..4 | % { Press 'power'; Start-Sleep -Milliseconds (40 * $_); Press 'back'; Start-Sleep -Milliseconds 450; if ((State).notch.page) { $script:bad++; Press 'back'; Start-Sleep -Milliseconds 400 } }; Check 'a page closed half way ends closed' ($bad -eq 0) "$bad of 4 wrong"
  Cmd 'win'; Check 'Win closes the panel' (Until { -not (State).notch.panel })
} finally { foreach ($k in 4) { [At]::mouse_event($k, 0, 0, 0, 0) }; Finish }
