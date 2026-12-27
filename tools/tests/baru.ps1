# The arrow in the Dock with everything that runs, the Win key closing whatever is
# open, and the app list. Real keys and clicks, only on LaneKit itself. About 60 s.
param([string]$Exe, [string]$Out, [string]$Only = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
$seen = 'HKCU:\Control Panel\NotifyIconSettings'
# a small program with a tray icon and no window; started again it leaves a note
# in a new folder each time: Windows writes a program down only once per place
$own = "$Out\tray_$(Get-Random)"; New-Item -ItemType Directory $own | Out-Null; $bg = "$own\AaLkTray.exe"; $note = "$own\again.txt"
Get-Process AaLkTray -ErrorAction SilentlyContinue | Stop-Process -Force
Add-Type -OutputAssembly $bg -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition 'using System;using System.Windows.Forms;[assembly:System.Reflection.AssemblyTitle("Aa LK Tray")]class P{[STAThread]static void Main(){bool first;var m=new System.Threading.Mutex(true,"AaLkTray",out first);if(!first){System.IO.File.WriteAllText(System.IO.Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"again.txt"),"x");return;}var n=new NotifyIcon{Icon=System.Drawing.SystemIcons.Shield,Visible=true,Text="LK"};Application.Run();GC.KeepAlive(m);}}'
$job = Start-Process $bg -PassThru
Begin '{"onboarded":true,"language":"id","hide_taskbar":true,"touchpad_enabled":false,"auto_takeover_windows_gestures":false,"animations":"on","reveal_mode":"always","notifications":false,"solo_win":"dock","plugin_clipboard":true}'
function Tap($k) { [W]::Down($k); Start-Sleep -Milliseconds 40; [W]::Up($k) }
function Win { Tap 0x5B }
function Gone { Until { $s = State; !$s.overlay -and !$s.placed -and !$s.notch.panel } 1500 }
function Mine { [bool]([W]::List($lk.Id) | ? { $_.StartsWith("$(Fg)|") }) }
function Click($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 250; [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 50; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
try {
  Start-Sleep -Milliseconds 700
  # ---- Win closes what is open, from both settings of the key
  foreach ($mode in 'dock', 'app_grid') {
    Cmd "set solo_win `"$mode`""; Start-Sleep -Milliseconds 300
    foreach ($o in 'app_grid', 'search', 'clipboard', 'cheat_sheet', 'mission', 'wall_picker', 'tray', 'control_center') {
      Focus $A; Cmd $o; $open = Until { $s = State; $s.overlay -or $s.notch.panel }; Start-Sleep -Milliseconds 450
      Win; Start-Sleep -Milliseconds 40; $mid = (State); $shut = Gone; Start-Sleep -Milliseconds 250; $s = State
      Check "Win closes $o ($mode)" ($open -and $shut -and !$s.overlay -and (Fg) -eq $A) "open=$open shut=$shut then=$($s.overlay) back=$((Fg) -eq $A)"
    }
  }
  Focus $A; Win; $o = Until { (State).overlay -eq 'Apps' }; Start-Sleep -Milliseconds 400; Win; $c = Gone
  Check 'Win opens the app list and Win closes it' ($o -and $c) "$o $c"
  $bad = 0; 1..12 | % { Win; Start-Sleep -Milliseconds (60 + 35 * ($_ % 5)) }; $c = Gone; Check 'Win pressed 12 times quickly ends closed' $c
  Cmd 'set solo_win "dock"'; Start-Sleep -Milliseconds 300
  # ---- the app list
  Focus $A; Cmd 'app_grid'; [void](Until { (State).placed }); Start-Sleep -Milliseconds 500; [W]::Screen(0, 0, 1920, 1080, "$Out\apps.png")
  Raw 0x28; Raw 0x27; Raw 0x27; Start-Sleep -Milliseconds 80; $a1 = (State).sel; Raw 0x28; Start-Sleep -Milliseconds 80; $a2 = (State).sel
  Check 'arrow keys walk through the list' ($a1 -eq 2 -and $a2 -gt $a1) "$a1 $a2"
  if (Mine) { [Windows.Forms.SendKeys]::SendWait('zqx') }; Start-Sleep -Milliseconds 250; $q = (State).query; Raw 0x1B; Start-Sleep -Milliseconds 150; $s = State
  Check 'Esc clears the words first' ($q -eq 'zqx' -and $s.query -eq '' -and $s.overlay -eq 'Apps') "$q -> '$($s.query)' $($s.overlay)"
  $had = @(Get-Process charmap -ErrorAction SilentlyContinue).Count
  if (Mine -and !$had) { [Windows.Forms.SendKeys]::SendWait('character map'); Start-Sleep -Milliseconds 350; [W]::Screen(0, 0, 1920, 1080, "$Out\apps_q.png"); Raw 0x0D }
  $ran = Until { Get-Process charmap -ErrorAction SilentlyContinue } 5000; Check 'typing a name and Enter opens the app' $ran; if (!$had) { Start-Sleep -Milliseconds 400; Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force }
  # ---- the arrow
  Focus $A; $s = State; $r = $s.arrow; $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2)
  Click $x $y; $o = Until { $s = State; $s.overlay -eq 'Tray' -and $s.running.Count -gt 0 } 3000; Start-Sleep -Milliseconds 600; $s = State; [W]::Screen(0, 0, 1920, 1080, "$Out\tray.png")
  $me = $s.running | ? { $_.path -match 'AaLkTray' }; $w = @($s.running | ? { $_.windows -gt 0 }).Count
  Check 'a click on the arrow opens the list' $o "arrow $r"
  Check 'it has the program without a window, and those with one' ($me -and $me.windows -eq 0 -and $w -gt 0) "$($s.running.Count) in all, $w with windows"
  Check 'nothing of Windows itself is listed' (!($s.running | ? { $_.windows -eq 0 -and $_.path -match '\\Windows\\' -and $_.path -notmatch 'SecurityHealth' }))
  Click $x $y; $c = Gone; Start-Sleep -Milliseconds 400; Check 'a second click closes it' ($c -and !(State).overlay)
  # our program is the first in the list by its name
  $first = ($s.running | select -First 1).path -match 'AaLkTray'
  if ($first) {
    Focus $A; Cmd 'tray'; [void](Until { (State).placed }); Start-Sleep -Milliseconds 500; Raw 0x28; Raw 0x0D; Check 'Enter opens a background app' (Until { Test-Path $note } 4000)
    [void](Gone); Focus $A; Cmd 'tray'; [void](Until { (State).placed }); Start-Sleep -Milliseconds 500; Raw 0x28; Raw 0x2E; Start-Sleep -Milliseconds 500; $still = !$job.HasExited; [W]::Screen(0, 0, 1920, 1080, "$Out\tray_sure.png"); Raw 0x2E
    Check 'ending one asks first, then ends it' ($still -and (Until { $job.HasExited } 3000)) "alive after the first press: $still"
    Check 'and it leaves the list' (Until { !((State).running | ? { $_.path -match 'AaLkTray' }) } 5000); Cmd 'escape'; [void](Gone)
  } else { 'SKIP another program is first in the list: its keys were not pressed' }
  # ---- on the sides, and off
  foreach ($p in 'left', 'right') { Cmd "set dock_position `"$p`""; Start-Sleep -Milliseconds 1500; Cmd 'tray'; [void](Until { (State).placed }); Start-Sleep -Milliseconds 600; [W]::Screen(0, 0, 1920, 1080, "$Out\tray_$p.png"); Cmd 'win'; Check "list beside the Dock on the $p" (Gone) }
  $n = (State).dock.icons.Count; Cmd 'set show_running false'; Start-Sleep -Milliseconds 700; Check 'the arrow can be switched off' ((State).dock.icons.Count -eq $n - 1)
  # ---- language, without a restart
  Cmd 'settings'; Start-Sleep -Milliseconds 900; Cmd 'set language "en"'; Start-Sleep -Milliseconds 700; [W]::Screen(0, 0, 1920, 1080, "$Out\en.png"); Check 'the language changes while it runs' ((Get-Content "$Out\LaneKit\config.json" -Raw) -match '"language": "en"')
} catch { "$_" } finally {
  Finish; if (!$job.HasExited) { $job.Kill() }; Start-Sleep -Milliseconds 300; Remove-Item $own -Recurse -ErrorAction SilentlyContinue
  # Windows wrote the helper down as a tray program: take that line out again
  Get-ChildItem $seen | ? { (Get-ItemProperty $_.PSPath).ExecutablePath -match 'AaLkTray' } | Remove-Item -Recurse
}
