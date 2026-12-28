# Presses beside the open Control Center, from 0 ms to 80 ms long. Whether it closed is read from the
# screen, whether the press arrived from the window below. About 50 s.
param([string]$Exe, [string]$Out, [int]$Each = 6)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type @'
using System;using System.Diagnostics;using System.Threading;using System.Runtime.InteropServices;
public class KL{[DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);[DllImport("user32")]static extern IntPtr GetDC(IntPtr h);[DllImport("gdi32")]static extern uint GetPixel(IntPtr d,int x,int y);static IntPtr sc=GetDC(IntPtr.Zero);
 public static void Press(bool right,int ms){mouse_event(right?8u:2u,0,0,0,IntPtr.Zero);var w=Stopwatch.StartNew();while(w.Elapsed.TotalMilliseconds<ms)Thread.Sleep(0);mouse_event(right?16u:4u,0,0,0,IntPtr.Zero);}
 // the plain blue of the window below
 public static bool Bare(int x,int y){uint c=GetPixel(sc,x,y);return Math.Abs((int)(c&255)-38)<4&&Math.Abs((int)((c>>8)&255)-70)<4&&Math.Abs((int)((c>>16)&255)-120)<4;}
 public static double Wait(int x,int y,bool bare,int ms){var w=Stopwatch.StartNew();while(w.ElapsedMilliseconds<ms){if(Bare(x,y)==bare)return w.Elapsed.TotalMilliseconds;Thread.Sleep(4);}return -1;}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark"}'
$back = [G]::Back(); [G]::Count($back); Start-Sleep -Milliseconds 700
$px = 960, 420
function Open { [G]::Cmd('control_center'); [KL]::Wait($px[0], $px[1], $false, 1000) -ge 0 }
function Shut { if (-not [KL]::Bare($px[0], $px[1])) { [G]::Cmd('control_center'); [void][KL]::Wait($px[0], $px[1], $true, 1500) }; Start-Sleep -Milliseconds 80 }
try {
  foreach ($right in $false, $true) { foreach ($ms in 0, 2, 10, 30, 80) {
    if ([G]::Person()) { throw 'STOP a person is back' }
    $shut = 0; $times = @()
    for ($i = 0; $i -lt $Each; $i++) { [void](Open); Start-Sleep -Milliseconds (420 + 7 * $i); [W]::Move(1650 + 5 * $i, 700); Start-Sleep -Milliseconds 30; [KL]::Press($right, $ms); $t = [KL]::Wait($px[0], $px[1], $true, 700); if ($t -ge 0) { $shut++; $times += $t }; Shut }
    Check "$(if ($right) { 'right' } else { 'left' }) press of $ms ms beside the panel closes it" ($shut -eq $Each) "$shut of $Each, $([int](($times | measure -Average).Average)) ms"
  } }
  [void](Open); Start-Sleep -Milliseconds 100; [W]::Move(1650, 700); [KL]::Press($false, 5); $t = [KL]::Wait($px[0], $px[1], $true, 900); Start-Sleep -Milliseconds 300; Check 'a press beside it 100 ms after opening closes it' ($t -ge 0 -and [KL]::Bare($px[0], $px[1])); Shut
  [void](Open); Start-Sleep -Milliseconds 500; $r = (State).notch.live; [W]::Move($r[0] + 10, $r[3] - 5); Start-Sleep -Milliseconds 60; [KL]::Press($false, 20); Start-Sleep -Milliseconds 500; Check 'a press on the panel itself leaves it open' (-not [KL]::Bare($px[0], $px[1])); Shut
  [void](Open); Start-Sleep -Milliseconds 500; [W]::Move(1650, 700); [G]::K(0xA2, $false); [G]::K(0xA4, $false); Start-Sleep -Milliseconds 60; [G]::K(0xA4, $true); [G]::K(0xA2, $true); Start-Sleep -Milliseconds 60; if (-not [KL]::Bare($px[0], $px[1])) { [KL]::Press($false, 2) }; Check 'still so after Alt was held and let go' ([KL]::Wait($px[0], $px[1], $true, 800) -ge 0); Shut
  # a click on the bar opens it and does not close it again
  [W]::Move(962, 14); Start-Sleep -Milliseconds 300; [KL]::Press($false, 30); Start-Sleep -Milliseconds 700; Check 'a click on the bar opens it and it stays' (-not [KL]::Bare($px[0], $px[1])); Shut
  Check 'every press reached the window below' ([G]::Hits -ge 10 * $Each) "$([G]::Hits) presses"
} catch { "$_" } finally { foreach ($k in 0xA4, 0xA2) { [G]::K($k, $true) }; [G]::Drop($back); Finish }
