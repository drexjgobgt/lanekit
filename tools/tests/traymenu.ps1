# An app's own tray menu, from the list behind the arrow. A small program with a tray icon is made for
# it, and says itself which of its menu lines was clicked. -Also names programs that run already
# (obs64,Discord): only their menu is opened, and closed with Esc if it is in front. Uses the mouse, about 40 s.
param([string]$Exe, [string]$Out, [string]$Also = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
Add-Type 'using System;using System.Runtime.InteropServices;public class TB{[DllImport("user32",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);[DllImport("user32")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32")]static extern bool IsWindowVisible(IntPtr h);public static bool Seen(){return IsWindowVisible(FindWindow("Shell_TrayWnd",null));}public static uint Owner(){uint p;GetWindowThreadProcessId(FindWindow("Shell_TrayWnd",null),out p);return p;}}'
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
# a new name each time: Explorer does not write a name down again that was taken out of its list
$name = "LKTray$(Get-Random -Maximum 99999).exe"; $app = "$Out\$name"; $said = "$Out\said.txt"; Remove-Item $said, "$Out\LKTray*.exe" -ErrorAction SilentlyContinue
Add-Type -OutputAssembly $app -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;using System.IO;using System.Drawing;using System.Windows.Forms;
class T{[System.Runtime.InteropServices.DllImport("user32")]static extern bool SetProcessDPIAware();[STAThread]static void Main(string[] a){SetProcessDPIAware();var n=new NotifyIcon{Icon=SystemIcons.Shield,Text="LKTray",Visible=true};var m=new ContextMenuStrip();
foreach(var s in new[]{"First","Second","Third"}){var q=s;m.Items.Add(s,null,(o,e)=>File.AppendAllText(a[0],"clicked "+q+"\n"));}
m.Opened+=(o,e)=>{var i=m.Items[1].Bounds;var p=m.PointToScreen(new Point(i.X+i.Width/2,i.Y+i.Height/2));File.AppendAllText(a[0],"open "+p.X+" "+p.Y+"\n");};m.Closed+=(o,e)=>File.AppendAllText(a[0],"closed\n");n.ContextMenuStrip=m;Application.Run();n.Visible=false;}}
'@
$tray = Start-Process $app "`"$said`"" -PassThru; Start-Sleep -Milliseconds 1500
$owner = [TB]::Owner()
[G]::Listen()
Begin '{"onboarded":true,"hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"reveal_mode":"always","notif_panel_open":false,"notifications":false,"show_music":false,"language":"en","color_mode":"dark"}'
function Hit($x, $y, $right) { if ([G]::Person()) { throw 'STOP a person is back' }; [G]::Act("m:$x,$($y - 2)"); Start-Sleep -Milliseconds 60; [G]::Act("m:$x,$y"); Start-Sleep -Milliseconds 250
  if ($right) { [W]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; [W]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero) } else { [W]::Click($x, $y) } }
function Pop($path) { # opens the list and brings the dots of that program up; where they are
  Focus $A; Cmd 'tray'; [void](Until { $s = State; $s.overlay -eq 'Tray' -and $s.placed } 2500); Start-Sleep -Milliseconds 900
  $l = @((State).running); $i = 0; while ($i -lt $l.Count -and $l[$i].path -notlike "*\$path") { $i++ }
  if ($i -ge $l.Count -or -not $l[$i].menu) { return }
  for ($k = 0; $k -le $i; $k++) { [W]::Down(0x28); Start-Sleep -Milliseconds 20; [W]::Up(0x28); Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 700; $d = (State).dots; [int](($d[0] + $d[2]) / 2), [int](($d[1] + $d[3]) / 2)
}
function Lines { ,@(Get-Content $said -ErrorAction SilentlyContinue) }
function Front { $q = [uint32]0; [void][W]::GetWindowThreadProcessId((Fg), [ref]$q); $q }
$back = [G]::Back()
try {
  $d = Pop $name; Check 'the program is listed with a menu' ($d.Count -eq 2) "$d"
  if ($d.Count -eq 2) {
    [G]::Act("m:$($d[0]),$($d[1])"); Start-Sleep -Milliseconds 300; [W]::Screen(300, 200, 1300, 880, "$Out\list.png")
    $t = [Diagnostics.Stopwatch]::StartNew(); Hit @d
    Check 'its own menu comes up' (Until { (Lines) -match '^open' } 3000) "$($t.ElapsedMilliseconds) ms, first time"
    Start-Sleep -Milliseconds 300; [W]::Screen(300, 200, 1300, 880, "$Out\menu.png")
    Check 'the list made room' (-not (State).overlay)
    Check 'the taskbar stays away' (-not [TB]::Seen())
    Check 'the menu stays' ((Lines) -notcontains 'closed')
    $p = (@(Lines) -like 'open*' | select -Last 1).Split(' '); Hit ([int]$p[1]) ([int]$p[2])
    Check 'a click on a line does what it says' (Until { (Lines) -contains 'clicked Second' } 1500) ((Lines) -join ' / ')
    Remove-Item $said; $d = Pop $name; $t.Restart(); Hit ($d[0] - 120) $d[1] $true
    Check 'a right click on the row does the same' (Until { (Lines) -match '^open' } 2000) "$($t.ElapsedMilliseconds) ms, second time"
    Start-Sleep -Milliseconds 300; Hit 1000 250; Check 'a click elsewhere closes the menu' (Until { (Lines) -contains 'closed' } 1500)
  }
  foreach ($n in $Also.Split(',') | ? { $_ }) {
    $d = Pop "$n.exe"; if ($d.Count -ne 2) { Check "$n is listed with a menu" $false; Cmd 'escape'; continue }
    $ids = @(Get-Process $n).Id; $seen = @($ids | % { [W]::List($_) } | ? { $_ -match '\|True\|' } | % { $_.Split('|')[0] })
    Hit @d; $new = $null
    $ok = Until { $script:new = @($ids | % { [W]::List($_) } | ? { $_ -match '\|True\|' -and $_.Split('|')[0] -notin $seen }); $script:new.Count } 3000
    Check "$n shows its own menu" $ok ($script:new | select -First 1); Start-Sleep -Milliseconds 400; [W]::Screen(300, 200, 1300, 880, "$Out\$n.png")
    if ((Front) -in $ids) { [W]::Down(27); [W]::Up(27) }; Start-Sleep -Milliseconds 400
  }
  Check 'the taskbar is still Explorer''s' ([TB]::Owner() -eq $owner)
  Check 'the program still has its icon' ((Pop $name).Count -eq 2); Cmd 'escape'
} catch { "$_ $($_.ScriptStackTrace)" } finally {
  [G]::Drop($back); Finish; Stop-Process -Id $tray.Id -Force -ErrorAction SilentlyContinue
  # Windows remembers every program that ever had an icon: take out ours
  Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' | ? { $_.GetValue('ExecutablePath') -eq (Resolve-Path $app).Path } | Remove-Item
  Remove-Item $app -ErrorAction SilentlyContinue
}
