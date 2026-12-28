# Films the other motions over the whole screen at 60 pictures a second, each with a corner dot that flips
# at the moment of the act. -Only takes names split by commas. Stops when a person touches the PC. About 80 s for all.
param([string]$Exe, [string]$Out, [string]$Pic, [string]$Only = '')
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
$c = @{ onboarded = $true; language = 'en'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; notch_visibility = 'always_show'; reveal_mode = 'edge_hover'; notifications = $false; show_music = $false; pinned = @() }
Begin ($c | ConvertTo-Json -Compress -Depth 4)
$back = [G]::Back($Pic); [G]::Mark = [G]::Dot(); foreach ($h in $C, $B, $A) { [void][W]::SetForegroundWindow($h) }; [W]::Move(960, 1000); Start-Sleep -Milliseconds 1200
# name, window in front first, seconds, times, acts
$list = @(
  @('alttab', $A, 5.5, @(300, 900, 1300, 2300), @('flip;+A4;+09;-09', 'flip;+09;-09', 'flip;+09;-09', 'flip;-A4')),
  @('mission', $A, 5.5, @(300, 2300), @('flip;mission', 'flip;mission')),
  @('search', $A, 6, @(300, 1300, 1700, 3200), @('flip;search', 'flip;+4E;-4E', 'flip;+4F;-4F', 'flip;escape')),
  @('apps', $A, 5.5, @(300, 2500), @('flip;app_grid', 'flip;escape')),
  @('genie', $A, 5.5, @(300, 2300), @('flip;minimize', "flip;focus $([int64]$A)")),
  @('geniemax', $A, 5.5, @(300, 2300), @('flip;minimize', "flip;focus $([int64]$A)")),
  @('snap', $A, 6.5, @(300, 1500, 2700, 3900), @('flip;snap_left', 'flip;snap_up', 'flip;snap_right', 'flip;snap_down')),
  @('snapexp', 0, 6.5, @(300, 1500, 2700, 3900), @('flip;snap_left', 'flip;snap_up', 'flip;snap_right', 'flip;snap_down')),
  @('snapweb', 0, 6.5, @(300, 1500, 2700, 3900), @('flip;snap_left', 'flip;snap_up', 'flip;snap_right', 'flip;snap_down')),
  @('wall', $A, 6, @(300, 1500, 2000, 3400), @('flip;wall_picker', 'flip;+27;-27', 'flip;+27;-27', 'flip;escape')),
  @('settings', $A, 5, @(, 300), @(, 'flip;settings')),
  @('close', $C, 4, @(, 300), @(, "flip;close $([int64]$C)"))
)
try {
  foreach ($s in $list) {
    if ($Only -and $s[0] -notin $Only.Split(',')) { continue }
    if ([G]::Person()) { throw 'STOP a person is back' }
    if ($s[0] -like 'snap???') { # real apps draw their new size in their own time
      if ($Only -notlike "*$($s[0])*") { continue }
      if ($s[0] -eq 'snapexp') { $d = "$env:TEMP\LKTEST-map"; foreach ($n in 1..14) { New-Item -ItemType Directory -Force "$d\Folder $n" | Out-Null }; Start-Process explorer.exe $d }
      else { Start-Process "$env:ProgramFiles\Google\Chrome\Application\chrome.exe" "--user-data-dir=`"$env:TEMP\lk-web`"", '--no-first-run', '--no-default-browser-check', '"--app=data:text/html,<title>LKTEST-web</title><body style=font:20px/1.6+Segoe+UI;background:white;margin:40px><h1>A+page</h1><p>Some+text+that+wraps+when+the+window+gets+another+size,+as+pages+do.+Some+text+that+wraps+when+the+window+gets+another+size,+as+pages+do."' }
      $name = New-Object Text.StringBuilder 200
      [void](Until { $script:app = if ($s[0] -eq 'snapweb') { [IntPtr](Get-Process chrome -ea 0 | ? MainWindowTitle -eq 'LKTEST-web' | select -First 1).MainWindowHandle } else { [IntPtr][int64](((New-Object -ComObject Shell.Application).Windows() | ? LocationName -eq 'LKTEST-map' | select -First 1).HWND) }; [void][W]::GetWindowText($app, $name, 200); "$name" -like 'LKTEST-???*' } 15000); Start-Sleep 1; if ("$name" -notlike 'LKTEST-???*' ) { throw "BAD $($s[0]) $name" }; $s[1] = $app
      [void][W]::SetWindowPos($app, [IntPtr]::Zero, 340, 200, 850, 540, 0x14)
    }
    [G]::Cmd("focus $([int64]$s[1])"); Start-Sleep -Milliseconds 700
    if ($s[0] -eq 'geniemax') { $was = (Frame $A).Split(','); [void][W]::SetWindowPos($A, [IntPtr]::Zero, 0, 0, 1920, 1080, 0x14); Start-Sleep -Milliseconds 700 }
    $i = New-Object Diagnostics.ProcessStartInfo 'ffmpeg', "-v error -y -f lavfi -i ddagrab=framerate=60:draw_mouse=0,hwdownload,format=bgra -t $($s[2]) -c:v libx264 -preset ultrafast -qp 12 -pix_fmt yuv444p `"$Out\$($s[0]).mkv`""; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $f = [Diagnostics.Process]::Start($i); Start-Sleep -Milliseconds 1500
    [G]::Line(960, 900, 2, 2); [void][G]::Run([int](($s[2] - 1.2) * 1000), $s[3], $s[4])
    if (!$f.WaitForExit(9000)) { $f.Kill(); "BAD $($s[0])" } else { "filmed $($s[0]) $((Get-Item "$Out\$($s[0]).mkv").Length)" }
    Start-Sleep -Milliseconds 500
    if ($s[0] -like 'snap???') { [G]::Cmd("close $([int64]$app)"); Start-Sleep 1 }
    if ($s[0] -eq 'geniemax') { [void][W]::SetWindowPos($A, [IntPtr]::Zero, $was[0], $was[1], ($was[2] - $was[0]), ($was[3] - $was[1]), 0x14); Start-Sleep -Milliseconds 500 }
  }
} catch { "$_" } finally { foreach ($k in 0xA4, 9) { [G]::K($k, $true) }; [G]::Drop([G]::Mark); [G]::Drop($back); Finish }
