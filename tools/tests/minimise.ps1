# Minimising by the window's own button and by the Dock's way must play the same motion,
# and a window that comes back must be sharp and complete from its first full-size frame.
# Reads the real screen on every composed frame. About 45 s. Stops when the PC is in use.
param([string]$Exe, [string]$Out, [int]$Rounds = 2)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms @'
using System;using System.Collections.Generic;using System.Diagnostics;using System.Runtime.InteropServices;using System.Threading;using System.Drawing;using System.Windows.Forms;
public class MF:Form{public bool Own;public int Slow;Bitmap b;bool woke=true;
 [DllImport("user32")]static extern IntPtr GetForegroundWindow();
 public MF(){SetStyle(ControlStyles.AllPaintingInWmPaint|ControlStyles.UserPaint|ControlStyles.OptimizedDoubleBuffer,true);}
 protected override CreateParams CreateParams{get{var c=base.CreateParams;c.Style|=0x20000|0x80000;return c;}}
 // one-pixel stripes: any picture of less than full size turns them grey
 protected override void OnPaint(PaintEventArgs e){var r=ClientRectangle;if(r.Width<9)return;if(woke&&Slow>0){using(var g=CreateGraphics())g.Clear(Color.White);Thread.Sleep(Slow);}woke=false;if(b==null||b.Size!=r.Size){b=new Bitmap(r.Width,r.Height);using(var g=Graphics.FromImage(b)){g.Clear(Color.FromArgb(0,200,0));for(int x=0;x<r.Width;x+=2)g.DrawLine(Pens.Black,x,60,x,r.Height);}}e.Graphics.DrawImageUnscaled(b,0,0);}
 protected override void OnResize(EventArgs e){base.OnResize(e);if(WindowState==FormWindowState.Minimized)woke=true;Invalidate();}
 protected override void OnMouseClick(MouseEventArgs e){if(Own&&e.Y<40&&e.X>ClientSize.Width-174&&e.X<ClientSize.Width-116)WindowState=FormWindowState.Minimized;}
}
public class MP{
 [DllImport("dwmapi")]static extern int DwmFlush();[DllImport("user32")]static extern IntPtr GetDC(IntPtr h);[DllImport("user32")]static extern int ReleaseDC(IntPtr h,IntPtr d);
 [DllImport("gdi32")]static extern IntPtr CreateCompatibleDC(IntPtr d);[DllImport("gdi32")]static extern IntPtr CreateDIBSection(IntPtr d,ref BI b,uint u,out IntPtr p,IntPtr s,uint o);[DllImport("gdi32")]static extern IntPtr SelectObject(IntPtr d,IntPtr o);[DllImport("gdi32")]static extern bool BitBlt(IntPtr d,int x,int y,int w,int h,IntPtr s,int a,int b,uint r);
 [DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
 [StructLayout(LayoutKind.Sequential)]struct BI{public int size,w,h;public short planes,bits;public int c,im,xp,yp,u,i,pad;}
 public struct LI{public uint n,t;}[DllImport("user32")]static extern bool GetLastInputInfo(ref LI l);[DllImport("kernel32")]static extern uint GetTickCount();
 struct PT{public int x,y;}[DllImport("user32")]static extern IntPtr WindowFromPoint(PT p);[DllImport("user32")]static extern IntPtr GetAncestor(IntPtr h,uint f);
 public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;}
 public static void Move(int x,int y){mouse_event(0x8001,(x*65536+32768)/1920,(y*65536+32768)/1080,0,IntPtr.Zero);}
 public static MF Show(string t,Color c,Rectangle b,bool frame,bool own,int slow){MF f=null;var ev=new ManualResetEvent(false);var th=new Thread(()=>{f=new MF{Text=t,BackColor=c,StartPosition=FormStartPosition.Manual,Bounds=b,Own=own,Slow=slow};if(!frame)f.FormBorderStyle=FormBorderStyle.None;f.Shown+=(s,e)=>{f.TopMost=true;f.TopMost=false;f.Activate();ev.Set();};Loop(f);});th.SetApartmentState(ApartmentState.STA);th.IsBackground=true;th.Start();ev.WaitOne();return f;}
 public static Form Back(){Form f=null;var ev=new ManualResetEvent(false);var th=new Thread(()=>{f=new Form{Text="LK backdrop",BackColor=Color.FromArgb(255,0,255),FormBorderStyle=FormBorderStyle.None,StartPosition=FormStartPosition.Manual,Bounds=new Rectangle(4,0,1912,1078)};f.Shown+=(s,e)=>ev.Set();Loop(f);});th.SetApartmentState(ApartmentState.STA);th.IsBackground=true;th.Start();ev.WaitOne();return f;}
 public static string Fault="";static void Loop(Form f){try{Application.Run(f);}catch(Exception e){Fault+=e+"\n";}}
 public static void Drop(Form f){f.BeginInvoke((Action)(()=>f.Close()));for(int i=0;i<100&&!f.IsDisposed;i++)Thread.Sleep(10);}
 public static void Max(Form f){f.BeginInvoke((Action)(()=>f.WindowState=FormWindowState.Maximized));}
 public static bool Mini(Form f){return (bool)f.Invoke((Func<bool>)(()=>f.WindowState==FormWindowState.Minimized));}
 public static bool At(Form f,int x,int y){IntPtr h=(IntPtr)f.Invoke((Func<IntPtr>)(()=>f.Handle));return GetAncestor(WindowFromPoint(new PT{x=x,y=y}),2)==h;}
 public static void Glide(int x,int y){for(int i=8;i>=0;i--){Move(x-i*30,y+i*22);Thread.Sleep(12);}}
 // Per frame: ms, share of the row y=560 that is not backdrop, stripes 0..1 (sharp=1), white share
 public static List<double[]> Film(int ms,int click,string exe,string arg){
  const int W=1912;var o=new List<double[]>();IntPtr s=GetDC(IntPtr.Zero),d=CreateCompatibleDC(s),p;var b=new BI{size=40,w=W,h=-1,planes=1,bits=32};var bm=CreateDIBSection(d,ref b,0,out p,IntPtr.Zero,0);SelectObject(d,bm);var px=new byte[W*4];
  if(!string.IsNullOrEmpty(exe))new Thread(()=>{Thread.Sleep(60);Process.Start(new ProcessStartInfo(exe,arg){UseShellExecute=false,CreateNoWindow=true});}).Start();var t=Stopwatch.StartNew();bool dn=false,up=false;double last=-99;
  while(t.ElapsedMilliseconds<ms){if(click>0){if(!dn&&t.ElapsedMilliseconds>60){dn=true;mouse_event(2,0,0,0,IntPtr.Zero);}if(!up&&t.ElapsedMilliseconds>60+click){up=true;mouse_event(4,0,0,0,IntPtr.Zero);}}
   BitBlt(d,0,0,W,1,s,4,560,0x00CC0020);double at=t.Elapsed.TotalMilliseconds;if(at-last<4){DwmFlush();continue;}last=at;Marshal.Copy(p,px,0,px.Length);int on=0,wh=0,ed=0,n=0;
   for(int x=0;x<W-1;x++){int B=px[x*4],G=px[x*4+1],R=px[x*4+2];bool bg=R>200&&B>200&&G<60;if(!bg)on++;if(R>240&&G>240&&B>240)wh++;if(!bg&&R<60&&B<60){n++;if(Math.Abs(G-px[x*4+5])>120)ed++;}}
   o.Add(new double[]{at,on/(double)W,n>50?ed/(double)n:0,wh/(double)W});}
  ReleaseDC(IntPtr.Zero,s);return o;}
}
'@
if (-not (Until { [MP]::Quiet() -gt 15000 } 100000)) { 'NOT RUN: the PC stayed in use'; return }
$back = [MP]::Back()
Begin '{"onboarded":true,"language":"id","color_mode":"dark","animations":"on","touchpad_enabled":false,"auto_takeover_windows_gestures":false,"show_music":false,"notifications":false,"reveal_mode":"edge_hover"}'
try { [void][W]::SetForegroundWindow($back.Handle) } catch { "front: $_" }
# the shares while it moves, from the first change until it is gone
function Path($f) { $top = $f[0][1]; @($f | ? { $_[1] -lt $top - 0.004 -and $_[1] -gt 0.25 } | % { $_[1] }) }
function Alike($p, $q) { # same length and same shape, give or take one frame
  if ($p.Count -lt 4 -or [Math]::Abs($p.Count - $q.Count) -gt 2) { return $false }
  foreach ($s in -1, 0, 1) { $sum = 0; $n = 0; for ($i = 0; $i -lt $p.Count; $i++) { $j = $i + $s; if ($j -ge 0 -and $j -lt $q.Count) { $sum += [Math]::Abs($p[$i] - $q[$j]); $n++ } }; if ($sum / $n -lt 0.035) { return $true } }
  $false
}
# full-size frames that are not sharp; the last one of the motion is a pixel short and does not count
# The strip read is 8 px narrower than the screen, so a maximised window counts as full size
# during the last 4 frames of its motion: those do not count either.
function Soft($r) { $l = $r[$r.Count - 1]; [Math]::Max(0, @($r | ? { $_[1] -gt $l[1] - 0.0008 -and $_[2] -lt $l[2] * 0.8 }).Count - $(if ($k[0] -eq 'maximised') { 4 } else { 1 })) }
function Way($f) { ($f | ? { $_[0] -gt 0 } | % { '{0:N0}:{1:N2}/{2:N2}' -f $_[0], $_[1], $_[2] }) -join ' ' }
Remove-Item "$Out\minimise.txt" -ErrorAction SilentlyContinue
try {
  foreach ($k in @(@('own title bar', $true, $false, 0), @('app-drawn title bar', $false, $true, 0), @('slow app', $true, $false, 120), @('maximised', $true, $false, 0))) {
    $ok = 0; $same = 0; $soft = 0; $white = 0; $blink = 0; $ms = @(); $dms = @()
    1..$Rounds | % {
      $f = [MP]::Show('LKTEST-M', [Drawing.Color]::Black, (New-Object Drawing.Rectangle 300, 200, 1200, 640), $k[1], $k[2], $k[3]); $h = $f.Handle; if ($k[0] -eq 'maximised') { [MP]::Max($f) }; Start-Sleep -Milliseconds 900
      $q = (Frame $h).Split(','); $x = [int]$q[2] - 145; $y = [int]$q[1] + 18
      "  $($k[0]) round $_"
      Cmd "focus $([int64]$h)"; Start-Sleep -Milliseconds 500
      # by its own button
      [MP]::Glide($x, $y); Start-Sleep -Milliseconds 260
      if (-not [MP]::At($f, $x, $y)) { throw 'the pointer is not on our window' }
      $z = [MP]::Film(900, 80, $null, $null); if ([MP]::Mini($f)) { $ok++ }
      $gone = ($z | ? { $_[1] -lt 0.05 } | select -First 1); if ($gone) { $ms += $gone[0] - 140 }
      for ($i = 1; $i -lt $z.Count; $i++) { if ($z[$i][1] -gt $z[$i - 1][1] + 0.05) { $blink++ } }
      [MP]::Move(960, 1000); [MP]::Move(960, 700)
      # back
      if ($_ -eq 2) { Start-Sleep -Milliseconds 1300 } # by now the picture is packed
      $r = [MP]::Film(1500, 0, $Exe, "--cmd `"focus $([int64]$h)`"")
      $dull = Soft $r; $soft += $dull; $white += @($r | ? { $_[3] -gt 0.1 }).Count
      # by the Dock's way
      Focus $h; Start-Sleep -Milliseconds 200;
      $d = [MP]::Film(900, 0, $Exe, '--cmd minimize')
      # and back after that
      $e = [MP]::Film(1200, 0, $Exe, "--cmd `"focus $([int64]$h)`""); $dull2 = Soft $e; $soft += $dull2; $white += @($e | ? { $_[3] -gt 0.1 }).Count
      if (Alike (Path $z) (Path $d)) { $same++ }
      Add-Content "$Out\minimise.txt" ("$($k[0]) button: $(Way $z)", "$($k[0]) back: $(Way $r)", "$($k[0]) dock: $(Way $d)", "$($k[0]) back after dock: $(Way $e)", "soft $dull $dull2")
      if ([MP]::Fault) { throw [MP]::Fault }
      [MP]::Drop($f); Start-Sleep -Milliseconds 300
    }
    Check "$($k[0]): its button minimises" ($ok -eq $Rounds) "$ok of $Rounds"
    Check "$($k[0]): same motion as from the Dock" ($same -eq $Rounds) "$same of $Rounds"
    Check "$($k[0]): no blink on the way out" ($blink -eq 0) "$blink"
    Check "$($k[0]): sharp in every full-size frame when it comes back" ($soft -eq 0) "$soft soft frames"
    Check "$($k[0]): never seen half drawn" ($white -eq 0) "$white white frames"
  }
} catch { "STOP $_" } finally { Finish; [MP]::Drop($back) }
