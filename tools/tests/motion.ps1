# Measures motion from outside: after every frame Windows composes, one column of
# the real screen is read and the edge of the Notch panel or the Dock is found.
# Gives input-to-first-frame delay, frames, duration, and what a turn half way does. About 30 s.
param([string]$Exe, [string]$Out, [int]$Rounds = 5)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;using System.Drawing;using System.Windows.Forms;
public class MP{
 [DllImport("dwmapi")]static extern int DwmFlush(); [DllImport("user32")]static extern IntPtr GetDC(IntPtr h); [DllImport("user32")]static extern int ReleaseDC(IntPtr h,IntPtr d);
 [DllImport("gdi32")]static extern IntPtr CreateCompatibleDC(IntPtr d); [DllImport("gdi32")]static extern IntPtr SelectObject(IntPtr d,IntPtr o); [DllImport("gdi32")]static extern bool BitBlt(IntPtr d,int x,int y,int w,int h,IntPtr s,int sx,int sy,int op);
 [StructLayout(LayoutKind.Sequential)]struct BI{public int a,w,h;public short p,b;public int c,d,e,f,g,i;} [DllImport("gdi32")]static extern IntPtr CreateDIBSection(IntPtr d,ref BI b,uint u,out IntPtr bits,IntPtr s,uint o); [DllImport("gdi32")]static extern bool DeleteObject(IntPtr o); [DllImport("gdi32")]static extern bool DeleteDC(IntPtr o);
 [DllImport("user32")]static extern void keybd_event(byte v,byte s,uint f,IntPtr e); [DllImport("user32")]static extern uint MapVirtualKey(uint c,uint t); [DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e); [DllImport("winmm")]static extern uint timeBeginPeriod(uint p);
 public struct LI{public uint n,t;} [DllImport("user32")] static extern bool GetLastInputInfo(ref LI l); [DllImport("kernel32")] static extern uint GetTickCount();
 public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;}
 static void K(byte v,bool up){keybd_event(v,(byte)MapVirtualKey(v,0),up?2u:0u,IntPtr.Zero);}
 public static void AltB(){K(0xA4,false);K(0x42,false);K(0x42,true);K(0xA4,true);}
 public static void Move(int x,int y){mouse_event(0x8001,(x*65536+32768)/1920,(y*65536+32768)/1080,0,IntPtr.Zero);}
 // acts: time in ms, x, y (y = -1 means Alt+B). Returns "t,edge" per composed frame; edge = pixels that are not backdrop
 public static double[][] Run(int cx,int top,int len,bool fromBottom,int ms,int[][] acts){
  timeBeginPeriod(1);var o=new List<double[]>();IntPtr s=GetDC(IntPtr.Zero),d=CreateCompatibleDC(s),bits;var b=new BI{a=40,w=2,h=-len,p=1,b=32};var bm=CreateDIBSection(d,ref b,0,out bits,IntPtr.Zero,0);SelectObject(d,bm);var px=new int[len*2];
  var w=Stopwatch.StartNew();int n=0;var th=new Thread(()=>{foreach(var a in acts){while(w.Elapsed.TotalMilliseconds<a[0])Thread.Sleep(0);double at=w.Elapsed.TotalMilliseconds;if(a[2]<0)AltB();else Move(a[1],a[2]);lock(o)o.Add(new double[]{at,-1});}});th.Start();
  double last=-99;while(w.ElapsedMilliseconds<ms){BitBlt(d,0,0,2,len,s,cx,top,0x00CC0020);double t=w.Elapsed.TotalMilliseconds;if(t-last<3)DwmFlush();last=t;Marshal.Copy(bits,px,0,px.Length);int e=0;
   if(fromBottom){for(int i=0;i<len;i++)if((px[i*2]&0xFFFFFF)!=0xFF00FF){e=len-i;break;}}else{for(int i=len-1;i>=0;i--)if((px[i*2]&0xFFFFFF)!=0xFF00FF){e=i+1;break;}}
   lock(o)o.Add(new double[]{t,e});n++;}
  th.Join();DeleteDC(d);DeleteObject(bm);ReleaseDC(IntPtr.Zero,s);return o.ToArray();}
 public static Form Back(){var f=new Form{Text="LK backdrop",FormBorderStyle=FormBorderStyle.None,BackColor=Color.FromArgb(255,0,255),StartPosition=FormStartPosition.Manual,ShowInTaskbar=false,Bounds=new Rectangle(0,0,1920,1080)};f.Bounds=new Rectangle(4,0,1912,1078);return f;}
}
'@
function Med($v) { $v = @($v | sort); if ($v.Count) { $v[[int][Math]::Floor(($v.Count - 1) / 2)] } else { 0 } }
# one move: after act $k, until the edge has stood still
function Part($r, $k) {
  $marks = @($r | ? { $_[1] -eq -1 } | % { $_[0] }); $t0 = $marks[$k]; $t1 = if ($k + 1 -lt $marks.Count) { $marks[$k + 1] } else { 1e9 }
  $f = @($r | ? { $_[1] -ge 0 }); $before = @($f | ? { $_[0] -le $t0 })[-1][1]; $in = @($f | ? { $_[0] -gt $t0 -and $_[0] -lt $t1 })
  $a = -1; $z = -1; $p = $before; for ($i = 0; $i -lt $in.Count; $i++) { if ($in[$i][1] -ne $p) { if ($a -lt 0) { $a = $i }; $z = $i }; $p = $in[$i][1] }
  if ($a -lt 0) { return $null }
  $still = 0; $gap = 0; for ($i = $a + 1; $i -le $z; $i++) { if ($in[$i][1] -eq $in[$i - 1][1]) { $still++ }; $gap = [Math]::Max($gap, $in[$i][0] - $in[$i - 1][0]) }
  $to = $in[$z][1]; $n = $a; for ($i = $a; $i -le $z; $i++) { if ([Math]::Abs($in[$i][1] - $to) -gt [Math]::Abs($before - $to) * 0.05) { $n = $i + 1 } }; $busy = 0; for ($i = $a + 1; $i -lt $n; $i++) { if ($in[$i][1] -eq $in[$i - 1][1]) { $busy++ } }
  [pscustomobject]@{ near = $in[[Math]::Min($n, $z)][0] - $t0; busy = $busy; first = [Math]::Abs($in[$a][1] - $before); delay = $in[$a][0] - $t0; ms = $in[$z][0] - $in[$a][0]; steps = $z - $a + 1; still = $still; gap = $gap; from = $before; to = $in[$z][1] }
}
function Say($name, $list) { $l = @($list | ? { $_ }); "{0,-22} delay {1,3:N0} ms, 95% there after {2,4:N0} ms, first jump {3,3} px, frames repeated on the way {4}, longest gap {5:N1} ms, {6} -> {7} px (n={8})" -f $name, (Med $l.delay), (Med $l.near), (Med $l.first), (Med $l.busy), (($l.gap | measure -Max).Maximum), (Med $l.from), (Med $l.to), $l.Count }
if (-not (Until { [MP]::Quiet() -gt 15000 } 400000)) { 'NOT RUN: the PC stayed in use'; return }
Begin '{"onboarded":true,"language":"id","color_mode":"dark","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","reveal_mode":"edge_hover","hide_delay_ms":0,"show_music":false,"notif_panel_open":false,"notifications":false}'
$back = [MP]::Back(); $back.Show(); [W]::SetForegroundWindow($back.Handle) | Out-Null; [Windows.Forms.Application]::DoEvents(); [MP]::Move(960, 500); Start-Sleep -Milliseconds 900; [Windows.Forms.Application]::DoEvents()
try {
  $all = @{}
  $o = @(); $c = @(); 1..$Rounds | % { $r = [MP]::Run(1150, 0, 560, $false, 1500, @(@(60, 0, -1), @(800, 0, -1))); $o += Part $r 0; $c += Part $r 1; $all.panel = $r }
  Say 'panel open (Alt+B)' $o; Say 'panel close' $c
  $tr = @(); 1..$Rounds | % { $r = [MP]::Run(1150, 0, 560, $false, 1300, @(@(60, 0, -1), @(250, 0, -1))); $all.turn = $r; $f = @($r | ? { $_[1] -ge 0 }); $k = 0; for ($i = 1; $i -lt $f.Count; $i++) { if ($f[$i][1] -gt $f[$k][1]) { $k = $i } }; $j = 0; for ($i = 2; $i -lt $f.Count; $i++) { $j = [Math]::Max($j, [Math]::Abs($f[$i][1] - 2 * $f[$i - 1][1] + $f[$i - 2][1])) }; $tr += [pscustomobject]@{ kink = $j; top = $f[$k][1] } }
  "panel turned half way  biggest change of speed between two frames {0} px/frame (peak {1} px)" -f (Med $tr.kink), (Med $tr.top)
  $o = @(); $c = @(); 1..$Rounds | % { $r = [MP]::Run(960, 940, 139, $true, 1500, @(@(60, 960, 1079), @(800, 960, 500))); $o += Part $r 0; $c += Part $r 1; $all.dock = $r }
  Say 'Dock shows (edge)' $o; Say 'Dock hides' $c
  $all.GetEnumerator() | % { $n = $_.Key; $_.Value | % { "$([Math]::Round($_[0],1)),$($_[1])" } | Out-File "$Out\curve_$n.csv" -Encoding ascii }
} finally { $back.Close(); Finish }
