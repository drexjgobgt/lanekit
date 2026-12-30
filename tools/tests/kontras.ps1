# Can the panel be read over anything? White, black and a loud pattern behind it, dark and light theme.
# Small letters are measured on the real screen against the glass around them. About 40 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Collections.Generic;using System.Linq;
public class Ko{ static double L(Color c){Func<double,double> f=v=>{v/=255;return v<=0.03928?v/12.92:Math.Pow((v+0.055)/1.055,2.4);};return 0.2126*f(c.R)+0.7152*f(c.G)+0.0722*f(c.B);}
 // the ink is the 1 % furthest from the middle value, which is the ground
 public static double Of(string file,int x,int y,int w,int h){using(var b=new Bitmap(file)){var l=new List<double>();for(int j=y;j<y+h;j++)for(int i=x;i<x+w;i++)l.Add(L(b.GetPixel(i,j)));l.Sort();double g=l[l.Count/2],a=l[l.Count/100],z=l[l.Count-1-l.Count/100];Func<double,double> c=v=>(Math.Max(v,g)+0.05)/(Math.Min(v,g)+0.05);return Math.Max(c(a),c(z));}}
 public static void Loud(string f){using(var b=new Bitmap(1912,1078)){using(var g=Graphics.FromImage(b)){var c=new[]{Color.Yellow,Color.Blue,Color.White,Color.Black,Color.Red,Color.Lime};for(int y=0;y<6;y++)for(int x=0;x<9;x++)using(var s=new SolidBrush(c[(x*5+y*7+x*y)%6]))g.FillRectangle(s,x*220,y*190,220,190);}b.Save(f);}}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen(); [Ko]::Loud("$Out\loud.png")
foreach ($n in 'white', 'black') { $b = New-Object Drawing.Bitmap 1912, 1078; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::FromName($n)); $b.Save("$Out\$n.png"); $g.Dispose(); $b.Dispose() }
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","notifications":false,"show_music":false,"language":"en","color_mode":"dark","animations":"on"}'
# places in the design: small letters on the glass, on a card, on a button
$at = [ordered]@{ 'on the glass' = 395, 455, 250, 60; 'on a card' = 1340, 378, 280, 22; 'under a name' = 1059, 461, 110, 22; 'ring name' = 1335, 637, 34, 16; 'quick button' = 798, 716, 62, 22; 'footer' = 1322, 812, 100, 20 }
try {
  foreach ($mode in 'dark', 'light') { Cmd "set color_mode `"$mode`""; Start-Sleep -Milliseconds 500
    foreach ($n in 'white', 'black', 'loud') { if ([G]::Person()) { throw 'STOP a person is back' }
      $f = [G]::Back("$Out\$n.png"); [W]::Move(1800, 1000); Start-Sleep -Milliseconds 400; Cmd 'control_center'; Start-Sleep -Milliseconds 1700
      $r = (State).notch.live; $k = 1097.0 * 1.25 / 1428; $x0 = 960 - 1097 * 1.25 / 2; $y0 = $r[3] - 607.5 * 1.25; $p = "$Out\$mode-$n.png"; [W]::Screen(0, 0, 1920, 1080, $p)
      $c = $at.Keys | % { $q = $at[$_]; [pscustomobject]@{ n = $_; c = [Ko]::Of($p, [int]($x0 + ($q[0] - 286) * $k), [int]($y0 + ($q[1] - 87) * $k), [int]($q[2] * $k), [int]($q[3] * $k)) } }
      $low = $c | sort c | select -First 1; Check "$mode over $n`: small letters" ($low.c -ge 4.5) (($c | % { '{0} {1:N1}' -f $_.n, $_.c }) -join ', ')
      Cmd 'control_center'; Start-Sleep -Milliseconds 500; [G]::Drop($f) } }
} catch { "$_ $($_.ScriptStackTrace)" } finally { Finish }
