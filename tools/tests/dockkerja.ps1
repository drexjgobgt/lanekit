# The Dock at work: live pictures of the windows over an icon (go to one, close one), files dropped on
# an icon, the number of notifications. What happened is asked from Windows. A small program is made for
# it: a window that changes its colour, and that writes down which file it was opened with. Mouse, about 50 s.
param([string]$Exe, [string]$Out, [string]$Place = "bottom")
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @'
using System;using System.Drawing;using System.Threading;using System.Windows.Forms;using System.Collections.Specialized;using System.Runtime.InteropServices;
public class Dg{ public static string File;public static string Did="";static Form f;[DllImport("user32")]public static extern bool IsWindow(IntPtr h);
 public static void Show(){var e=new ManualResetEvent(false);var t=new Thread(()=>{f=new Form{Text="LK drag",FormBorderStyle=FormBorderStyle.None,StartPosition=FormStartPosition.Manual,ShowInTaskbar=false,TopMost=true,Bounds=new Rectangle(1500,500,120,120),BackColor=Color.Gold};
  f.MouseDown+=(s,a)=>{var c=new StringCollection();c.Add(File);var d=new DataObject();d.SetFileDropList(c);Did=f.DoDragDrop(d,DragDropEffects.All).ToString();};f.Shown+=(s,a)=>e.Set();Application.Run(f);});t.SetApartmentState(ApartmentState.STA);t.IsBackground=true;t.Start();e.WaitOne();}
 public static Color At(int x,int y){using(var b=new Bitmap(1,1)){using(var g=Graphics.FromImage(b))g.CopyFromScreen(x,y,0,0,new Size(1,1));return b.GetPixel(0,0);}}}
