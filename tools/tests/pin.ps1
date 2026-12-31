# The tab of a pinned window: follows it, fades it, lets it go, and Windows is as before after a
# quit and after a kill. -Apps fades Chrome, VS Code, Explorer, Terminal and VLC over a red sheet
# instead and compares colours. Stops when a person touches the PC.
param([string]$Exe, [string]$Out, [switch]$Apps, [string]$Only = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Collections.Generic;using System.Threading;using System.Diagnostics;using System.Runtime.InteropServices;
public class Pn{[StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}
[DllImport("user32")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32")]static extern int GetWindowLong(IntPtr h,int i);[DllImport("user32")]static extern int SetWindowLong(IntPtr h,int i,int v);[DllImport("user32")]static extern bool GetLayeredWindowAttributes(IntPtr h,out uint k,out byte a,out uint f);
[DllImport("user32")]static extern IntPtr GetWindow(IntPtr h,uint c);[DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);[DllImport("winmm")]static extern uint timeBeginPeriod(uint p);
public static bool Top(IntPtr h){return (GetWindowLong(h,-20)&8)!=0;}
/// percent, 100 without a layer
public static int Fade(IntPtr h){if((GetWindowLong(h,-20)&0x80000)==0)return 100;uint k,f;byte a;return GetLayeredWindowAttributes(h,out k,out a,out f)&&(f&2)!=0?(int)Math.Round(a/2.55):-1;}
public static bool Layer(IntPtr h){return (GetWindowLong(h,-20)&0x80000)!=0;}
/// is a above b in the pile
public static bool Above(IntPtr a,IntPtr b){for(var h=GetWindow(b,3);h!=IntPtr.Zero;h=GetWindow(h,3))if(h==a)return true;return false;}
/// Drag with the mouse and look at both windows all the time: how long the tab stays behind.
public static double[] Drag(IntPtr w,IntPtr tab,int x,int y,int ms){timeBeginPeriod(1);R a,b;GetWindowRect(w,out a);GetWindowRect(tab,out b);int ox=b.l-a.l,oy=b.t-a.t;bool go=true;var c=Stopwatch.StartNew();
 var wt=new List<double>();var wx=new List<int>();var wy=new List<int>();var tt=new List<double>();var tx=new List<int>();var ty=new List<int>();
 var th=new Thread(()=>{while(go){R p,q;GetWindowRect(w,out p);GetWindowRect(tab,out q);double t=c.Elapsed.TotalMilliseconds;int n=wx.Count;if(n==0||wx[n-1]!=p.l||wy[n-1]!=p.t){wt.Add(t);wx.Add(p.l);wy.Add(p.t);}n=tx.Count;if(n==0||tx[n-1]!=q.l||ty[n-1]!=q.t){tt.Add(t);tx.Add(q.l);ty.Add(q.t);}Thread.SpinWait(4000);}});th.Priority=ThreadPriority.Highest;th.Start();
 mouse_event(0x8001,(x*65536+32768)/1920,(y*65536+32768)/1080,0,IntPtr.Zero);Thread.Sleep(80);mouse_event(2,0,0,0,IntPtr.Zero);Thread.Sleep(60);double s=c.Elapsed.TotalMilliseconds;
 while(c.Elapsed.TotalMilliseconds-s<ms){double u=(c.Elapsed.TotalMilliseconds-s)/1000;int X=x+(int)(260*Math.Sin(u*4)),Y=y+(int)(110*Math.Sin(u*6.3));mouse_event(0x8001,(X*65536+32768)/1920,(Y*65536+32768)/1080,0,IntPtr.Zero);Thread.Sleep(8);}
 mouse_event(4,0,0,0,IntPtr.Zero);Thread.Sleep(250);go=false;th.Join();var late=new List<double>();int miss=0;
 for(int i=1;i<wx.Count;i++){bool ok=false;for(int j=0;j<tx.Count;j++)if(tt[j]>=wt[i]-1&&tx[j]==wx[i]+ox&&ty[j]==wy[i]+oy){late.Add(Math.Max(0,tt[j]-wt[i]));ok=true;break;}if(!ok)miss++;}
 late.Sort();GetWindowRect(w,out a);GetWindowRect(tab,out b);return new double[]{wx.Count,late.Count>0?late[late.Count/2]:-1,late.Count>0?late[(int)(late.Count*.95)]:-1,late.Count>0?late[late.Count-1]:-1,miss,Math.Abs(b.l-a.l-ox)+Math.Abs(b.t-a.t-oy)};}
public static double[] Mean(int x,int y,int w,int h){using(var m=new Bitmap(w,h)){using(var g=Graphics.FromImage(m))g.CopyFromScreen(x,y,0,0,m.Size);double r=0,q=0,b=0;int n=0;for(int j=0;j<h;j+=5)for(int i=0;i<w;i+=5){var c=m.GetPixel(i,j);r+=c.R;q+=c.G;b+=c.B;n++;}return new[]{Math.Round(r/n,1),Math.Round(q/n,1),Math.Round(b/n,1)};}}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen(); $WinSecs = 170
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":false,"show_music":false,"language":"id","color_mode":"dark","animations":"on"}'
function Calm { if ([G]::Person()) { throw 'STOP a person is back' } }
function Pin($h) { (State).pins | ? { $_.hwnd -eq [int64]$h } }
function Mid($r) { [int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2) }
function Go($p) { Calm; [G]::Act("m:$($p[0]),$($p[1])") }
function Mine($p) { $s = New-Object Text.StringBuilder 200; [void][W]::GetWindowText([G]::Root($p[0], $p[1]), $s, 200); "$s" -like 'LaneKit Pin*' }
function Press($p) { Go $p; if (-not (Until { Mine $p } 900)) { throw "not the tab at $p" }; Start-Sleep -Milliseconds 80; [W]::Click($p[0], $p[1]) }
function At($h, $x, $y, $w, $t) { [void][W]::SetWindowPos($h, [IntPtr]::Zero, $x, $y, $w, $t, 0x14) }
function Open($h) { $q = Pin $h; Go (Mid $q.live); [void](Until { (Pin $h).hover } 1500); Start-Sleep -Milliseconds 350; Pin $h }
function Look($r) { [Pn]::Mean($r[0] + 4, $r[1] + 4, $r[2] - $r[0] - 8, $r[3] - $r[1] - 8) }
function Lav($h) { $m = Look (Pin $h).live; $m[2] - $m[1] -gt 35 }
function Shot($h, $n) { $f = (Frame $h).Split(',') | % { [int]$_ }; $y = [Math]::Max(0, $f[1] - 70); [W]::Screen([Math]::Max(0, $f[0] - 20), $y, [Math]::Min(1900, $f[2] - $f[0] + 40), 240, "$Out\$n.png") }
function Keep($h, $k) { Focus $h; Keys $k }
$T = @(0xA4, 0x54); $Y = @(0xA4, 0xA0, 0x59)
try {
  if (-not $Apps) {
    $back = [G]::Back(); foreach ($h in $B, $C, $A) { [void][W]::SetForegroundWindow($h) }; [W]::SetCursorPos(1500, 800) | Out-Null
    At $A 400 260 800 460; At $B 700 420 800 460; At $C 1300 600 500 300; Keep $A $T
    Check 'Alt T pins it, the tab is there' ((Until { [Pn]::Top($A) -and (Pin $A).live }) -and (Until { Mine (Mid (Pin $A).live) } 100) -eq $false) "$((Pin $A).live -join ',')"; $q = Pin $A; $f = (Frame $A).Split(',') | % { [int]$_ }
    Check 'the tab stands on the edge, inside the ends' ([Math]::Abs($q.live[3] - $f[1]) -le 1 -and $q.live[2] -lt $f[2] -and $q.live[0] -gt $f[0]) "$($q.live -join ',') frame $($f -join ',')"; Start-Sleep -Milliseconds 300; Shot $A 'closed'; $m = Look $q.live; $o = Look @(($q.live[0] - 90), $q.live[1], ($q.live[0] - 50), $q.live[3]); Check 'on the screen it is lavender, and nothing lies beside it' ($m[2] -gt 170 -and $m[2] - $m[1] -gt 35 -and [Math]::Abs($o[2] - 120) -lt 25) "$m beside $o"
    Focus $B; Start-Sleep -Milliseconds 300; Check 'another window in front of it lies under it' ([Pn]::Above($A, $B) -and [Pn]::Above([IntPtr][int64]$q.tab, $A)) ; Calm
    $p0 = (State).paints; $d = [Pn]::Drag($A, [IntPtr][int64]$q.tab, 560, 275, 2600); Check 'dragged by the mouse the tab stays with it' ($d[0] -gt 60 -and $d[2] -lt 17 -and $d[5] -eq 0) ("{0} places, behind by {1:N1} ms median, {2:N1} in 95 of 100, {3:N1} worst, {4} passed over, at rest off by {5} px" -f [object[]]$d); $p1 = (State).paints; "     pictures meanwhile (Dock, Notch, overlay, tab, root): $((0..4 | % { $p1[$_] - $p0[$_] }) -join ' ')"
    At $A 400 260 800 460; Go @(1500, 900); Start-Sleep -Milliseconds 1500; $spot = Mid (Pin $A).live; [G]::Line(810, 240, 310, 2); $o = @(); $z = @(); $way = $null
    foreach ($i in 1..4) { Calm; $r = [G]::Run(1700, @(100, 900), @("m:$($spot[0]),$($spot[1])", 'm:1500,900')); $o += , [G]::Part($r, $r.marks[0], $r.marks[1] - 40, [ref]$way); [G]::Save("$Out\way$i.csv", $r, $way); $z += , [G]::Part($r, $r.marks[1], 1695, [ref]$way); Start-Sleep -Milliseconds 200 }
    $say = foreach ($p in $o, $z) { $p = @($p | ? { $_ }); 'delay {0:N0}, 95 % after {1:N0} ms, repeated {2}, biggest step {3:N0} %' -f ($p | % { $_[0] } | measure -Average).Average, ($p | % { $_[1] } | measure -Average).Average, ($p | % { $_[5] } | measure -Maximum).Maximum, ($p | % { $_[3] } | measure -Maximum).Maximum }
    Check 'it opens and closes without a repeated picture' (@($o + $z | ? { $_ }).Count -eq 8 -and @($o + $z | ? { $_[5] -gt 0 }).Count -eq 0) ($say -join ' | ')
    $q = Open $A; Shot $A 'open'; Check 'under the pointer it opens' ($q.hover -and $q.slider) "$($q.live -join ',')"
    $s = $q.slider; $y0 = [int](($s[1] + $s[3]) / 2); Press @(([int](($s[0] + $s[2]) / 2)), $y0); $ok = Until { [Math]::Abs([Pn]::Fade($A) - 65) -le 2 }; Start-Sleep -Milliseconds 300; Shot $A 'faded'; Check 'a click in the middle of the slider: 65 %' $ok "$([Pn]::Fade($A))"
    Go @(($s[0] + 30), $y0); if (Mine @(($s[0] + 30), $y0)) { [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); for ($i = 0; $i -le 40; $i++) { Go @([int]($s[0] + 30 + ($s[2] + 60 - $s[0]) * $i / 40), ($y0 + $i)); Start-Sleep -Milliseconds 12 }; $held = (Pin $A).hover; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }; Check 'dragged to the end and past it: solid again, it stayed open' ($held -and (Until { -not [Pn]::Layer($A) })) "$([Pn]::Fade($A))"
    Go @(1500, 900); Check 'the pointer leaves: it closes' (Until { -not (Pin $A).hover }); $q = Open $A; Press (Mid $q.cross); Check 'the cross gives it back' ((Until { -not [Pn]::Top($A) -and -not [Pn]::Layer($A) }) -and (Until { -not (Pin $A) })); Start-Sleep -Milliseconds 200; Shot $A 'gone'
    Go @(1500, 900); $l = foreach ($i in 1..5) { Keep $A $Y; Start-Sleep -Milliseconds 260; [Pn]::Fade($A) }; Check 'the key goes 85 70 50 30 100' (($l -join ' ') -eq '85 70 50 30 100') "$l front $((Fg) -eq $A) $((State).logs[0..3] -join '; ')"
    Keep $A $Y; Keep $A $Y; [void][W]::PostMessage($A, 0x112, [IntPtr]0xF030, [IntPtr]::Zero); $ok = Until { (Pin $A).thin }; Start-Sleep -Milliseconds 300; $q = Pin $A; Shot $A 'thin'; $n = (State).notch.rest; Check 'maximized: a thin line at the top, not under the Notch' ($ok -and ($q.live[2] -lt $n[0] -or $q.live[0] -gt $n[2]) -and $q.live[2] -lt 1920 - 172) "$($q.live -join ',')"
    $q = Open $A; Shot $A 'thinopen'; Check 'it opens there too' $q.hover; Go @(900, 700); [void][W]::PostMessage($A, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); [void](Until { -not (Pin $A).thin })
    [void][W]::PostMessage($A, 0x112, [IntPtr]0xF020, [IntPtr]::Zero); $ok = Until { -not (Pin $A).live }; [void][W]::PostMessage($A, 0x112, [IntPtr]0xF120, [IntPtr]::Zero); Check 'minimized the tab goes, and comes back' ($ok -and (Until { (Pin $A).live }) -and (Until { Lav $A })) "$(Look (Pin $A).live)"
    Shot $A 'again'
    Focus $C; Cmd 'fullscreen'; Start-Sleep -Milliseconds 500; Cmd 'pin_top'; [void](Until { [Pn]::Top($C) }); Start-Sleep -Milliseconds 400; $none = -not (Pin $C).live; Cmd 'fullscreen'; Check 'pinned while it fills the screen: no tab, and one when it is a window again' ($none -and (Until { (Pin $C).live }) -and (Until { Lav $C })) "$none $((Pin $C).live -join ',')"; Shot $C 'later'; Cmd 'pin_top'; [void](Until { -not (Pin $C) })
    Keep $A $T; [void](Until { -not (Pin $A) }); $bad = 0; foreach ($i in 1..20) { Cmd 'pin_top'; Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 900; Check 'twenty times quickly: nothing left over' (-not [Pn]::Top($A) -and -not (State).pins -and @([W]::List($lk.Id) | ? { $_ -match 'LaneKit Pin' }).Count -eq 0) "$([Pn]::Top($A)) $(@((State).pins).Count)"
    # B was in front before LaneKit came
    [void][W]::SetWindowPos($B, [IntPtr](-1), 0, 0, 0, 0, 0x13); Keep $A $Y; Keep $A $Y; Keep $B $Y; $ok = Until { [Pn]::Fade($A) -eq 70 -and [Pn]::Fade($B) -eq 85 }; $t = [Diagnostics.Stopwatch]::StartNew(); Stop-Process -Id $lk.Id -Force; $z = Until { -not [Pn]::Top($A) -and -not [Pn]::Layer($A) -and -not [Pn]::Layer($B) } 5000; $ms = $t.ElapsedMilliseconds; Start-Sleep -Milliseconds 300
    Check 'killed by force: everything as it was, also who was in front before' ($ok -and $z -and [Pn]::Top($B)) "$ms ms"; Start-Sleep -Milliseconds 500
    $script:lk = Start-Process $Exe -PassThru; $null = $lk.Handle; [void](Until { (State).windows.Count -eq 3 } 8000); Keep $A $Y; Keep $B $Y; $ok = Until { [Pn]::Fade($A) -eq 85 -and [Pn]::Fade($B) -eq 85 }; Cmd 'quit'; [void]$lk.WaitForExit(4000); $g = -not [Pn]::Top($A) -and -not [Pn]::Layer($A) -and -not [Pn]::Layer($B) -and [Pn]::Top($B); $script:lk = $null; Check 'quit: the same, at once' ($ok -and $g)
    [G]::Drop($back)
  } else {
    [W]::SetCursorPos(1700, 1000) | Out-Null; foreach ($h in $A, $B, $C) { At $h 1500 800 300 200 }; $sheet = [G]::Show('LK red', [Drawing.Color]::FromArgb(255, 0, 0), (New-Object Drawing.Rectangle 60, 60, 1500, 900)); $prof = "$Out\prof"; $dir = "$Out\LKTEST-map"; New-Item -ItemType Directory -Force $dir, $prof | Out-Null; 'x' | Out-File "$dir\a.txt"
    & ffmpeg -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -t 40 -pix_fmt yuv420p "$dir\LKTEST-film.mp4"
    '<title>LKTEST page</title><body style="background:#fff;font:30px Segoe UI">Text <b>here</b>' | Out-File "$dir\p.html" -Encoding utf8
    function Find($re) { $script:w = [IntPtr]::Zero; [void](Until { $script:w = [Fw]::Get($re); $script:w -ne [IntPtr]::Zero } 15000); $script:w }
    Add-Type 'using System;using System.Text;using System.Text.RegularExpressions;using System.Runtime.InteropServices;public class Fw{delegate bool P(IntPtr h,IntPtr l);[DllImport("user32")]static extern bool EnumWindows(P p,IntPtr l);[DllImport("user32")]static extern bool IsWindowVisible(IntPtr h);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder s,int n);public static IntPtr Get(string re){var o=IntPtr.Zero;EnumWindows((h,l)=>{var s=new StringBuilder(300);GetWindowText(h,s,300);if(IsWindowVisible(h)&&Regex.IsMatch(s.ToString(),re)){o=h;return false;}return true;},IntPtr.Zero);return o;}}'
    $list = [ordered]@{
      explorer = { Start-Process explorer.exe $dir; Find '^LKTEST-map' }
      chrome = { Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' -ArgumentList "--user-data-dir=`"$prof\c`"", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--new-window', ('"file:///' + ("$dir\p.html" -replace '\\', '/') + '"'); Find 'LKTEST page' }
      code = { Start-Process "$env:LOCALAPPDATA\Programs\Microsoft VS Code\Code.exe" -ArgumentList "--user-data-dir `"$prof\v`"", "--extensions-dir `"$prof\ext`"", '--disable-extensions', '--disable-workspace-trust', '--skip-welcome', '--skip-release-notes', '-n', "`"$dir`""; Find 'LKTEST-map.*Visual' }
      terminal = { Start-Process wt.exe -ArgumentList '-w new --title LKTEST-term --suppressApplicationTitle cmd /k echo hello'; Find 'LKTEST-term' }
      vlc = { Start-Process 'C:\Program Files\VideoLAN\VLC\vlc.exe' -ArgumentList '--no-one-instance', '--no-video-title-show', '--no-qt-privacy-ask', '--no-audio', "`"$dir\LKTEST-film.mp4`""; Find 'LKTEST-film.*VLC' }
    }
    foreach ($n in $list.Keys) { if ($Only -and $n -notin $Only.Split(',')) { continue }; Calm; $h = & $list[$n]; if ($h -eq [IntPtr]::Zero) { Check "$n opens" $false; continue }
      Start-Sleep 2; if ($n -eq 'code') { Start-Sleep 3 }; At $h 300 200 900 600; Start-Sleep -Milliseconds 900; Focus $h; $box = 520, 420, 560, 260; if ((Fg) -ne $h) { Check "$n is in front" $false; continue }
      $m0 = [Pn]::Mean.Invoke($box); Raw $Y; Raw $Y; Raw $Y; $ok = Until { [Pn]::Fade($h) -eq 50 }; Start-Sleep -Milliseconds 500; $m1 = [Pn]::Mean.Invoke($box); [W]::Screen(260, 120, 1000, 720, "$Out\$n-50.png"); Start-Sleep -Milliseconds 400; $m1b = [Pn]::Mean.Invoke($box); $t1 = Look (Pin $h).live; Check "$n carries its tab" ($t1[2] - $t1[1] -gt 35) "$t1"
      $q = Pin $h; $want = @((($m0[0] + 255) / 2), ($m0[1] / 2), ($m0[2] / 2)); $off = (0..2 | % { [Math]::Abs($m1[$_] - $want[$_]) } | measure -Maximum).Maximum
      Check "$n at 50 %: the red sheet shines through by half" ($ok -and $q.can -and $off -lt $(if ($n -eq 'vlc') { 25 } else { 6 })) "before $m0, now $m1, wanted $want$(if ($n -eq 'vlc') { ", still plays $($m1 -join ' ') -> $($m1b -join ' ')" })"
      Raw $T; $ok = Until { -not [Pn]::Layer($h) -and -not [Pn]::Top($h) }; Start-Sleep -Milliseconds 500; $m2 = [Pn]::Mean.Invoke($box); [W]::Screen(260, 120, 1000, 720, "$Out\$n-after.png"); $off = (0..2 | % { [Math]::Abs($m2[$_] - $m0[$_]) } | measure -Maximum).Maximum; Check "$n given back looks as before" ($ok -and $off -lt $(if ($n -eq 'vlc') { 25 } else { 3 })) "$m2"
      [void][W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Milliseconds 500 }
    [G]::Drop($sheet)
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally { if ($prof) { Get-CimInstance Win32_Process -Filter "Name='chrome.exe' or Name='Code.exe' or Name='vlc.exe'" | ? { $_.CommandLine -like "*$Out*" } | % { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }; Finish }
