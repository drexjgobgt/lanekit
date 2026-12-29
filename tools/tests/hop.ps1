# Opening an app from the Dock: its icon hops until the first window is there. About 15 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
New-Item -ItemType Directory -Force $Out | Out-Null
$slow = "$Out\lk_slow.exe"; Remove-Item $slow -ErrorAction SilentlyContinue
Add-Type -OutputAssembly $slow -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms,System.Drawing 'using System;using System.Windows.Forms;class P{[STAThread]static void Main(){System.Threading.Thread.Sleep(1600);var f=new Form{Text="LKTEST-SLOW",Left=200,Top=120,Width=500,Height=300,StartPosition=FormStartPosition.Manual};var t=new Timer{Interval=3000};t.Tick+=(s,e)=>f.Close();t.Start();Application.Run(f);}}'
Add-Type -ReferencedAssemblies System.Drawing 'using System;using System.Drawing;using System.Runtime.InteropServices;public class HP{public static int[] Grab(int x,int y,int w,int h){using(var b=new Bitmap(w,h))using(var g=Graphics.FromImage(b)){g.CopyFromScreen(x,y,0,0,b.Size);var o=new int[w*h];for(int i=0;i<o.Length;i++)o[i]=b.GetPixel(i%w,i/w).ToArgb();return o;}}public static int Diff(int[] a,int[] b){int n=0;for(int i=0;i<a.Length;i++)if(Math.Abs((a[i]>>8&255)-(b[i]>>8&255))+Math.Abs((a[i]&255)-(b[i]&255))>24)n++;return n;}}'
Begin ('{"onboarded":true,"language":"id","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"magnification":false,"reveal_mode":"always","notifications":false,"pinned":[{"name":"Lambat","command":"' + $slow.Replace('\', '\\').Replace('/', '\\') + '"}]}')
try {
  Start-Sleep 2; $q = @((State).dock.icons)[1]; $x = [int](($q[0] + $q[2]) / 2); $y = [int](($q[1] + $q[3]) / 2)
  [W]::Move(960, 420); Start-Sleep -Milliseconds 500; $rest = [HP]::Grab($x - 6, $q[1] - 12, 12, 10)
  [W]::Move($x, $y); Start-Sleep -Milliseconds 400; [W]::Click($x, $y); $t = [Diagnostics.Stopwatch]::StartNew(); [W]::Move(960, 420)
  $hops = 0; $up = $false; $last = 0; $seen = 0
  while ($t.ElapsedMilliseconds -lt 3800) {
    $n = [HP]::Diff($rest, [HP]::Grab($x - 6, $q[1] - 12, 12, 10)); if ($t.ElapsedMilliseconds -gt 350) { if ($n -gt 40) { if (-not $up) { $hops++ }; $up = $true; $last = $t.ElapsedMilliseconds } elseif ($n -lt 8) { $up = $false } }
    if (-not $seen -and (Get-Process lk_slow -ErrorAction SilentlyContinue | ? { $_.MainWindowHandle -ne 0 })) { $seen = $t.ElapsedMilliseconds }
  }
  # short on purpose: it says the click was heard, and does not go on for as long as the app takes
  Check 'open: the icon hops while the app starts' ($hops -ge 2) "$hops hops"
  Check 'open: and is at rest again within a second' ($seen -gt 0 -and $last -lt 1000) "window after $seen ms, last hop at $last ms"
} finally { Finish }
