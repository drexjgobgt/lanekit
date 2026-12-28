# How long the Dock makes you wait: pointer at the edge until it is there, pointer gone until it is
# gone, icon growing, and how long an icon hops after a click. Read from the screen. About 60 s.
param([string]$Exe, [string]$Out, [int]$Rounds = 5)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
# two small programs: one shows a window after 400 ms, one only starts the other (like Steam or Discord do)
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"; $app = "$Out\lkapp.exe"; $stub = "$Out\lkstub.exe"
if (!(Test-Path $stub)) {
  'using System;using System.Drawing;using System.Windows.Forms;class P{[STAThread]static void Main(){System.Threading.Thread.Sleep(400);var f=new Form{Text="LKTEST-NEW",StartPosition=FormStartPosition.Manual,Bounds=new Rectangle(80,80,300,200)};var t=new Timer{Interval=20000};t.Tick+=(s,e)=>f.Close();t.Start();Application.Run(f);}}' | Out-File "$Out\a.cs" -Encoding ascii
  'class P{static void Main(){System.Diagnostics.Process.Start(System.IO.Path.Combine(System.AppDomain.CurrentDomain.BaseDirectory,"lkapp.exe"));}}' | Out-File "$Out\s.cs" -Encoding ascii
  & $csc -nologo -target:winexe "-out:$app" -r:System.Windows.Forms.dll -r:System.Drawing.dll "$Out\a.cs"; & $csc -nologo -target:winexe "-out:$stub" "$Out\s.cs"
}
$pins = @(@{ name = 'App'; command = $app }, @{ name = 'Stub'; command = $stub }, @{ name = 'Nothing'; command = "$env:WINDIR\System32\rundll32.exe" })
$c = @{ onboarded = $true; language = 'id'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; notch_visibility = 'hidden'; reveal_mode = 'edge_hover'; notifications = $false; show_music = $false; generic_icons = $true; pinned = $pins }
$rows = @()
function Med($v) { $v = @($v | sort); if ($v.Count) { $v[[int][Math]::Floor(($v.Count - 1) / 2)] } else { -1 } }
function Say($n, $first, $end) { $script:rows += [pscustomobject]@{ name = $n; first = [int](Med $first); end = [int](Med $end); min = [int]($end | sort | select -First 1); max = [int]($end | sort | select -Last 1); n = @($end).Count }; $r = $rows[-1]; "{0,-34} starts {1,4} ms, done {2,4} ms ({3} to {4}, n={5})" -f $n, $r.first, $r.end, $r.min, $r.max, $r.n }
Begin ($c | ConvertTo-Json -Compress -Depth 4)
$back = [G]::Back(); [W]::Move(960, 500); Start-Sleep -Milliseconds 1500
try {
  # between two icons, where only the glass is seen
  [G]::Cmd('dock'); Start-Sleep -Milliseconds 700; $ic = @((State).dock.icons); [G]::Cmd('dock'); Start-Sleep -Milliseconds 900
  $x = [int](($ic[3][2] + $ic[4][0]) / 2); $edge = [int]$ic[0][0]
  [G]::Line($x, 880, 2, 200); $a = @(); $a1 = @(); $b = @(); $b1 = @(); $y = $null
  1..$Rounds | % { if ([G]::Person()) { throw 'STOP a person is back' }
    $r = [G]::Run(2700, @(100, 1200), @("m:$edge,1079", 'm:960,500')); $p = [G]::Part($r, $r.marks[0], $r.marks[1] - 30, [ref]$y); $q = [G]::Part($r, $r.marks[1], 2690, [ref]$y)
    if ($p) { $a1 += $p[0]; $a += $p[1] }; if ($q) { $b1 += $q[0]; $b += $q[1] }; Start-Sleep -Milliseconds 300 }
  Say 'edge -> Dock there' $a1 $a; Say 'pointer leaves -> Dock gone' $b1 $b
  # icon grows and shrinks
  Cmd 'set reveal_mode always'; Start-Sleep -Milliseconds 900
  $m = @(1..3 | % { , @([int](($ic[$_][0] + $ic[$_][2]) / 2), [int](($ic[$_][1] + $ic[$_][3]) / 2)) })
  [G]::Line($m[1][0], 880, 2, 200); $a = @(); $a1 = @(); $b = @(); $b1 = @()
  1..$Rounds | % { if ([G]::Person()) { throw 'STOP a person is back' }
    $r = [G]::Run(1500, @(100, 800), @("m:$($m[1][0]),$($m[1][1])", 'm:960,500')); $p = [G]::Part($r, $r.marks[0], $r.marks[1] - 30, [ref]$y); $q = [G]::Part($r, $r.marks[1], 1490, [ref]$y)
    if ($p) { $a1 += $p[0]; $a += $p[1] }; if ($q) { $b1 += $q[0]; $b += $q[1] }; Start-Sleep -Milliseconds 200 }
  Say 'pointer on icon -> grown' $a1 $a; Say 'pointer off icon -> small' $b1 $b
  # hops
  foreach ($k in @(0, 'click -> hops end (own window)'), @(1, 'click -> hops end (other exe)'), @(2, 'click -> hops end (no window)')) {
    $q = $m[$k[0]]; [W]::Move($q[0], $q[1]); Start-Sleep -Milliseconds 600; if ([G]::Person()) { throw 'STOP a person is back' }
    [G]::Line($q[0], 880, 2, 170); $r = [G]::Run(6300, @(, 100), @(, "c:$($q[0]),$($q[1])")); $l = [G]::Last($r, $r.marks[0]); Say $k[1] 0 $l[0]
    [W]::Move(960, 500); Get-Process lkapp -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
} catch { "$_" } finally { Get-Process lkapp -ErrorAction SilentlyContinue | Stop-Process -Force; [G]::Drop($back); $rows | ConvertTo-Json | Out-File "$Out\lama.json" -Encoding utf8; Finish }
