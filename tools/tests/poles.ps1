# The song's own volume, the first number of the graphics card, notes in the calendar, the way back from the clipboard.
# Needs a player that plays. Its volume in Windows is put back. About 40 s.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]class En{}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IEn{int a();int GetDef(int f,int r,out IDev d);}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IDev{int Act(ref Guid i,int c,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object o);}
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IMgr{int a();int b();int GetEnum(out ISe e);}
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface ISe{int Count(out int n);int Get(int i,[MarshalAs(UnmanagedType.IUnknown)]out object s);}
[Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IC2{int a();int b();int c();int d();int e();int f();int g();int h();int i();int j();int k();int Pid(out uint p);}
[Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface ISv{int Set(float v,ref Guid g);int Get(out float v);int SetMute([MarshalAs(UnmanagedType.Bool)]bool m,ref Guid g);int GetMute([MarshalAs(UnmanagedType.Bool)]out bool m);}
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IVol{int a();int b();int c();int d();int Set(float f,ref Guid g);int e();int Get(out float f);}
public static class S{
 static IDev D(){IDev d;((IEn)(object)new En()).GetDef(0,1,out d);return d;}
 static object A(Type t){var g=t.GUID;object o;D().Act(ref g,23,IntPtr.Zero,out o);return o;}
 public static int Pc(){float f;((IVol)A(typeof(IVol))).Get(out f);return (int)Math.Round(f*100);}
 static ISv F(string name){ISe e;((IMgr)A(typeof(IMgr))).GetEnum(out e);int n;e.Count(out n);for(int i=0;i<n;i++){object s;e.Get(i,out s);uint p;((IC2)s).Pid(out p);try{if(p!=0&&System.Diagnostics.Process.GetProcessById((int)p).ProcessName==name)return (ISv)s;}catch{}}return null;}
 public static int Vol(string n){var s=F(n);if(s==null)return -1;float f;s.Get(out f);return (int)Math.Round(f*100);} public static bool Mute(string n){bool m;F(n).GetMute(out m);return m;}
 public static void Back(string n,int v,bool m){var s=F(n);var g=Guid.Empty;if(s!=null){s.Set(v/100f,ref g);s.SetMute(m,ref g);}}
 public struct PT{public int x,y;} [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
 [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p); public static uint At(int x,int y){PT p;p.x=x;p.y=y;uint i;GetWindowThreadProcessId(WindowFromPoint(p),out i);return i;}
}
'@
# never click through to somebody else's window
function Tap($x, $y) { [void][W]::SetCursorPos($x, $y); [W]::Move($x, $y); if (-not (Until { [S]::At($x, $y) -eq $lk.Id } 900)) { return }; [W]::Click($x, $y); Start-Sleep -Milliseconds 200 }
function Press($n, $part = 0.5) { $r = (State).notch.cc.$n; if (-not $r) { "  no $n on the screen"; return }; Tap ([int]($r[0] + $part * ($r[2] - $r[0]))) ([int](($r[1] + $r[3]) / 2)) }
$P = @('ytm-rs', 'Spotify') | ? { [S]::Vol($_) -ge 0 } | select -First 1
$pc = [S]::Pc(); if ($P) { $v0 = [S]::Vol($P); $m0 = [S]::Mute($P) }
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","animations":"on","language":"id","color_mode":"dark"}'
try {
  Start-Sleep 5; $m = (State).notch.meter; Check 'closed: a number for the graphics card is kept, and nothing reads on' ($null -ne $m.kept -and $m.seconds -eq 0) "$($m.kind) $($m.kept)"
  Focus $A; Tap 960 14; Check 'the panel opens' (Until { (State).notch.panel }); Start-Sleep -Milliseconds 700
  if ($P -and (Until { (State).notch.player } 4000)) {
    "  player: $((State).notch.player -join ' ')"
    Press 'player-volume' 0.5; Check 'its slider moves the player' (Until { [Math]::Abs([S]::Vol($P) - 50) -le 2 }) "$v0 -> $([S]::Vol($P))"
    Check 'and not the volume of the PC' ([S]::Pc() -eq $pc) "$pc"
    Press 'player-mute'; $on = Until { [S]::Mute($P) }; Press 'player-mute'; Check 'mute and back' ($on -and (Until { -not [S]::Mute($P) }))
    [S]::Back($P, 80, $false); Check 'a change made elsewhere shows up here' (Until { (State).notch.player[1] -eq 80 } 3500)
  } else { 'SKIP no player has a sound' }
  [W]::Screen(280, 0, 1360, 1000, "$Out\media.png")
  Press 'clipboard'; $pg = Until { (State).notch.page -eq 'Clip' }; Start-Sleep -Milliseconds 600; Press 'back'; Check 'the arrow leads back from the clipboard' ($pg -and (Until { -not (State).notch.page }) -and (State).notch.panel); Start-Sleep -Milliseconds 500
  Press 'tab2'; [void](Until { (State).notch.tab -eq 'Calendar' }); Start-Sleep -Milliseconds 500; Press 'day10'; Press 'day-note'
  $own = Until { $q = [uint32]0; [void][W]::GetWindowThreadProcessId((Fg), [ref]$q); $q -eq $lk.Id }; Check 'the note takes the keyboard' $own
  if ($own) { foreach ($v in 0x54, 0x45, 0x53) { Raw @([byte]$v) }; Start-Sleep -Milliseconds 300; [W]::Screen(280, 0, 1360, 1000, "$Out\calendar.png"); Raw @([byte]0x0D) }
  Check 'it is on the disk' (Until { (Test-Path "$Out\LaneKit\days.json") -and (Get-Content "$Out\LaneKit\days.json" -Raw) -match '"\d{4}-\d\d-\d\d": "tes"' }) (Get-Content "$Out\LaneKit\days.json" -Raw -ErrorAction SilentlyContinue)
  Check 'Enter gives the keyboard back' (Until { (Fg) -eq $A })
} finally { Finish; if ($P) { [S]::Back($P, $v0, $m0); "restored: $P $([S]::Vol($P))/$v0 mute $([S]::Mute($P))/$m0" } }
