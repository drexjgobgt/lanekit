# Clicks the Control Center like a person and reads the result from Windows itself. -Only tiles or -Only open runs half of it, about 40 s each.
# Wi-Fi, Bluetooth and the power actions are never clicked. Volume, brightness and power mode are put back.
param([string]$Exe, [string]$Out, [string]$Only = '')
if (Get-Process snapylane -ErrorAction SilentlyContinue) { throw 'SnapyLane is running' }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport,Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVol{ int a();int b();int c();int d(); int SetMasterVolumeLevelScalar(float f,ref Guid g); int e(); int GetMasterVolumeLevelScalar(out float f); int f1();int g1();int h1();int i1(); int SetMute([MarshalAs(UnmanagedType.Bool)]bool m,ref Guid g); int GetMute([MarshalAs(UnmanagedType.Bool)]out bool m);}
[ComImport,Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDev{ int Activate(ref Guid i,int c,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object o);}
[ComImport,Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnum{ int x(); int GetDefaultAudioEndpoint(int f,int r,out IDev d);}
[ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MM{}
public class Sys{
 static IVol V(){IDev d;((IEnum)new MM()).GetDefaultAudioEndpoint(0,0,out d);var g=typeof(IVol).GUID;object o;d.Activate(ref g,23,IntPtr.Zero,out o);return (IVol)o;}
 public static int Vol(){float f;V().GetMasterVolumeLevelScalar(out f);return (int)Math.Round(f*100);} public static bool Mute(){bool m;V().GetMute(out m);return m;}
 static IVol M(){IDev d;((IEnum)new MM()).GetDefaultAudioEndpoint(1,0,out d);var g=typeof(IVol).GUID;object o;d.Activate(ref g,23,IntPtr.Zero,out o);return (IVol)o;} public static object Mic(){try{bool m;M().GetMute(out m);return m;}catch{return null;}} public static void SetMic(bool m){var g=Guid.Empty;M().SetMute(m,ref g);}
 public static void Set(int v,bool m){var g=Guid.Empty;V().SetMasterVolumeLevelScalar(v/100f,ref g);V().SetMute(m,ref g);}
 [DllImport("powrprof")] static extern uint PowerGetEffectiveOverlayScheme(out Guid g); [DllImport("powrprof")] static extern uint PowerSetActiveOverlayScheme(ref Guid g);
 public static string Pow(){Guid g;PowerGetEffectiveOverlayScheme(out g);return g.ToString();} public static void SetPow(string s){var g=new Guid(s);PowerSetActiveOverlayScheme(ref g);}
 public struct PT{public int x,y;} [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
 [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p); public static uint At(int x,int y){PT p;p.x=x;p.y=y;uint i;GetWindowThreadProcessId(WindowFromPoint(p),out i);return i;}
}
'@
function Lcd { (Get-CimInstance -Namespace root/wmi WmiMonitorBrightness -ErrorAction SilentlyContinue | select -First 1).CurrentBrightness }
# never click through to somebody else's window
$script:last = $null; $script:nudged = 0
function Tap($x, $y) { $q = New-Object Drawing.Point; [void][W]::GetCursorPos([ref]$q); if ($last -and ([Math]::Abs($q.X - $last[0]) + [Math]::Abs($q.Y - $last[1])) -gt 2) { $script:nudged++ }; $script:last = @($x, $y); [W]::SetCursorPos($x, $y) | Out-Null; [W]::Move($x, $y); if (-not (Until { [Sys]::At($x, $y) -eq $lk.Id } 800)) { return $false }; [W]::Click($x, $y); Start-Sleep -Milliseconds 120; $true }
function Panel { if (-not (State).notch.panel) { [void](Tap 960 14); [void](Until { (State).notch.panel }) }; Start-Sleep -Milliseconds 450 }
function Spot($n) { $r = (State).notch.cc.$n; if ($r) { , @($r) } }
function Mid($r) { [int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2) }
function Press($n) { $r = Spot $n; if (-not $r) { "  no $n on the screen"; return }; $m = Mid $r; if ($n -match '^(wifi|bluetooth|power|timer)$') { $m[0] = $r[0] + 60 }; [void](Tap $m[0] $m[1]); Start-Sleep -Milliseconds 60 }
function Conf { Get-Content "$Out\LaneKit\config.json" -Raw | ConvertFrom-Json }
$v0 = [Sys]::Vol(); $m0 = [Sys]::Mute(); $l0 = Lcd; $p0 = [Sys]::Pow(); $mic0 = [Sys]::Mic()
Begin '{"onboarded":true,"hide_taskbar":false,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"notch_visibility":"always_show","notif_panel_open":true,"language":"id","color_mode":"dark"}'
try {
  if (-not $Only -or $Only -eq 'tiles') {
  Start-Sleep -Milliseconds 1500
  Panel; Check 'a click on the Notch opens the panel' (State).notch.panel
  $r = Spot 'volume'; [void](Tap ([int]($r[0] + 0.6 * ($r[2] - $r[0]))) (Mid $r)[1]); Check 'volume slider moves the real volume' (Until { [Math]::Abs([Sys]::Vol() - 60) -le 2 }) "$v0 -> $([Sys]::Vol())"; [Sys]::Set($v0, $m0)
  if ($null -ne $l0) { $r = Spot 'brightness'; [void](Tap ([int]($r[0] + 0.4 * ($r[2] - $r[0]))) (Mid $r)[1]); Check 'brightness slider moves the real brightness' (Until { [Math]::Abs((Lcd) - 40) -le 3 }) "$l0 -> $(Lcd)"; [void](Tap ([int]($r[0] + $l0 / 100 * ($r[2] - $r[0]))) (Mid $r)[1]); Start-Sleep -Milliseconds 300 }
  Press 'mute'; $on = Until { [Sys]::Mute() -ne $m0 }; Press 'mute'; Check 'the speaker sign mutes and gives back' ($on -and (Until { [Sys]::Mute() -eq $m0 }))
  # ---- pages that grow out of their tile
  Press 'power'; $pg = Until { (State).notch.page -eq 'Mode' }; Start-Sleep -Milliseconds 450; $seen = @(); 0..2 | % { Press "mode$_"; Start-Sleep -Milliseconds 500; $seen += [Sys]::Pow() }
  Check 'power mode: each of the three choices works' ($pg -and @($seen | sort -Unique).Count -eq 3) (($seen | % { $_.Substring(0, 4) }) -join ' '); [Sys]::SetPow($p0)
  Press 'back'; Check 'the arrow leads back to the tiles' (Until { -not (State).notch.page }); Start-Sleep -Milliseconds 450
  Press 'mixer'; $pg = Until { (State).notch.page -eq 'Sound' -and (Spot 'out0') }; Start-Sleep -Milliseconds 700; Check 'sound page lists the speakers' $pg; [W]::Screen(280, 0, 1360, 900, "$Out\sound.png"); Press 'back'; Start-Sleep -Milliseconds 500
  Press 'timer'; [void](Until { Spot 'start' }); Start-Sleep -Milliseconds 450; Press 'min5'; Start-Sleep -Milliseconds 150; Press 'start'; $t5 = Until { (State).notch.timer -ge 295 }; Start-Sleep -Milliseconds 200; Press 'plus5'; $t10 = Until { (State).notch.timer -ge 590 }; Press 'stop'
  Check 'timer starts, takes 5 minutes more, and stops' ($t5 -and $t10 -and (Until { $null -eq (State).notch.timer })); Press 'back'; Start-Sleep -Milliseconds 500
  Press 'off'; $pg = Until { (State).notch.page -eq 'Off' }; Start-Sleep -Milliseconds 450; [W]::Screen(280, 0, 1360, 700, "$Out\power.png"); Press 'back'; Check 'power menu opens and closes' ($pg -and (Until { -not (State).notch.page })); Start-Sleep -Milliseconds 450
  # ---- switches
  Press 'awake'; $on = Until { (State).notch.awake }; Press 'awake'; Check 'keep awake on and off' ($on -and (Until { -not (State).notch.awake }))
  if ($null -ne $mic0) { Press 'mic'; $on = Until { [Sys]::Mic() -ne $mic0 }; Press 'mic'; Check 'microphone muted and back, read from Windows' ($on -and (Until { [Sys]::Mic() -eq $mic0 })) } else { 'SKIP no microphone' }
  Press 'game'; $on = Until { -not (Conf).shortcuts_enabled }; Focus $A; Keys 0xA4, 0x53; Start-Sleep -Milliseconds 500; $still = [W]::IsWindowVisible($A)
  Panel; Press 'game'; Check 'game mode pauses the shortcuts and gives them back' ($on -and $still -and (Until { (Conf).shortcuts_enabled }))
  Panel; Press 'quiet'; $on = Until { (Conf).notif_quiet }; Press 'quiet'; Check 'do not disturb on and off' ($on -and (Until { -not (Conf).notif_quiet }))
  Press 'dark'; $on = Until { (Conf).color_mode -eq 'light' }; Start-Sleep -Milliseconds 300; [W]::Screen(280, 0, 1360, 700, "$Out\light.png"); Press 'dark'; Check 'light and dark' ($on -and (Until { (Conf).color_mode -eq 'dark' }))
  Press 'bell'; $r = Until { -not (State).notch.notes_page }; Press 'bell'; Check 'bell hides and shows the notification side' ($r -and (Until { (State).notch.notes_page }))
  }
  if (-not $Only -or $Only -eq 'open') {
  foreach ($b in @('Clip', 'clipboard'), @('Wall', 'wallpaper'), @('Apps', 'apps'), @('Mission', 'mission'), @('Search', 'search'), @('Capture', 'capture')) {
    Panel; Press $b[1]; $ok = Until { "$((State).overlay)" -like "$($b[0])*" }; Cmd 'escape'; Check "button opens $($b[0])" ($ok -and (Until { -not (State).overlay })); Start-Sleep -Milliseconds 250
  }
  # our own notification: how fast it shows, then remove it with its X
  $n0 = (State).notes; $id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
  [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>LaneKit test</text><text>ini cuma tes</text></binding></visual><audio silent="true"/></toast>')
  $t = [Diagnostics.Stopwatch]::StartNew(); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show((New-Object Windows.UI.Notifications.ToastNotification $x))
  $ok = Until { (State).notes -eq $n0 + 1 } 6000; Check 'a new notification arrives' $ok "$($t.ElapsedMilliseconds) ms"
  if ($ok) { Panel; [W]::Screen(280, 0, 1360, 700, "$Out\toast.png"); Press 'note0x'; $gone = Until { (State).notes -eq $n0 }; Start-Sleep -Milliseconds 300
    Check 'its X removes it here and in Windows' ($gone -and @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($id)).Count -eq 0) }
  if ((State).playing) { Panel; Press 'play'; $a1 = Until { -not (State).playing } 3000; Start-Sleep -Milliseconds 300; Press 'play'; Check 'pause and play the song' ($a1 -and (Until { (State).playing } 3000)) } else { 'SKIP no song is playing' }
  Panel; Press 'settings'; Check 'gear opens Settings' (Until { (State).settings })
  [void](Until { [bool]([W]::List($lk.Id) -match 'LaneKit Settings') }); Start-Sleep -Milliseconds 500; $w = [W]::List($lk.Id) | ? { $_ -match 'LaneKit Settings' } | select -First 1; if ($w) { [void][W]::PostMessage([IntPtr][int64]$w.Split('|')[0], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
  Check 'Settings closes' (Until { -not (State).settings -and -not ([W]::List($lk.Id) -match 'LaneKit Settings') })
  # turning the Notch and Dock off really removes the windows; back on they let clicks through
  [void][W]::SetCursorPos(960, 600); [W]::Move(960, 600); Start-Sleep -Milliseconds 700
  foreach ($w in @('notch', 'Notch', 400, 400), @('dock', 'Dock', 60, 940)) {
    Cmd "set $($w[0])_enabled false"; $off = Until { -not ([W]::List($lk.Id) -match "LaneKit $($w[1])") } 3000
    Cmd "set $($w[0])_enabled true"; $on = Until { [bool]([W]::List($lk.Id) -match "LaneKit $($w[1])") } 3000; Start-Sleep -Milliseconds 900
    Check "$($w[1]) off and on again" ($off -and $on -and [Sys]::At($w[2], $w[3]) -ne $lk.Id) "off=$off on=$on through=$([Sys]::At($w[2],$w[3]) -ne $lk.Id)"
  }
  }
} finally { "cursor moved by someone else: $nudged times"; Finish; [Sys]::Set($v0, $m0); [Sys]::SetPow($p0); if ($null -ne $mic0) { [Sys]::SetMic($mic0) }; "restored: volume $([Sys]::Vol())/$v0 mute $([Sys]::Mute())/$m0, brightness $(Lcd)/$l0, power $([Sys]::Pow() -eq $p0)" }
