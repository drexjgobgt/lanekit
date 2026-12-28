# The pointer glides along the Dock at an even pace, with and without the list of running apps open.
# Every picture of the screen must then differ from the one before. About 25 s.
param([string]$Exe, [string]$Out, [int]$Each = 3)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition ((Get-Content "$PSScriptRoot\gerak.cs" -Raw) + @'
public class SU{public static double[] Of(G.Rec r,double a,double b){double last=a;int same=0,n=0;var g=new List<double>();for(int i=1;i<r.t.Count;i++){if(r.t[i]<a||r.t[i]>b)continue;n++;var p=r.f[i];var q=r.f[i-1];bool d=false;for(int k=0;k<p.Length;k++)if(Math.Abs(p[k]-q[k])>3){d=true;break;}if(d){g.Add(r.t[i]-last);last=r.t[i];}else same++;}g.Sort();return new double[]{n,same,g.Count==0?-1:g[g.Count/2],g.Count==0?-1:g[(int)(g.Count*.95)],g.Count==0?-1:g[g.Count-1]};}}
'@)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark"}'
$back = [G]::Back(); Start-Sleep -Milliseconds 700
try {
  $d = (State).dock.rest; $y = [int](($d[1] + $d[3]) / 2); $l = $d[0] + 40; $r = $d[2] - 40; $n = 180
  $go = (0..$n | % { [int]($l + ($r - $l) * $_ / $n) }) -join ','; $re = ($n..0 | % { [int]($l + ($r - $l) * $_ / $n) }) -join ','
  [G]::Line(($d[0] - 60), $y, ($d[2] - $d[0] + 120), 2)
  foreach ($open in $false, $true) {
    $all = @()
    for ($i = 0; $i -lt $Each; $i++) {
      if ([G]::Person()) { throw 'STOP a person is back' }
      [G]::Act("m:$l,$y"); if ($open) { Cmd 'tray'; [void](Until { (State).overlay -eq 'Tray' } 1500) }; Start-Sleep -Milliseconds 900
      $p0 = (State).paints; $rec = [G]::Run(2150, @(100.0), @("l:$y,$(if ($i % 2) { $re } else { $go })")); $p1 = (State).paints
      $all += , ([SU]::Of($rec, $rec.marks[0] + 150, $rec.marks[0] + 1700)); $paint = "dock $($p1[0] - $p0[0]) notch $($p1[1] - $p0[1]) overlay $($p1[2] - $p0[2])"
      if ($open) { Cmd 'escape'; [void](Until { -not (State).placed } 1500) }
      [G]::Act("m:960,300"); Start-Sleep -Milliseconds 300
    }
    $all | % { "{0,-6} pictures {1,3}  repeated {2,3}  gap median {3,5:N1}  95% {4,5:N1}  worst {5,5:N1} ms" -f $(if ($open) { 'open' } else { 'closed' }), $_[0], $_[1], $_[2], $_[3], $_[4] }; "       paints in the last one: $paint"
  }
} catch { "$_" } finally { [G]::Drop($back); Finish }
