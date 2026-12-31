# The microphones and the two speakers, read back from Windows by this script itself. Every mute and
# the speaker in use are put back at the end. Not while the PC is in a call.
param([string]$Exe, [string]$Out)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged'
if (Get-ChildItem $k -ErrorAction SilentlyContinue | ? { (Get-ItemProperty $_.PSPath).LastUsedTimeStop -eq 0 }) { 'STOP a program is using the microphone'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type @'
using System;using System.Collections.Generic;using System.Runtime.InteropServices;
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IEnum{int EnumAudioEndpoints(int f,int m,out IColl c);int GetDefaultAudioEndpoint(int f,int r,out IDev d);}
[Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IColl{int GetCount(out int n);int Item(int i,out IDev d);}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IDev{int Activate(ref Guid g,int c,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object o);int OpenPropertyStore(int a,out IntPtr s);int GetId([MarshalAs(UnmanagedType.LPWStr)]out string s);}
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]interface IVol{int a();int b();int c();int SetMasterVolumeLevel(float v,IntPtr g);int d(float v,IntPtr g);int e(out float v);int GetScalar(out float v);int f(int i,float v,IntPtr g);int g(int i,float v,IntPtr h);int h(int i,out float v);int i(int j,out float v);int SetMute([MarshalAs(UnmanagedType.Bool)]bool m,IntPtr g);int GetMute([MarshalAs(UnmanagedType.Bool)]out bool m);}
[ComImport,Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]class Enu{}
public class Au{static IEnum E(){return (IEnum)new Enu();}static IVol V(IDev d){var g=new Guid("5CDF2C82-841E-4546-9722-0CF74078229A");object o;d.Activate(ref g,23,IntPtr.Zero,out o);return (IVol)o;}
 public static string Def(int flow,int role){IDev d;if(E().GetDefaultAudioEndpoint(flow,role,out d)!=0)return "";string s;d.GetId(out s);return s;}
 public static SortedDictionary<string,bool> Mics(){var r=new SortedDictionary<string,bool>();IColl c;E().EnumAudioEndpoints(1,1,out c);int n;c.GetCount(out n);for(int i=0;i<n;i++){IDev d;c.Item(i,out d);string s;d.GetId(out s);bool m;V(d).GetMute(out m);r[s]=m;}return r;}
 public static void Mute(string id,bool on){IColl c;E().EnumAudioEndpoints(1,1,out c);int n;c.GetCount(out n);for(int i=0;i<n;i++){IDev d;c.Item(i,out d);string s;d.GetId(out s);if(s==id)V(d).SetMute(on,IntPtr.Zero);}}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen(); $was = [Au]::Mics(); $main = [Au]::Def(1, 0); $out0 = [Au]::Def(0, 1)
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"edge_hover","notch_visibility":"always_show","notifications":false,"show_music":false,"language":"id","color_mode":"dark"}'
function All($on) { $m = [Au]::Mics(); @($m.Values | ? { $_ -ne $on }).Count -eq 0 }
function Text($m) { ($m.GetEnumerator() | % { "$(if ($_.Value) { 'x' } else { '-' })" }) -join '' }
function Mic { (State).notch.mic -join ',' }
function Tap($x, $y) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("m:$x,$y"); [void](Until { $s = New-Object Text.StringBuilder 200; [void][W]::GetWindowText([G]::Root($x, $y), $s, 200); "$s" -eq 'LaneKit Notch' } 1500); Start-Sleep -Milliseconds 120; [W]::Click($x, $y) }
try {
  foreach ($i in @($was.Keys)) { [Au]::Mute($i, $false) }; $odd = @($was.Keys | ? { $_ -ne $main })[0]; [Au]::Mute($odd, $true)
  Check 'it knows the microphones are on' (Until { (Mic) -eq 'False,False' }) "$($was.Count) microphones"; $before = Text ([Au]::Mics())
  [W]::SetCursorPos(960, 640) | Out-Null; Focus $A; $t = [Diagnostics.Stopwatch]::StartNew(); Keys @(0xA4, 0xA0, 0x4D); $ok = Until { All $true }; $ms = $t.ElapsedMilliseconds
  Check 'Alt Shift M mutes every one of them in Windows' $ok "$(Text ([Au]::Mics())) after $ms ms with the keys"
  Check 'LaneKit says the same, with a message' ((Until { (Mic) -eq 'True,True' }) -and (State).notch.hud -eq 'Sign') "$(Mic) $((State).notch.hud)"; [W]::Screen(560, 0, 800, 120, "$Out\mute.png")
  Start-Sleep -Milliseconds 2000; [W]::Screen(560, 0, 800, 120, "$Out\muted.png"); Cmd 'mic'; $ok = Until { (Text ([Au]::Mics())) -eq $before }; Check 'and back: the one that was muted before stays muted' $ok "$before $(Text ([Au]::Mics()))"
  [void](Until { (Mic) -eq 'False,False' }); $t.Restart(); [Au]::Mute($main, $true); $ok = Until { (Mic) -eq 'True,False' -or (Mic) -eq 'True,True' }; Check 'muted by another program: the sign follows' $ok "$(Mic) after $($t.ElapsedMilliseconds) ms, asking included"
  Start-Sleep -Milliseconds 1900; [W]::Screen(560, 0, 800, 120, "$Out\part.png"); $q = (State).notch.signs[1]; if ($q[2]) { Tap ([int](($q[0] + $q[2]) / 2)) ([int](($q[1] + $q[3]) / 2)); Check 'a click on the sign wakes it' (Until { -not [Au]::Mics()[$main] }) "$(Text ([Au]::Mics()))" } else { Check 'a click on the sign wakes it' $false 'no place' }
  $bad = 0; for ($i = 1; $i -le 20; $i++) { Cmd 'mic'; Start-Sleep -Milliseconds 90 }; Start-Sleep -Milliseconds 500; $m = [Au]::Mics(); Check 'twenty times quickly: LaneKit and Windows agree' ((Mic) -eq "$($m[$main]),$(@($m.Values | ? { -not $_ }).Count -eq 0)") "$(Mic) $(Text $m)"
  # ---- speakers
  $l = @((State).notch.outs); $two = @($l | ? { -not $_[2] }); "speakers $($l.Count), of software $(@($l | ? { $_[2] }).Count)"
  if ($two.Count -ge 2) {
    $t.Restart(); Cmd 'speaker'; $ok = Until { [Au]::Def(0, 1) -ne $out0 }; $ms = $t.ElapsedMilliseconds; $n = [Au]::Def(0, 1); Check 'the other speaker, in every role' ($ok -and $n -eq [Au]::Def(0, 0) -and $n -eq [Au]::Def(0, 2) -and $n -in ($two | % { $_[3] })) "after $ms ms"
    Check 'LaneKit says the same, with a message' ((Until { @((State).notch.outs | ? { $_[1] })[0][3] -eq $n }) -and (State).notch.hud -eq 'Sign'); [W]::Screen(560, 0, 800, 120, "$Out\speaker.png")
    Cmd 'control_center'; Start-Sleep -Milliseconds 1100; $q = (State).notch.cc.speaker; Tap ([int](($q[0] + $q[2]) / 2)) ([int](($q[1] + $q[3]) / 2)); $ok = Until { [Au]::Def(0, 1) -ne $n }; Start-Sleep -Milliseconds 400; [W]::Screen(560, 0, 800, 1000, "$Out\pill.png"); Cmd 'control_center'
    Check 'the button in the Control Center goes on to the next' $ok; if ([Au]::Def(0, 1) -ne $out0) { Cmd 'speaker'; [void](Until { [Au]::Def(0, 1) -eq $out0 }) }
    Check 'the speaker from before plays again' ([Au]::Def(0, 1) -eq $out0)
  }
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  foreach ($i in @($was.Keys)) { [Au]::Mute($i, $was[$i]) }; Finish; if ((Text ([Au]::Mics())) -ne (Text $was) -or [Au]::Def(0, 1) -ne $out0) { 'NOT PUT BACK' } else { 'microphones and speaker as before' } }
