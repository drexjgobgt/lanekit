// Records any motion from outside. After every frame Windows composes, the real
// screen is read along one line that the motion crosses (all of it would take longer than a frame). How far a motion has come is the share of the
// way between the first and the last picture, so one yardstick fits all of them.
using System;using System.Collections.Generic;using System.Diagnostics;using System.Drawing;using System.Globalization;using System.IO;using System.Runtime.InteropServices;using System.Text;using System.Threading;using System.Windows.Forms;
public class G{
 static int X,Y,W,H;
 [DllImport("dwmapi")]static extern int DwmFlush();[DllImport("user32")]static extern IntPtr GetDC(IntPtr h);[DllImport("user32")]static extern int ReleaseDC(IntPtr h,IntPtr d);
 [DllImport("gdi32")]static extern IntPtr CreateCompatibleDC(IntPtr d);[DllImport("gdi32")]static extern IntPtr SelectObject(IntPtr d,IntPtr o);[DllImport("gdi32")]static extern bool BitBlt(IntPtr d,int x,int y,int w,int h,IntPtr s,int sx,int sy,int op);
 [StructLayout(LayoutKind.Sequential)]struct BI{public int a,w,h;public short p,b;public int c,d,e,f,g,i;}[DllImport("gdi32")]static extern IntPtr CreateDIBSection(IntPtr d,ref BI b,uint u,out IntPtr bits,IntPtr s,uint o);[DllImport("gdi32")]static extern bool DeleteObject(IntPtr o);[DllImport("gdi32")]static extern bool DeleteDC(IntPtr o);
 [DllImport("user32")]static extern void keybd_event(byte v,byte s,uint f,IntPtr e);[DllImport("user32")]static extern uint MapVirtualKey(uint c,uint t);[DllImport("winmm")]static extern uint timeBeginPeriod(uint p);
 [DllImport("user32",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);
 [StructLayout(LayoutKind.Sequential)]struct CD{public IntPtr d;public int n;public IntPtr p;}[DllImport("user32")]static extern IntPtr SendMessageTimeout(IntPtr h,int m,IntPtr w,ref CD l,uint f,uint t,out IntPtr r);[DllImport("user32")]static extern bool AllowSetForegroundWindow(uint p);
 struct PT{public int x,y;}[DllImport("user32")]static extern IntPtr WindowFromPoint(PT p);[DllImport("user32")]static extern IntPtr GetAncestor(IntPtr h,uint f);public static IntPtr Root(int x,int y){return GetAncestor(WindowFromPoint(new PT{x=x,y=y}),2);}
 public struct LI{public uint n,t;}[DllImport("user32")]static extern bool GetLastInputInfo(ref LI l);[DllImport("kernel32")]static extern uint GetTickCount();
 public static uint Quiet(){var l=new LI();l.n=8;GetLastInputInfo(ref l);return GetTickCount()-l.t;}
 public static volatile bool Real;public static bool Person(){return Real;}
 [StructLayout(LayoutKind.Sequential)]struct RID{public ushort page,usage;public uint flags;public IntPtr h;}[StructLayout(LayoutKind.Sequential)]struct RIH{public uint type,size;public IntPtr dev,wp;}
 [DllImport("user32")]static extern bool RegisterRawInputDevices(RID[] r,int n,int s);[DllImport("user32")]static extern int GetRawInputData(IntPtr h,uint c,out RIH d,ref int s,int hs);
 class Raw:Form{protected override CreateParams CreateParams{get{var c=base.CreateParams;c.Parent=new IntPtr(-3);return c;}}
  public void Listen(){var r=new[]{new RID{page=1,usage=6,flags=0x100,h=Handle},new RID{page=1,usage=2,flags=0x100,h=Handle}};RegisterRawInputDevices(r,2,Marshal.SizeOf(typeof(RID)));}
  protected override void WndProc(ref Message m){if(m.Msg==0xFF){RIH h;int s=Marshal.SizeOf(typeof(RIH));if(GetRawInputData(m.LParam,0x10000005,out h,ref s,s)>0&&h.dev!=IntPtr.Zero)Real=true;}base.WndProc(ref m);}}
 public static void Listen(){var t=new Thread(()=>{var r=new Raw();r.Listen();Application.Run();});t.SetApartmentState(ApartmentState.STA);t.IsBackground=true;t.Start();}
 public static void K(int v,bool up){keybd_event((byte)v,(byte)MapVirtualKey((uint)v,0),(up?2u:0u)|(v==0x5B||(v>=0x25&&v<=0x28)?1u:0u),IntPtr.Zero);}
 public static void Cmd(string s){var h=FindWindow("LaneKitControl","LaneKitControl");var b=Encoding.UTF8.GetBytes(s);var p=Marshal.AllocHGlobal(b.Length+1);Marshal.Copy(b,0,p,b.Length);var c=new CD{d=(IntPtr)1,n=b.Length,p=p};IntPtr r;AllowSetForegroundWindow(0xFFFFFFFF);SendMessageTimeout(h,0x4A,IntPtr.Zero,ref c,2,3000,out r);Marshal.FreeHGlobal(p);}
 [DllImport("user32")]static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
 static void Mv(int x,int y){var b=Screen.PrimaryScreen.Bounds;mouse_event(0x8001,(x*65536+32768)/b.Width,(y*65536+32768)/b.Height,0,IntPtr.Zero);}
 // when the picture last changed after time "from", and how many pictures changed
 public static double[] Last(Rec r,double from){double z=from;int n=0;for(int i=1;i<r.t.Count;i++)if(r.t[i]>from&&Diff(r.f[i],r.f[i-1])>0.05){z=r.t[i];n++;}return new double[]{z-from,n};}
 // "p:x0,y0,x1,y1,ms" glides the pointer, "l:y,x0,x1,.." leads it along a line with one x every 10 ms, "flip" turns the corner dot (a mark in a film), "m:x,y" moves the pointer, "c:x,y" clicks, "+18" key down, "-18" key up, "~120" pause, "tab" tap, anything else is a LaneKit command
 public static void Act(string a){foreach(var s in a.Split(';')){int n;if(s[0]=='~')Thread.Sleep(int.Parse(s.Substring(1)));else if(s.StartsWith("p:")){var q=Array.ConvertAll(s.Substring(2).Split(','),int.Parse);var w=Stopwatch.StartNew();double k;do{k=Math.Min(1,w.Elapsed.TotalMilliseconds/q[4]);var e=k*k*(3-2*k);Mv((int)(q[0]+(q[2]-q[0])*e),(int)(q[1]+(q[3]-q[1])*e));Thread.Sleep(4);}while(k<1);}else if(s.StartsWith("l:")){var q=Array.ConvertAll(s.Substring(2).Split(','),int.Parse);var w=Stopwatch.StartNew();double u;while((u=w.Elapsed.TotalMilliseconds/10)<q.Length-2){int i=(int)u+1;Mv((int)Math.Round(q[i]+(q[i+1]-q[i])*(u-(int)u)),q[0]);Thread.Sleep(2);}Mv(q[q.Length-1],q[0]);}else if(s=="flip")Flip(Mark);else if(s.StartsWith("m:")||s.StartsWith("c:")){var q=s.Substring(2).Split(',');Mv(int.Parse(q[0]),int.Parse(q[1]));if(s[0]=='c'){Thread.Sleep(20);mouse_event(2,0,0,0,IntPtr.Zero);Thread.Sleep(30);mouse_event(4,0,0,0,IntPtr.Zero);}}else if((s[0]=='+'||s[0]=='-')&&int.TryParse(s.Substring(1),NumberStyles.HexNumber,null,out n))K(n,s[0]=='-');else Cmd(s);}}
 static IntPtr sc,dc,bits,bm;
 public static void Line(int x,int y,int w,int h){X=x;Y=y;W=w;H=h;if(sc==IntPtr.Zero){timeBeginPeriod(1);sc=GetDC(IntPtr.Zero);dc=CreateCompatibleDC(sc);}var b=new BI{a=40,w=W,h=-H,p=1,b=32};bm=CreateDIBSection(dc,ref b,0,out bits,IntPtr.Zero,0);SelectObject(dc,bm);}
 public class Rec{public List<double> t=new List<double>();public List<byte[]> f=new List<byte[]>();public List<double> marks=new List<double>();}
 public static Rec Run(int ms,double[] at,string[] acts){var r=new Rec();Thread.CurrentThread.Priority=ThreadPriority.Highest;var w=Stopwatch.StartNew();
  var th=new Thread(()=>{for(int i=0;i<at.Length;i++){while(w.Elapsed.TotalMilliseconds<at[i])Thread.Sleep(0);r.marks.Add(w.Elapsed.TotalMilliseconds);Act(acts[i]);}});th.IsBackground=true;th.Start();
  double last=-99;while(w.ElapsedMilliseconds<ms){BitBlt(dc,0,0,W,H,sc,X,Y,0x00CC0020);double t=w.Elapsed.TotalMilliseconds;if(t-last<4){DwmFlush();continue;}last=t;var p=new byte[W*H*4];Marshal.Copy(bits,p,0,p.Length);r.t.Add(t);r.f.Add(p);}
  th.Join(3000);Thread.CurrentThread.Priority=ThreadPriority.Normal;return r;}
 // the way between picture i0 and i1: 0 at the start, 1 at the end
 public static double[] Way(Rec r,int i0,int i1){var a=r.f[i0];var b=r.f[i1];double n=0;for(int k=0;k<a.Length;k++){double d=b[k]-a[k];n+=d*d;}var o=new double[r.f.Count];if(n<20000)return null;for(int i=0;i<o.Length;i++){var c=r.f[i];double s=0;for(int k=0;k<a.Length;k++)s+=(c[k]-a[k])*(double)(b[k]-a[k]);o[i]=s/n;}return o;}
 static double Diff(byte[] a,byte[] b){double s=0;for(int k=0;k<a.Length;k++)s+=Math.Abs(a[k]-b[k]);return s/a.Length;}
 // one move, from mark m to the time 'till': delay, 95 %, biggest step, biggest change of step, frames without progress, longest gap
 public static double[] Part(Rec r,double from,double till,out double[] way){way=null;int i0=0,i1=0;for(int i=0;i<r.t.Count;i++){if(r.t[i]<=from)i0=i;if(r.t[i]<=till)i1=i;}
  var y=Way(r,i0,i1);way=y;if(y==null)return null;int a=-1,z=-1;for(int i=i0+1;i<=i1;i++){if(a<0&&(Math.Abs(y[i])>0.004||Diff(r.f[i],r.f[i0])>0.4))a=i;if(Math.Abs(y[i]-1)>0.05)z=i;}if(a<0)return null;z=Math.Min(z+1,i1);
  double step=0,kink=0,gap=0;int still=0;for(int i=a;i<=z;i++){double s=y[i]-y[i-1];step=Math.Max(step,Math.Abs(s));if(i>=2)kink=Math.Max(kink,Math.Abs(s-(y[i-1]-y[i-2])));if(i>a){gap=Math.Max(gap,r.t[i]-r.t[i-1]);if(Diff(r.f[i],r.f[i-1])<0.02)still++;}}
  double over=0;for(int i=a;i<=i1;i++)over=Math.Max(over,y[i]-1);
  return new double[]{r.t[a]-from,r.t[z]-from,Math.Abs(y[a]-y[i0])*100,step*100,kink*100,still,gap,over*100,z-a+1};}
 public static void Save(string f,Rec r,double[] y){using(var w=new StreamWriter(f)){foreach(var m in r.marks)w.WriteLine("m,"+m.ToString("F1",CultureInfo.InvariantCulture));for(int i=0;i<r.t.Count;i++)w.WriteLine(r.t[i].ToString("F1",CultureInfo.InvariantCulture)+","+(y==null?"":y[i].ToString("F4",CultureInfo.InvariantCulture)));}}
 public static Form Show(string t,Color c,Rectangle b){Form f=null;var ev=new ManualResetEvent(false);var th=new Thread(()=>{f=new Form{Text=t,BackColor=c,StartPosition=FormStartPosition.Manual,FormBorderStyle=FormBorderStyle.None,ShowInTaskbar=false,Bounds=b};f.Shown+=(s,e)=>ev.Set();Application.Run(f);});th.SetApartmentState(ApartmentState.STA);th.IsBackground=true;th.Start();ev.WaitOne();return f;}
 public static Form Mark;
 public static Form Back(string pic){var f=Back();f.Invoke((Action)(()=>{f.BackgroundImage=Image.FromFile(pic);f.BackgroundImageLayout=ImageLayout.Stretch;}));return f;}
 public static Form Back(){return Show("LK backdrop",Color.FromArgb(38,70,120),new Rectangle(4,0,1912,1078));}
 public static Form Dot(){var f=Show("LK dot",Color.Black,new Rectangle(1900,1060,16,16));f.Invoke((Action)(()=>{f.TopMost=true;}));return f;}public static void Flip(Form f){f.Invoke((Action)(()=>{f.BackColor=f.BackColor==Color.Black?Color.White:Color.Black;f.Refresh();}));}
 public static int Hits;public static void Count(Form f){f.Invoke((Action)(()=>{f.MouseDown+=(s,e)=>Hits++;}));}
 public static void Drop(Form f){f.Invoke((Action)(()=>f.Dispose()));}
}
