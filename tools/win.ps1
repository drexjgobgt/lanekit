# Dot-source: window listing, capture and input helpers (physical pixels).
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Text;using System.Collections.Generic;using System.Drawing;using System.Runtime.InteropServices;
public class W{
 [StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}
 public delegate bool P(IntPtr h,IntPtr l);
 [DllImport("user32")]public static extern bool EnumWindows(P p,IntPtr l);
 [DllImport("user32")]public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
 [DllImport("user32")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32")]public static extern bool IsIconic(IntPtr h);
 [DllImport("user32")]public static extern bool IsZoomed(IntPtr h);
 [DllImport("user32")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
 [DllImport("user32",CharSet=CharSet.Unicode)]public static extern int GetClassName(IntPtr h,StringBuilder s,int n);
 [DllImport("user32")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 [DllImport("user32")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,uint f);
 [DllImport("user32")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32")]public static extern bool GetCursorPos(out Point p);
 [DllImport("user32")]public static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
 [DllImport("user32")]public static extern void keybd_event(byte v,byte s,uint f,IntPtr e);
 [DllImport("dwmapi")]public static extern int DwmGetWindowAttribute(IntPtr h,int a,out R r,int n);
 [DllImport("dwmapi",EntryPoint="DwmGetWindowAttribute")]public static extern int DwmInt(IntPtr h,int a,out int r,int n);
 static W(){SetProcessDpiAwarenessContext(new IntPtr(-4));}
 public static List<string> List(uint pid){var o=new List<string>();EnumWindows((h,l)=>{uint p;GetWindowThreadProcessId(h,out p);if(p==pid){R r;GetWindowRect(h,out r);var s=new StringBuilder(200);GetWindowText(h,s,200);var c=new StringBuilder(200);GetClassName(h,c,200);o.Add(h+"|"+IsWindowVisible(h)+"|"+r.l+","+r.t+","+(r.r-r.l)+"x"+(r.b-r.t)+"|"+c+"|"+s);}return true;},IntPtr.Zero);return o;}
 public static void Print(IntPtr h,string f){R r;GetWindowRect(h,out r);using(var b=new Bitmap(r.r-r.l,r.b-r.t)){using(var g=Graphics.FromImage(b)){var d=g.GetHdc();PrintWindow(h,d,2);g.ReleaseHdc(d);}b.Save(f);}}
 public static void Screen(int x,int y,int w,int t,string f){using(var b=new Bitmap(w,t)){using(var g=Graphics.FromImage(b))g.CopyFromScreen(x,y,0,0,new Size(w,t));b.Save(f);}}
 public static void Move(int x,int y){mouse_event(0x8001,(x*65536+32768)/1920,(y*65536+32768)/1080,0,IntPtr.Zero);}
 public static void Click(int x,int y){SetCursorPos(x,y);System.Threading.Thread.Sleep(60);mouse_event(2,0,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(30);mouse_event(4,0,0,0,IntPtr.Zero);}
 [DllImport("user32")]static extern uint MapVirtualKey(uint c,uint t); static uint Ext(byte v){return (v>=0x21&&v<=0x2E)||v==0x5B||v==0x5C?1u:0u;} public static void Down(byte v){keybd_event(v,(byte)MapVirtualKey(v,0),Ext(v),IntPtr.Zero);} public static void Up(byte v){keybd_event(v,(byte)MapVirtualKey(v,0),2|Ext(v),IntPtr.Zero);}
}
'@
