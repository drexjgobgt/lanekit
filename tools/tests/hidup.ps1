# The living wallpaper: behind the icons, videos too, still when nobody sees it, and gone without a
# trace. Needs a clear desktop (windows are minimised and brought back) and no mouse.
# -Film: a folder with one .mp4 and one .webm. The wallpaper of this PC is put back at the end.
param([string]$Exe, [string]$Out, [string]$Film = 'D:\Projek\lk-gauntlet\out\live\film')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null; $Out = (Resolve-Path $Out).Path
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"; Add-Type -AssemblyName System.Drawing
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Lv{
[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowW(string a,string b);
[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowExW(IntPtr p,IntPtr c,string a,string b);
[DllImport("user32")]public static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr a,IntPtr b,uint f,uint t,out IntPtr r);
[DllImport("user32")]public static extern IntPtr GetWindow(IntPtr h,uint k);[DllImport("user32",CharSet=CharSet.Unicode)]public static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
[DllImport("user32",CharSet=CharSet.Unicode)]public static extern bool SystemParametersInfoW(uint a,uint n,StringBuilder s,uint f);
[DllImport("user32")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
public static string Cls(IntPtr h){var s=new StringBuilder(99);GetClassNameW(h,s,99);return s.ToString();}
public static string Wall(){var s=new StringBuilder(520);SystemParametersInfoW(0x73,520,s,0);return s.ToString();}
public static string Order(){string o="";IntPtr p=FindWindowW("Progman",null);for(IntPtr c=GetWindow(p,5);c!=IntPtr.Zero;c=GetWindow(c,2))o+=Cls(c)+" ";return o;}
public static int Ask(uint m){IntPtr r;IntPtr w=FindWindowW("LaneKitLive",null);if(w==IntPtr.Zero)return -1;SendMessageTimeoutW(w,m,IntPtr.Zero,IntPtr.Zero,2,500,out r);return (int)r;}
public static uint Pid(){uint p=0;IntPtr w=FindWindowW("LaneKitLive",null);if(w!=IntPtr.Zero)GetWindowThreadProcessId(w,out p);return p;}}'
$orig = [Lv]::Wall(); "wallpaper before: $orig"; [IO.File]::WriteAllText("$Out\wallpaper-before.txt", $orig)
function Pic { $i = New-Object Drawing.Bitmap 480, 270; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(200, 300, 0, 0, $i.Size); $g.Dispose(); $i }
function Mean($i) { $s = New-Object Drawing.Bitmap $i, 8, 6; $r = 0; $g = 0; $b = 0; foreach ($x in 0..7) { foreach ($y in 0..5) { $c = $s.GetPixel($x, $y); $r += $c.R; $g += $c.G; $b += $c.B } }; $s.Dispose(); $i.Dispose(); @([int]($r / 48), [int]($g / 48), [int]($b / 48)) }
function Differ { $a = Pic; Start-Sleep -Milliseconds 400; $b = Pic; $n = 0; for ($x = 0; $x -lt 480; $x += 3) { for ($y = 0; $y -lt 270; $y += 3) { $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y); if ([Math]::Abs($p.G - $q.G) -gt 12) { $n++ } } }; $a.Dispose(); $b.Dispose(); $n }
function Shot($n) { $i = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$Out\$n.png"); $i.Dispose(); $g.Dispose() }
function Conf { Get-Content "$Out\LaneKit\config.json" -Raw | ConvertFrom-Json }
function Rate { $a = [Lv]::Ask(0x8002); $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 2; [Math]::Round(([Lv]::Ask(0x8002) - $a) / $t.Elapsed.TotalSeconds, 1) }
$sh = New-Object -ComObject Shell.Application
try {
  $f = $Film.Replace('\', '\\')
  Begin "{`"onboarded`":true,`"hide_taskbar`":true,`"touchpad_enabled`":false,`"auto_takeover_windows_gestures`":false,`"notifications`":false,`"show_music`":false,`"language`":`"id`",`"live_effect`":`"petals`",`"live_amount`":100,`"wallpaper_folder`":`"$f`",`"current_wallpaper`":`"Bara`"}"
  $sh.MinimizeAll(); Start-Sleep 1
  Check 'it starts with LaneKit' (Until { [Lv]::Pid() -ne 0 } 4000)
  $o = [Lv]::Order(); Check 'right under the icons and over the wallpaper' ($o -match 'SHELLDLL_DefView LaneKitLiveView') $o
  Start-Sleep 1; $d = Differ; Check 'petals move on the desktop' ($d -gt 40) "$d places"; $r = Rate; Check 'as often as the screen' ($r -gt 55) "$r a second"; Shot 'petals'
  # another wallpaper: over into it, never through black or through the bare desktop
  $a = Mean (Pic); $list = @(); Cmd 'set wallpaper_folder ""' ; Cmd "set wallpaper_folder $($f | ConvertTo-Json)"; Cmd 'wall_random'
  $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 3500) { $list += , (Mean (Pic)); Start-Sleep -Milliseconds 15 }
  $z = $list[-1]; $bad = 0; foreach ($m in $list) { foreach ($k in 0..2) { if ($m[$k] -lt [Math]::Min($a[$k], $z[$k]) - 14 -or $m[$k] -gt [Math]::Max($a[$k], $z[$k]) + 14) { $bad++; break } } }
  Check 'a new wallpaper comes up over the old one' ($bad -eq 0 -and "$a" -ne "$z") "$($list.Count) looks, $bad outside, $a to $z"
  Cmd 'set live_effect "snow"'; Start-Sleep 2; Shot 'snow'; Check 'another effect' ((Differ) -gt 15)
  # videos of the folder: after the last landscape comes the first file
  Cmd 'set current_wallpaper "Bara"'; Start-Sleep -Milliseconds 500; Cmd 'wall_next'
  Check 'a video from the collection plays' (Until { [Lv]::Ask(0x8003) -eq 2 } 9000); Start-Sleep 1
  $w = [Lv]::Wall(); Check 'Windows itself has a still of it' ($w -like '*LaneKit\live\*.jpg' -and (Test-Path $w)) $w; Check 'and the settings know it' ((Conf).live_video -like '*t.mp4')
  Shot 'video'; Cmd 'set live_effect "none"'; Start-Sleep 1; $r = Rate; Check 'alone it is painted as often as it was filmed' ($r -gt 27 -and $r -lt 33) "$r a second"
  $p = Get-Process -Id ([Lv]::Pid()); "  video: $([int]($p.PrivateMemorySize64/1MB)) MB private"
  Cmd 'wall_next'; Check 'the next is a webm' (Until { (Conf).live_video -like '*t.webm' -and [Lv]::Ask(0x8003) -eq 2 } 9000)
  # nobody can see it
  Add-Type -AssemblyName System.Windows.Forms; $c = New-Object Windows.Forms.Form; $c.FormBorderStyle = 'None'; $c.BackColor = 'Black'; $c.ShowInTaskbar = $false; $c.StartPosition = 'Manual'; $c.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $c.Show(); $c.Refresh()
  Check 'covered: it stands still' (Until { [Windows.Forms.Application]::DoEvents(); [Lv]::Ask(0x8003) -eq 1 } 2500)
  $p.Dispose(); $p = Get-Process -Id ([Lv]::Pid()); $c1 = $p.TotalProcessorTime.TotalMilliseconds; $n1 = [Lv]::Ask(0x8002); Start-Sleep 5; $p.Refresh(); $u = ($p.TotalProcessorTime.TotalMilliseconds - $c1) / 50; Check 'and costs next to nothing' ($u -lt 1 -and [Lv]::Ask(0x8002) -eq $n1) "$([Math]::Round($u,2)) % of one core"
  $c.Close(); Check 'seen again: it goes on' (Until { [Windows.Forms.Application]::DoEvents(); [Lv]::Ask(0x8003) -eq 2 } 2500)
  # somebody picks a picture in Windows
  $pic = (Get-ChildItem "$env:windir\Web\Wallpaper" -Recurse -Include *.jpg | select -First 1).FullName
  [void][WP]::SystemParametersInfo(20, 0, $pic, 3); Check 'a picture chosen in Windows ends the video' (Until { -not (Conf).live_video -and [Lv]::Pid() -eq 0 } 5000) "$((Conf).live_video)"
  Check 'and stays' ([Lv]::Wall() -eq $pic)
  Cmd 'set live_effect "rain"'; Check 'it starts again when it is wanted' (Until { [Lv]::Ask(0x8002) -gt 5 } 4000); Start-Sleep 1; Shot 'rain'
  Cmd 'set live_effect "none"'; Check 'and ends when it is not' (Until { [Lv]::Pid() -eq 0 } 4000)
  Cmd 'set live_effect "stars"'; [void](Until { [Lv]::Ask(0x8002) -gt 5 } 4000); Cmd 'quit'; [void]$lk.WaitForExit(4000)
  $gone = Until { [Lv]::Pid() -eq 0 } 3000; $script:res += [pscustomobject]@{ ok = $gone; test = 'gone after quit'; detail = '' }; "$(if($gone){'PASS'}else{'FAIL'}) gone after quit"
  $script:lk = Start-Process $Exe -PassThru; $null = $lk.Handle; [void](Until { [Lv]::Ask(0x8002) -gt 5 } 8000); Stop-Process -Id $lk.Id -Force
  Check 'gone after a crash (force)' (Until { [Lv]::Pid() -eq 0 -and [Lv]::Order() -notmatch 'LaneKitLiveView' } 4000) ([Lv]::Order())
  if (Test-Path "$Out\LaneKit\live-error.txt") { Get-Content "$Out\LaneKit\live-error.txt" }
} catch { "$_ $($_.ScriptStackTrace)" } finally { [void][WP]::SystemParametersInfo(20, 0, $orig, 3); $sh.UndoMinimizeAll(); Finish; "wallpaper after: $([Lv]::Wall())" }
