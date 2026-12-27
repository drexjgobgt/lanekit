# Uses the Dock with the mouse: click, minimise, bring back, reorder, menu, side positions. About 35 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class DK{public struct PT{public int x,y;} [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p); public struct LI{public uint n,t;} [DllImport("user32")] static extern bool GetLastInputInfo(ref LI l); [DllImport("kernel32")] static extern uint GetTickCount(); public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;} public static uint At(int x,int y){PT p;p.x=x;p.y=y;uint i;GetWindowThreadProcessId(WindowFromPoint(p),out i);return i;}}'
# goes to the icon first, then follows it: icons move while they grow. Clicks only on LaneKit itself.
$script:pushed = 0
function Go($x, $y) {
  for ($try = 0; $try -lt 4; $try++) {
    # a real pointer travels; jumping to the very same pixel twice sends no move at all
    [W]::Move($x, $y); Start-Sleep -Milliseconds 250; foreach ($d in 6, 4, 2, 0) { [W]::Move($x - $d, $y); Start-Sleep -Milliseconds 25 }; $q = New-Object Drawing.Point; [void][W]::GetCursorPos([ref]$q)
    if ([Math]::Abs($q.X - $x) + [Math]::Abs($q.Y - $y) -le 4) { $ok = Until { [DK]::At($x, $y) -eq $lk.Id } 800; if (-not $ok) { Write-Host "   $x,$y is not LaneKit" }; return $ok }
    $script:pushed++
  }
  $false
}
function Mid($i) { $q = @((State).dock.icons)[$i]; @([int](($q[0] + $q[2]) / 2), [int](($q[1] + $q[3]) / 2)) }
function Tap($i, $right = $false) { $m = Mid $i; if (-not (Go $m[0] $m[1])) { return }; $d, $u = $(if ($right) { 8, 16 } else { 2, 4 }); [W]::mouse_event($d, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [W]::mouse_event($u, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 200 }
function Away { [W]::Move(960, 420); Start-Sleep -Milliseconds 350 }
function Conf { Get-Content "$Out\LaneKit\config.json" -Raw | ConvertFrom-Json }
function Pins { ((Conf).pinned | % name) -join ' ' }
# wait until nobody touches the PC
if (-not (Until { [DK]::Quiet() -gt 25000 } 480000)) { 'NOT RUN: the PC stayed in use'; return }
Begin '{"onboarded":true,"language":"id","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","pinned":[{"name":"Satu","command":"C:\\none\\satu.exe"},{"name":"Dua","command":"C:\\none\\dua.exe"},{"name":"Tiga","command":"C:\\none\\tiga.exe"}]}'
try {
  Start-Sleep -Milliseconds 1200; $n = @((State).dock.icons).Count; Check 'launcher, 3 pins, 1 running app, settings, arrow, bin' ($n -eq 8) "$n icons"
  Tap 0; Check 'first icon opens the App Grid' (Until { "$((State).overlay)" -like 'Apps*' }); Cmd 'escape'; [void](Until { -not (State).overlay }); Away
  Focus $A; $seen = @(); 1..3 | % { Tap 4; Start-Sleep -Milliseconds 250; $seen += "$(Fg)"; Away }
  Check 'clicks go through the three windows' (@($seen | sort -Unique).Count -eq 3) ($seen -join ' ')
  Check 'the Dock never takes the focus' (-not ([W]::List($lk.Id) -match "^$(Fg)\|"))
  # drag the first pin past the third
  $a1 = Mid 1; $b1 = Mid 3; if (Go $a1[0] $a1[1]) { [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); 1..12 | % { [W]::Move([int]($a1[0] + ($b1[0] - $a1[0]) * $_ / 12), $a1[1]); Start-Sleep -Milliseconds 25 }; Start-Sleep -Milliseconds 200; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
  Check 'dragging a pin changes the order' (Until { (Pins) -eq 'Dua Tiga Satu' }) (Pins); Away
  # menu of the running app: keep it in the Dock
  Tap 4 $true; $m = Mid 4; $y = (State).dock.rest[1] - 30
  if (Go ($m[0] + 80) $y) { [W]::Click($m[0] + 80, $y) }; Check 'menu: keep in Dock' (Until { @((Conf).pinned).Count -eq 4 }) (Pins); Away
  # one window: click minimises, click brings back, and it is fetched from another desktop
  Cmd "close $B"; Cmd "close $C"; [void](Until { @((State).windows).Count -eq 1 }); Focus $A
  Tap 4; Check 'click on the active app minimises it' (Until { [W]::IsIconic($A) }); Start-Sleep -Milliseconds 500; Tap 4; Check 'click brings it back' (Until { -not [W]::IsIconic($A) -and (Fg) -eq $A }); Away; Start-Sleep -Milliseconds 400
  Cmd 'set dock_all_desktops true'; Cmd 'goto 2'; [void](Until { -not [W]::IsWindowVisible($A) }); Start-Sleep -Milliseconds 700; Tap 4
  Check 'click reaches a window on another desktop' (Until { [W]::IsWindowVisible($A) -and (Fg) -eq $A }) "desktop $((State).desktop)"; Away; Cmd 'goto 1'; Start-Sleep -Milliseconds 700
  # Alt+F
  Focus $A; $f0 = Frame $A; $f = @(); 1..4 | % { Keys 0xA4, 0x46; Start-Sleep -Milliseconds 550; $f += Frame $A }; Check 'Alt+F changes the size' ($f[0] -ne $f0) "$f0 -> $($f -join ' | ')"
  foreach ($p in 'left', 'right') {
    Cmd "set dock_position $p"; Start-Sleep -Milliseconds 1200; $r = (State).dock.rest; $edge = if ($p -eq 'left') { $r[0] -lt 40 } else { $r[2] -gt 1880 }
    Tap 0; $ok = Until { "$((State).overlay)" -like 'Apps*' }; Cmd 'escape'; [void](Until { -not (State).overlay }); Away
    Check "Dock on the $p works" ($edge -and ($r[3] - $r[1]) -gt ($r[2] - $r[0]) -and $ok) ($r -join ',')
  }
} finally { "cursor moved by someone else: $pushed times"; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Finish }
