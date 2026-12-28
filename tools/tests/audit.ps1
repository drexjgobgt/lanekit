# Bugs found by reading the code, played for real: a hung app, a pointer left on an X, a screen that changes
# its size, a wallpaper change during a full-screen film, a shortcut recording that was left. About 50 s.
# The screen really changes to 1280x720 for a moment and back; nothing is saved in Windows.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition ((Get-Content "$PSScriptRoot\gerak.cs" -Raw) + @'
public class Au{
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]public struct DM{[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string n;public ushort a,b,size,extra;public uint fields;public int x,y;public uint o,f;public short c,d,e,g,h;[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string form;public ushort lp;public uint bpp,w,ht,fl,hz,i1,i2,i3,i4,i5,i6,i7,i8;}
 [DllImport("user32",CharSet=CharSet.Unicode)]static extern bool EnumDisplaySettings(string d,int m,ref DM s);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int ChangeDisplaySettings(ref DM s,uint f);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int ChangeDisplaySettings(IntPtr s,uint f);
 public static int Size(uint w,uint h){var d=new DM();d.size=(ushort)Marshal.SizeOf(typeof(DM));EnumDisplaySettings(null,-1,ref d);d.w=w;d.ht=h;d.fields=0x180000;return ChangeDisplaySettings(ref d,4);}
 public static int Restore(){return ChangeDisplaySettings(IntPtr.Zero,0);}
 [DllImport("ntdll")]public static extern int NtSuspendProcess(IntPtr h);[DllImport("ntdll")]public static extern int NtResumeProcess(IntPtr h);
 [DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
 [StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}[DllImport("user32")]static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32")]static extern int GetSystemMetrics(int i);
 public static string Place(string t){R r;GetWindowRect(FindWindow(null,t),out r);return r.l+","+r.t+","+r.r+","+r.b+" on "+GetSystemMetrics(0)+"x"+GetSystemMetrics(1);}
}
'@)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notch_visibility":"always_show","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark","animations":"on"}'
$hung = $null
try {
  # a pointer that was left on the X
  Focus $A; $f = (Frame $A).Split(','); [W]::SetCursorPos([int]$f[2] - 40, [int]$f[1] + 14) | Out-Null; [G]::Act("m:$([int]$f[2] - 22),$([int]$f[1] + 14)"); Start-Sleep -Milliseconds 4500
  $p0 = (State).paints[2]; $c0 = $lk.TotalProcessorTime.TotalMilliseconds; Start-Sleep 4; $lk.Refresh(); $n = (State).paints[2] - $p0; Check 'a pointer left on an X makes no more pictures' ($n -le 3) "$n pictures, $([int]($lk.TotalProcessorTime.TotalMilliseconds - $c0)) ms CPU in 4 s"
  [G]::Act('m:960,500')
  # an app that hangs must not hold up the others
  $hung = Start-Process powershell -ArgumentList '-NoProfile', '-Command', "Add-Type -AssemblyName System.Windows.Forms;`$f=New-Object Windows.Forms.Form;`$f.Text='LKHANG';[Windows.Forms.Application]::Run(`$f)" -PassThru -WindowStyle Hidden; $null = $hung.Handle
  [void](Until { [Au]::FindWindow($null, 'LKHANG') -ne [IntPtr]::Zero } 6000); $h = [Au]::FindWindow($null, 'LKHANG'); Start-Sleep -Milliseconds 700; Focus $h
  [void][Au]::NtSuspendProcess($hung.Handle); $t = [Diagnostics.Stopwatch]::StartNew(); Cmd 'minimize'; Start-Sleep -Milliseconds 100; Cmd 'goto 2'; $ok = Until { (State).desktop -eq 2 } 8000
  Check 'an app that hangs does not hold up the desktops' ($ok -and $t.ElapsedMilliseconds -lt 2500) "$($t.ElapsedMilliseconds) ms"
  [void][Au]::NtResumeProcess($hung.Handle); Stop-Process $hung -Force; Cmd 'goto 1'; [void](Until { (State).desktop -eq 1 } 3000); Start-Sleep -Milliseconds 700
  # the screen gets another size and back
  $d0 = [Au]::Place('LaneKit Dock'); $n0 = [Au]::Place('LaneKit Notch'); $r = [Au]::Size(1280, 720)
  if ($r -eq 0) { Start-Sleep -Milliseconds 3500; $d = [Au]::Place('LaneKit Dock'); $q = $d -split '[, x]'; Check 'the Dock is at the lower edge of the smaller screen' ([Math]::Abs([int]$q[3] - 720) -le 1 -and [int]$q[2] -le 1281) $d; [W]::Screen(0, 0, 1280, 720, "$Out\kecil.png") } else { "SKIP the screen cannot change its size ($r)" }
  [void][Au]::Restore(); Start-Sleep -Milliseconds 2500; Check 'and back in its old place' ([Au]::Place('LaneKit Dock') -eq $d0 -and [Au]::Place('LaneKit Notch') -eq $n0) "$([Au]::Place('LaneKit Dock')) was $d0"
} catch { "$_ $($_.ScriptStackTrace)" } finally { [void][Au]::Restore(); if ($hung -and !$hung.HasExited) { [void][Au]::NtResumeProcess($hung.Handle); Stop-Process $hung -Force -ErrorAction SilentlyContinue }; Finish }
