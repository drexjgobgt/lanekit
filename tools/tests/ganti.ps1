# The mouse in the Alt+Tab list, and LaneKit taking the place of Windows' own Task View
# and Start when Windows opens them because LaneKit did not hear the keys. The keys marked
# "hidden" are passed over by the hook, the way it is with an administrator window in front.
param([string]$Exe, [string]$Out, [int]$Each = 5)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type @'
using System;using System.Text;using System.Runtime.InteropServices;
public class GN{[DllImport("user32")]static extern void keybd_event(byte v,byte s,uint f,IntPtr e);[DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32")]static extern IntPtr GetForegroundWindow();
 static IntPtr M=new IntPtr(0x4C4B1701);
 public static void Hidden(byte v,bool up){keybd_event(v,0,up?2u:0u,M);}
 public static void Left(bool up){mouse_event(up?4u:2u,0,0,0,IntPtr.Zero);}
 public static string Front(){var s=new StringBuilder(99);GetClassName(GetForegroundWindow(),s,99);return s.ToString();}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","reveal_mode":"win_key","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark"}'
$ALT = 0xA4; $TAB = 9; $META = 0x5B; $ESC = 0x1B
function Tap($k) { [G]::K($k, $false); Start-Sleep -Milliseconds 25; [G]::K($k, $true) }
function List { [G]::K($ALT, $false); Start-Sleep -Milliseconds 20; Tap $TAB; [void](Until { $s = State; $s.overlay -eq 'Switcher' -and $s.placed } 900); Start-Sleep -Milliseconds 120 }
function Gone { Until { $s = State; -not $s.overlay -and -not $s.placed } 1500 }
function Native { [GN]::Front() -in 'XamlExplorerHostIslandWindow', 'Windows.UI.Core.CoreWindow' }
$y = 540
try {
  # where are the cards? move along the row and ask what is marked
  [W]::Move(1750, 760); Focus $A; List
  $at = @{}; foreach ($x in (300..1620 | ? { $_ % 60 -eq 0 })) { [W]::Move($x, $y); Start-Sleep -Milliseconds 45; $n = (State).sel; if (-not $at.ContainsKey([int]$n)) { $at[[int]$n] = @() }; $at[[int]$n] += $x }
  $mid = @{}; foreach ($k in $at.Keys) { $v = @($at[$k]); $mid[$k] = $v[[int][Math]::Floor($v.Count / 2)] }
  Check 'moving over the cards marks each of them' ($mid.Count -eq 3) (($mid.GetEnumerator() | sort Name | % { "$($_.Name)@$($_.Value)" }) -join ' ')
  Tap $ESC; [G]::K($ALT, $true); [void](Gone)
  $order = 1, 2, 0
  $good = 0; $why = @()
  for ($i = 0; $i -lt $Each; $i++) {
    if ([G]::Person()) { throw 'STOP a person is back' }
    [W]::Move(1750, 760); Focus $A; $want = $order[$i % 3]
    List; [W]::Move($mid[$want], $y); Start-Sleep -Milliseconds 90; [GN]::Left($false); Start-Sleep -Milliseconds 40; [GN]::Left($true)
    $ok = Gone; Start-Sleep -Milliseconds 80; $f = Fg; $held = $f; [G]::K($ALT, $true); Start-Sleep -Milliseconds 250
    $title = ((State).windows | ? { $_.hwnd -eq [int64](Fg) }).title
    if ($ok -and (Fg) -eq $held -and $title -and (($want -eq 0) -eq ((Fg) -eq $A))) { $good++ } else { $why += "$want->$title gone=$ok same=$((Fg) -eq $held)" }
  }
  Check 'a click on a card goes to that window at once' ($good -eq $Each) "$good of $Each $($why -join '; ')"
  $good = 0
  for ($i = 0; $i -lt 3; $i++) { [W]::Move(1750, 760); Focus $A; List; [W]::Move(960, 60); Start-Sleep -Milliseconds 60; [GN]::Left($false); [GN]::Left($true); $ok = Gone; [G]::K($ALT, $true); Start-Sleep -Milliseconds 250; if ($ok -and (Fg) -eq $A) { $good++ } }
  Check 'a click beside the list closes it and changes nothing' ($good -eq 3) "$good of 3"
  [W]::Move($mid[0], $y); Focus $A; List; $s = (State).sel; [G]::K($ALT, $true); [void](Gone); Start-Sleep -Milliseconds 100
  Check 'a pointer that rests on a card does not mark it' ($s -eq 1 -and (Fg) -ne $A) "marked $s"
  [W]::Move(1750, 760)

  foreach ($n in 'Win+Tab', 'Win') {
    $good = 0; $why = @(); $ms = @()
    for ($i = 0; $i -lt $Each; $i++) {
      if ([G]::Person()) { throw 'STOP a person is back' }
      Focus $A; Start-Sleep -Milliseconds 900; $t = [Diagnostics.Stopwatch]::StartNew()
      [GN]::Hidden($META, $false); if ($n -eq 'Win+Tab') { [GN]::Hidden($TAB, $false); [GN]::Hidden($TAB, $true) }; [GN]::Hidden($META, $true)
      if ($n -eq 'Win+Tab') {
        $a1 = Until { $s = State; $s.overlay -like 'Mission*' -and $s.placed } 2000; $ms += $t.ElapsedMilliseconds
        $tr = ''; $q = ''; while ($t.ElapsedMilliseconds -lt 1500) { $c = [GN]::Front(); if ($c -ne $q) { $tr += " $($t.ElapsedMilliseconds):$c"; $q = $c }; Start-Sleep -Milliseconds 10 }; $s = State; $stay = $s.overlay -like 'Mission*' -and -not (Native)
        Tap $ESC; $end = Gone; Start-Sleep -Milliseconds 200; $back = (Fg) -eq $A
      } else {
        $a1 = Until { (State).dock.show } 2000; $ms += $t.ElapsedMilliseconds
        Start-Sleep -Milliseconds 400; $stay = -not (Native) -and (State).dock.show
        [G]::K($META, $false); Start-Sleep -Milliseconds 30; [G]::K($META, $true); $end = Until { -not (State).dock.show } 2500; $back = (Fg) -eq $A
      }
      if ($a1 -and $stay -and $end -and $back) { $good++ } else { $why += "ov=$($s.overlay) placed=$($s.placed) opened=$a1 stays=$stay closed=$end back=$back front=$([GN]::Front())$tr" }
    }
    Check "Windows opened its own view for $n -> LaneKit's takes the place" ($good -eq $Each) "$good of $Each, $([int](($ms | measure -Average).Average)) ms $($why -join '; ')"
  }
  # the way round: a native view that somebody asked for stays
  Focus $A; [G]::K(0xA2, $false); [G]::K($ESC, $false); [G]::K($ESC, $true); [G]::K(0xA2, $true); Start-Sleep -Milliseconds 900
  Check 'Ctrl+Esc still opens the real Start' (Native) ([GN]::Front()); [GN]::Hidden($ESC, $false); [GN]::Hidden($ESC, $true); Start-Sleep -Milliseconds 400
  Focus $A; [GN]::Hidden(0x12, $false); [GN]::Hidden($TAB, $false); [GN]::Hidden($TAB, $true); Start-Sleep -Milliseconds 600; $n = Native; $o = (State).overlay
  [GN]::Hidden($ESC, $false); [GN]::Hidden($ESC, $true); [GN]::Hidden(0x12, $true); Start-Sleep -Milliseconds 400
  Check "Windows' own Alt+Tab is left alone" ($n -and -not $o) "native=$n overlay=$o"
} catch { "$_" } finally { foreach ($k in $ALT, $META, $TAB, 0xA2) { [G]::K($k, $true) }; [GN]::Left($true); (State).keys | Out-File "$Out\diary.txt"; Finish }