'@
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
$tag = Get-Random -Maximum 99999; $stem = "LKOpen$tag"; $app = "$Out\$stem.exe"; $said = "$Out\opened.txt"; Remove-Item $said, "$Out\LKOpen*.exe" -ErrorAction SilentlyContinue
Add-Type -OutputAssembly $app -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;using System.IO;using System.Drawing;using System.Windows.Forms;
class T{[STAThread]static void Main(string[] a){var log=Path.Combine(Path.GetDirectoryName(Application.ExecutablePath),"opened.txt");if(a.Length>0){File.AppendAllText(log,string.Join("|",a)+"\n");return;}
var f=new Form{Text="LKTEST-D",StartPosition=FormStartPosition.Manual,Bounds=new Rectangle(1000,80,480,300),BackColor=Color.Black};var t=new Timer{Interval=300};t.Tick+=(o,e)=>f.BackColor=f.BackColor==Color.Black?Color.White:Color.Black;t.Start();Application.Run(f);}}
'@
$aumid = "LaneKit.Test.$tag"; $key = "HKCU:\Software\Classes\AppUserModelId\$aumid"
$file = "$Out\a file $tag.txt"; 'x' | Out-File $file
[G]::Listen()
Begin ('{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","dock_position":"PLACE","notif_panel_open":false,"notifications":true,"show_music":false,"language":"en","color_mode":"dark"}'.Replace("PLACE", $Place))
$mine = Start-Process $app -PassThru; Start-Sleep -Milliseconds 1500
$D = [IntPtr][int64](([W]::List($mine.Id) | ? { $_ -match 'LKTEST-D' } | select -First 1).Split('|')[0])
function Go { $x, $y = @($args | % { $_ }); if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("m:$x,$($y - 3)"); Start-Sleep -Milliseconds 60; [G]::Act("m:$x,$y") }
function Mid($i) { $r = (State).dock.icons[$i]; [int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2) }
function Cell($h) { (State).dock.peek | ? { $_[0] -eq [int64]$h } | select -First 1 }
function Away { Go 960 300; [void](Until { (State).dock.peek.Count -eq 0 } 1500) }
function Drag($i) { Away; [Dg]::Did = "no drag"; $m = Mid $i; [G]::Act('m:1560,560'); Start-Sleep -Milliseconds 120; [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120
  [G]::Act("p:1560,560,$($m[0]),$($m[1]),500"); [G]::Act("m:$($m[0] + 1),$($m[1])"); Start-Sleep -Milliseconds 500; [W]::Screen(0, 0, 1920, 1080, "$Out\drop$i.png"); [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 400 }
$back = [G]::Back()
try {
  Go 960 300; Start-Sleep 1; $n = (State).dock.icons.Count; $trash = $n - 1; $own = $n - 4; $ps = $n - 5
  # ---- pictures
  $t = [Diagnostics.Stopwatch]::StartNew(); Focus $A; Go @(Mid $own); $t.Restart()
  Check 'resting on an icon shows its window' (Until { [bool](Cell $D) } 1500) "$($t.ElapsedMilliseconds) ms"
  Start-Sleep -Milliseconds 400; $box = Cell $D; $x = [int](($box[1] + $box[3]) / 2); $y = [int](($box[2] + $box[4]) / 2) + 12
  $seen = @{}; 1..14 | % { $q = [Dg]::At($x, $y); $seen["$([int]($q.R -gt 128))"] = 1; Start-Sleep -Milliseconds 90 }
  Check 'the picture is live: it changes colour with the window' ($seen.Count -eq 2)
  Go @(Mid $ps); Check 'the next icon shows its three' (Until { (State).dock.peek.Count -eq 3 } 1500)
  Start-Sleep -Milliseconds 400; [W]::Screen(300, 700, 1300, 380, "$Out\peek.png")
  # the window furthest to the side: on the way there the pointer crosses other icons
  $i = Mid $ps; $on = if ($Place -eq 'bottom') { 0 } else { 1 }; $far = $A, $B, $C | sort { $q = Cell $_; -[Math]::Abs(($q[1 + $on] + $q[3 + $on]) / 2 - $i[$on]) } | select -First 1
  $box = Cell $far; $m = [int](($box[1] + $box[3]) / 2), [int](($box[2] + $box[4]) / 2); $i = Mid $ps
  [G]::Act("p:$($i[0]),$($i[1]),$($m[0]),$($m[1]),260"); Start-Sleep -Milliseconds 300; Check 'it stays while the pointer goes over to it' ((State).dock.peek.Count -eq 3)
  [W]::Click($m[0], $m[1]); Check 'a click goes to that window' (Until { (Fg) -eq $far } 2000); Focus $B; Check 'and the pictures leave' (Until { (State).dock.peek.Count -eq 0 } 1500)
  Away; Go @(Mid $ps); [void](Until { (State).dock.peek.Count -eq 3 } 1500); Start-Sleep -Milliseconds 400; $box = Cell $C
  $s = 1.25; $q = ([int]($box[3] - 9 * $s)), ([int]($box[2] + 8.5 * $s)); Go ([int]($q[0] - 30)) ($q[1] + 40); Start-Sleep -Milliseconds 200; Go @q; Start-Sleep -Milliseconds 250; [W]::Screen(300, 700, 1300, 380, "$Out\close.png"); [W]::Click($q[0], $q[1])
  Check 'the cross closes that window' (Until { -not [Dg]::IsWindow($C) -or -not [W]::IsWindowVisible($C) } 2500); Check 'and only that one' ([W]::IsWindowVisible($A) -and [W]::IsWindowVisible($B))
  Check 'two are left in the row' (Until { (State).dock.peek.Count -eq 2 } 2500)
  $box = Cell $A; $out1 = ([int]$box[1] + 40), ([int]$box[2] + 40); Away; Check 'leaving closes it' ((State).dock.peek.Count -eq 0)
  Check 'where they were clicks go through' ($($q = [uint32]0; [void][W]::GetWindowThreadProcessId([G]::Root($out1[0], $out1[1]), [ref]$q); $q) -ne $lk.Id)
  # ---- files
  [Dg]::File = $file; [Dg]::Show(); Start-Sleep -Milliseconds 300
  Drag $own; Check 'a file dropped on an icon opens in that app' (Until { (Test-Path $said) -and (Get-Content $said) -contains $file } 4000) "$([Dg]::Did) / $(Get-Content $said -ErrorAction SilentlyContinue)"
  Check 'and the file is untouched' (Test-Path $file)
  Drag $trash; Check 'on the Trash it goes to the Recycle Bin' (Until { -not (Test-Path $file) } 4000) ([Dg]::Did)
  $bin = (New-Object -ComObject Shell.Application).NameSpace(10).Items() | ? { $_.Name -like "a file $tag*" }; Check 'and can be brought back' ([bool]$bin); $bin | % { $p = $_.Path; Remove-Item $p, ($p -replace '\\\$R(?=[^\\]*$)', '\$I') -Force -ErrorAction SilentlyContinue }
  # ---- the number
  Focus $A; New-Item $key -Force | Out-Null; Set-ItemProperty $key DisplayName $stem
  [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
  $no = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($aumid)
  1..2 | % { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>LaneKit test $_</text></binding></visual><audio silent=`"true`"/></toast>"); $no.Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
  $ok = Until { @((State).dock.badges.PSObject.Properties.Value) -contains 2 } 6000; Check 'two notifications: the icon says 2' $ok ((State).dock.badges | ConvertTo-Json -Compress)
  Go 700 990; Start-Sleep -Milliseconds 500; [W]::Screen(300, 700, 1300, 380, "$Out\badge.png")
  Focus $D; Check 'the app comes to the front: the number goes' (Until { @((State).dock.badges.PSObject.Properties).Count -eq 0 } 4000)
  Focus $A; Start-Sleep -Milliseconds 1500; Check 'and does not come back' (@((State).dock.badges.PSObject.Properties).Count -eq 0)
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); [G]::Drop($back); Finish; Stop-Process -Id $mine.Id -Force -ErrorAction SilentlyContinue
  try { [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($aumid) } catch {}
  Remove-Item $key, "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$aumid", $file, $app -Recurse -Force -ErrorAction SilentlyContinue
}
