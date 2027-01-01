# Two fingers on a made-up touchpad scroll a page in Edge, Chrome or Brave. Says how far the page went with the
# pointer under the Notch window, under the Dock window and beside both. Needs Windows 11.
# Stops when somebody uses the PC. Sends no keys, presses nothing.
param([int]$Idle = 60, [string]$CallCheck = '', [switch]$CheckOnly, [switch]$Generic)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;using System.Text;using System.Threading;using System.Runtime.InteropServices;
public static class T {
 [StructLayout(LayoutKind.Sequential)] public struct P{public int x,y;}
 [StructLayout(LayoutKind.Sequential)] struct R{public int l,t,r,b;}
 [StructLayout(LayoutKind.Sequential)] struct Dev{public int type;public uint max;public int feedback;public IntPtr mon;public uint w,h;public int opt;}
 [StructLayout(LayoutKind.Sequential)] struct Info{public int type;public uint id,frame;public int flags;public IntPtr src,hwnd;public P px,hm,pxRaw,hmRaw;public uint time,hist;public int data;public uint keys;public ulong perf;public int change;}
 [StructLayout(LayoutKind.Sequential)] struct Touch{public Info i;public int flags,mask;public R c,cRaw;public uint orient,pressure;}
 [StructLayout(LayoutKind.Sequential)] struct Item{public int type;public Touch t;}
 [StructLayout(LayoutKind.Sequential)] struct LI{public uint size,time;}
 delegate bool E(IntPtr h,IntPtr l);
 [DllImport("user32",SetLastError=true)] static extern IntPtr CreateSyntheticPointerDevice2(ref Dev d);
 [DllImport("user32")] static extern void DestroySyntheticPointerDevice(IntPtr d);
 [DllImport("user32",SetLastError=true)] static extern bool InjectSyntheticPointerInput(IntPtr d,[In] Item[] i,uint n);
 [DllImport("user32")] static extern bool EnumWindows(E e,IntPtr l);
 [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32")] static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32")] public static extern bool GetCursorPos(out P p);
 [DllImport("user32")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32")] static extern IntPtr WindowFromPoint(P p);
 [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h,int f);
 [DllImport("user32")] static extern bool GetLastInputInfo(ref LI l);
 [DllImport("user32")] public static extern bool SetProcessDPIAware();
 [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32")] static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);
 [DllImport("user32")] static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32")] static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
 public static double Idle(){var l=new LI{size=8};GetLastInputInfo(ref l);return unchecked((uint)Environment.TickCount-l.time)/1000.0;}
 public static string Text(IntPtr h){var s=new StringBuilder(200);GetWindowTextW(h,s,200);return s.ToString();}
 public static IntPtr Find(string start){var f=IntPtr.Zero;EnumWindows((h,l)=>{if(IsWindowVisible(h)&&Text(h).StartsWith(start)){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static int[] Rect(IntPtr h){R r;GetWindowRect(h,out r);return new[]{r.l,r.t,r.r,r.b};}
 public static void Place(IntPtr h,int x,int y,int w,int hh){SetWindowPos(h,IntPtr.Zero,x,y,w,hh,0x14);}
 public static void Close(IntPtr h){PostMessageW(h,0x10,IntPtr.Zero,IntPtr.Zero);}
 public static IntPtr At(int x,int y){return GetAncestor(WindowFromPoint(new P{x=x,y=y}),2);}
 public static void Wheel(){mouse_event(0x800,0,0,-360,IntPtr.Zero);}
 static IntPtr dev;
 public static void Open(bool generic){var d=new Dev{type=5,max=5,feedback=3,w=10000,h=6000,opt=generic?1:3};dev=CreateSyntheticPointerDevice2(ref d);if(dev==IntPtr.Zero)throw new Exception("no touchpad: "+Marshal.GetLastWin32Error());}
 public static void Shut(){if(dev!=IntPtr.Zero)DestroySyntheticPointerDevice(dev);dev=IntPtr.Zero;}
 static void Put(Item[] v){if(!InjectSyntheticPointerInput(dev,v,(uint)v.Length))throw new Exception("inject: "+Marshal.GetLastWin32Error());}
 public static void Pan(int y0,int y1,int steps){var v=new Item[2];uint t=1;
  for(int k=0;k<=steps;k++){for(int i=0;i<2;i++){v[i].type=5;v[i].t.i.id=(uint)i;v[i].t.i.flags=0x2|0x4|0x4000;v[i].t.i.hm=new P{x=3000+4000*i,y=y0+(y1-y0)*k/steps};v[i].t.i.time=t;}Put(v);t+=10;Thread.Sleep(10);}
  for(int i=0;i<2;i++){v[i].t.i.flags=0x4000;v[i].t.i.time=t;}Put(v);}
}
"@
[void][T]::SetProcessDPIAware()
$t0 = Get-Date
while ($true) {
    # through cmd: PowerShell hears nothing from a program without a console. No answer counts as a call.
    $free = !$CallCheck -or ((cmd /c "`"$CallCheck`" is_there_a_call --ignored --nocapture") -join ' ') -match 'call: false'
    if ($CheckOnly) { "free: $free"; exit 0 }
    if ($free -and [T]::Idle() -ge $Idle) { break }
    if (((Get-Date) - $t0).TotalMinutes -gt 28) { "TUNDA: PC dipakai atau ada panggilan"; exit 2 }
    Start-Sleep 15
}
$dir = Join-Path $env:TEMP ("lk-pad-" + [guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory $dir)
$html = Join-Path $dir 'p.html'
'<!doctype html><title>LKPAD 0 0</title><body style="margin:0;background:#dde"><div style="height:90000px;padding:40px;font:30px sans-serif">LaneKit test page</div><script>let n=0;const s=()=>document.title="LKPAD "+Math.round(scrollY)+" "+n;addEventListener("wheel",()=>{n++;s()},{passive:true});addEventListener("scroll",s)</script>' | Set-Content $html -Encoding utf8
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Google\Chrome\Application\chrome.exe", "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe") | ? { Test-Path $_ } | select -First 1
if (!$edge) { 'no browser found'; exit 2 }
$front = [T]::GetForegroundWindow(); $p0 = New-Object T+P; [void][T]::GetCursorPos([ref]$p0)
$w = [IntPtr]::Zero
try {
    Start-Process $edge -ArgumentList "--user-data-dir=`"$dir\u`"", '--no-first-run', '--no-default-browser-check', "--app=file:///$($html -replace '\\','/')"
    for ($i = 0; $i -lt 60 -and $w -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $w = [T]::Find('LKPAD') }
    if ($w -eq [IntPtr]::Zero) { throw 'the page did not open' }
    [T]::Place($w, 0, 60, 1500, 960); Start-Sleep 2
    foreach ($n in 'LaneKit Dock', 'LaneKit Notch') { $h = [T]::Find($n); if ($h -ne [IntPtr]::Zero) { "$n $([T]::Rect($h) -join ',')" } }
    [T]::Open($Generic.IsPresent)
    $now = { [int[]](([T]::Text($w) -split ' ')[1, 2]) }
    foreach ($round in 1, 2) { foreach ($c in @('beside', 100, 400), @('notch', 600, 400), @('dock', 100, 900), @('both', 600, 820)) {
        [void][T]::SetCursorPos($c[1], $c[2]); Start-Sleep -Milliseconds 300
        foreach ($how in 'pad', 'wheel') {
            $q = New-Object T+P; [void][T]::GetCursorPos([ref]$q)
            if ($q.x -ne $c[1] -or $q.y -ne $c[2]) { throw 'somebody moved the pointer, stopped' }
            if ([T]::At($c[1], $c[2]) -ne $w) { "$($c[0]): another window lies there, skipped"; continue }
            $a = & $now
            if ($how -eq 'pad') { [T]::Pan(4800, 1200, 30) } else { [T]::Wheel() }
            Start-Sleep -Milliseconds 1300
            $b = & $now
            '{0,-7} {1,-5} moved {2,6} px, {3,3} events' -f $c[0], $how, ($b[0] - $a[0]), ($b[1] - $a[1])
        }
    } }
} finally {
    [T]::Shut()
    if ($w -ne [IntPtr]::Zero) { [T]::Close($w) }
    [void][T]::SetCursorPos($p0.x, $p0.y); [void][T]::SetForegroundWindow($front)
    Start-Sleep 3; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
