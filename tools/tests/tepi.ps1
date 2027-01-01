# An app stretched over the whole screen (not maximized) is no film: the screen edges still bring the
# Dock and the Notch. The same window without its frame is one, and then the Dock stays away. About 20 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type 'using System;using System.Runtime.InteropServices;public class TP{[DllImport("user32")]public static extern IntPtr GetWindowLongPtrW(IntPtr h,int i);[DllImport("user32")]public static extern IntPtr SetWindowLongPtrW(IntPtr h,int i,IntPtr v);[DllImport("user32")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);[DllImport("user32")]public static extern bool IsZoomed(IntPtr h);}'
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
function Go($x, $y) { if ([G]::Person()) { throw 'STOP a person is back' }; [W]::SetCursorPos($x, $y) | Out-Null }
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"smart_dodge","notch_visibility":"smart_dodge","notifications":false,"show_music":false,"language":"en"}'
try {
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $mid = [int]($s.Width / 2)
  function Edges($want, $name) {
    Go $mid ([int]($s.Height / 2)); Start-Sleep -Milliseconds 1500
    $a = State; Check "$name`: both are away" (!$a.dock.show -and !$a.notch.show) "dock $($a.dock.show) notch $($a.notch.show)"
    Go $mid ($s.Height - 1); Start-Sleep -Milliseconds 700; $d = (State).dock.show; Check "$name`: bottom edge, Dock $want" ($d -eq $want) $d
    Go $mid ([int]($s.Height / 2)); Start-Sleep -Milliseconds 1200
    if (!$want) { return } # the Notch has always come over a film when asked for
    Go $mid 0; Start-Sleep -Milliseconds 700; $n = (State).notch.show; Check "$name`: top edge, Notch $want" ($n -eq $want) $n }
  Focus $C; [void][TP]::SetWindowPos($C, 0, -12, -2, $s.Width + 24, $s.Height + 16, 0x14); Start-Sleep -Milliseconds 400
  Check 'the app covers the screen and is not maximized' (![TP]::IsZoomed($C) -and (Fg) -eq $C) (Frame $C)
  Edges $true 'app'
  $st = [TP]::GetWindowLongPtrW($C, -16).ToInt64() -band (-bnot 0xC40000)
  [void][TP]::SetWindowLongPtrW($C, -16, [IntPtr]$st); [void][TP]::SetWindowPos($C, 0, 0, 0, $s.Width, $s.Height, 0x34)
  Focus $C; Start-Sleep -Milliseconds 400; Edges $false 'film'
} catch { "$_"; Check 'ran to the end' $false "$_" } finally { Finish }
