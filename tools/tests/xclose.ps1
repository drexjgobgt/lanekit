# Closing a window with its own X. Reads one point of the real screen on every
# composed frame: a blink is a frame where the window is gone and then back. About 25 s.
param([string]$Exe, [string]$Out, [int]$Rounds = 5)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;using System.Drawing;using System.Windows.Forms;
public class XP{
 [DllImport("dwmapi")]static extern int DwmFlush(); [DllImport("user32")]static extern IntPtr GetDC(IntPtr h); [DllImport("user32")]static extern int ReleaseDC(IntPtr h,IntPtr d);[DllImport("gdi32")]static extern uint GetPixel(IntPtr d,int x,int y);
 [DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);[DllImport("user32")]static extern bool SetForegroundWindow(IntPtr h);
 public struct LI{public uint n,t;} [DllImport("user32")] static extern bool GetLastInputInfo(ref LI l); [DllImport("kernel32")] static extern uint GetTickCount();
 public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;}
 struct PT{public int x,y;}[DllImport("user32")]static extern IntPtr WindowFromPoint(PT p);[DllImport("user32")]static extern IntPtr GetAncestor(IntPtr h,uint f);
 public static void Drop(Form f){f.Invoke((Action)(()=>f.Dispose()));}
 static void Move(int x,int y){mouse_event(0x8001,(x*65536+32768)/1920,(y*65536+32768)/1080,0,IntPtr.Zero);}
 static Form Show(string t,Color c,Rectangle b,bool frame,bool stay){Form f=null;var ev=new ManualResetEvent(false);var th=new Thread(()=>{f=new Form{Text=t,BackColor=c,StartPosition=FormStartPosition.Manual,Bounds=b};if(!frame)f.FormBorderStyle=FormBorderStyle.None;if(stay)f.FormClosing+=(s,e)=>{if(e.CloseReason==CloseReason.UserClosing)e.Cancel=true;};f.Shown+=(s,e)=>{f.TopMost=true;f.TopMost=false;f.Activate();ev.Set();};Application.Run(f);});th.SetApartmentState(ApartmentState.STA);th.IsBackground=true;th.Start();ev.WaitOne();return f;}
 public static Form Back(){return Show("LK backdrop",Color.FromArgb(255,0,255),new Rectangle(4,0,1912,1078),false,false);}
 // returns: share of the window still seen at each frame after the button went down, then "alive"
 public static double[] Run(bool stay,int hold){
  var f=Show("LKTEST-X",Color.FromArgb(0,200,0),new Rectangle(500,250,900,560),true,stay);var h=f.Handle;Thread.Sleep(700);
  Move(1000,520);Thread.Sleep(120);for(int i=1;i<=12;i++){Move(1000+i*31,520-i*21);Thread.Sleep(12);}Move(1374,266);Thread.Sleep(330);
  if(GetAncestor(WindowFromPoint(new PT{x=1374,y=266}),2)!=h){Drop(f);return new double[]{-9,-9};} // never click anything that is not ours
  var o=new List<double>();IntPtr d=GetDC(IntPtr.Zero);var w=Stopwatch.StartNew();bool down=false,up=false;
  while(w.ElapsedMilliseconds<hold+900){if(!down){down=true;mouse_event(2,0,0,0,IntPtr.Zero);}if(!up&&w.ElapsedMilliseconds>=hold){up=true;mouse_event(4,0,0,0,IntPtr.Zero);}DwmFlush();uint c=GetPixel(d,950,560);o.Add(((c>>8)&255)/200.0);}
  ReleaseDC(IntPtr.Zero,d);bool alive=!f.IsDisposed&&f.Visible;o.Add(alive?1:0);if(alive){f.Invoke((Action)(()=>f.Dispose()));}Move(960,500);Thread.Sleep(200);return o.ToArray();}
}
'@
if (-not (Until { [XP]::Quiet() -gt 15000 } 400000)) { 'NOT RUN: the PC stayed in use'; return }
$back = [XP]::Back()
Begin '{"onboarded":true,"language":"id","color_mode":"dark","animations":"on","touchpad_enabled":false,"auto_takeover_windows_gestures":false,"show_music":false,"notifications":false}'
[void][W]::SetForegroundWindow($back.Handle)
try {
  $shown = 0; $blink = 0; $lines = @()
  1..$Rounds | % {
    $r = [XP]::Run($false, 90); $f = $r[0..($r.Count - 2)]
    $mid = @($f | ? { $_ -gt 0.04 -and $_ -lt 0.93 }).Count; if ($mid -ge 2) { $shown++ }
    for ($i = 1; $i -lt $f.Count; $i++) { if ($f[$i] -gt $f[$i - 1] + 0.03) { $blink++ } }
    $lines += (($f | select -First 32 | % { '{0:N2}' -f $_ }) -join ' ')
  }
  Check 'X: the window shrinks and fades away' ($shown -ge [Math]::Ceiling($Rounds * 0.8)) "$shown of $Rounds"
  Check 'X: it never comes back for a frame' ($blink -eq 0) "$blink blinks"
  $r = [XP]::Run($true, 90); $f = $r[0..($r.Count - 2)]
  Check 'X on an app that refuses: window stays, nothing flickers' ($r[-1] -eq 1 -and ($f | measure -Min).Minimum -gt 0.95) "min $(($f | measure -Min).Minimum)"
  $lines | Out-File "$Out\x.txt" -Encoding ascii; $lines
} finally { Finish; [XP]::Drop($back) }
