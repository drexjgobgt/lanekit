# Films the Notch and the Control Center at 60 pictures a second: pointer over the bar, panel open and
# closed by click, closed half way, a volume message, a page of the panel. About 45 s.
param([string]$Exe, [string]$Out, [string]$Pic)
if (Get-Process snapylane, lanekit -ErrorAction SilentlyContinue) { 'STOP another LaneKit or SnapyLane is running'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
. "$PSScriptRoot\..\win.ps1"; . "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition (Get-Content "$PSScriptRoot\gerak.cs" -Raw)
if (-not (Until { [G]::Quiet() -gt 5000 } 12000)) { 'STOP the PC is in use'; return }
[G]::Listen()
# the volume, from control.ps1
$k = Get-Content "$PSScriptRoot\control.ps1" -Raw; $a = $k.IndexOf("Add-Type @'") + 11; Add-Type $k.Substring($a, $k.IndexOf("`n'@", $a) - $a)
$vol = [Sys]::Vol(); $mute = [Sys]::Mute()
$c = @{ onboarded = $true; language = 'en'; color_mode = 'dark'; hide_taskbar = $true; touchpad_enabled = $false; auto_takeover_windows_gestures = $false; animations = 'on'; notch_visibility = 'always_show'; reveal_mode = 'edge_hover'; notifications = $false; show_music = $false; pinned = @() }
Begin ($c | ConvertTo-Json -Compress -Depth 4)
$back = if ($Pic) { [G]::Back($Pic) } else { [G]::Back() }; [G]::Mark = [G]::Dot(); [W]::Move(1500, 700); Start-Sleep -Milliseconds 1500
function Film($name, $secs, $at, $acts) {
  if ([G]::Person()) { throw 'STOP a person is back' }
  if ((State).notch.panel) { "  the panel was left open before $name"; [G]::Cmd('control_center'); Start-Sleep -Milliseconds 800 }
  $i = New-Object Diagnostics.ProcessStartInfo 'ffmpeg', "-v error -y -f lavfi -i ddagrab=framerate=60:draw_mouse=1,hwdownload,format=bgra -t $secs -vf split[a][b];[a]crop=1400:840:260:0[c];[b]crop=16:840:1904:240[d];[c][d]hstack -c:v libx264 -preset ultrafast -qp 10 -pix_fmt yuv444p `"$Out\$name.mkv`""; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
  $f = [Diagnostics.Process]::Start($i); Start-Sleep -Milliseconds 1500
  [G]::Line(960, 900, 2, 2); [void][G]::Run([int](($secs - 1.2) * 1000), $at, $acts); if (!$f.WaitForExit(9000)) { $f.Kill(); "BAD $name" } else { "filmed $name $((Get-Item "$Out\$name.mkv").Length)" }
}
try {
  # over the bar, a click opens, a click beside it closes
  Film 'panel' 6 @(300, 1100, 2700, 3700) @('flip;p:1500,400,960,14,180', 'flip;c:962,14', 'flip;c:1780,700', 'flip'); Start-Sleep -Milliseconds 500
  # closed again 90 ms after it was opened, and opened once more
  Film 'turn' 4 @(300, 1500) @('flip;control_center;~90;control_center', 'flip;control_center;~700;control_center'); Start-Sleep -Milliseconds 500
  # messages: the volume keys, then the bar comes back; the volume is put back
  [Sys]::Set(40, $true); Start-Sleep -Milliseconds 2500; Film 'hud' 6 @(300, 700, 1100) @('flip;+AF;-AF', 'flip;+AF;-AF', 'flip;+AF;-AF'); Start-Sleep -Milliseconds 300
} catch { "$_" } finally { [Sys]::Set($vol, $mute); [G]::Drop([G]::Mark); [G]::Drop($back); Finish }
